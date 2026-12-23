"""Projection and minimap checks against actual terrain and a running 5v5."""
from browser import *
from display_bench import opens,enter
from multiplay import atomic_report
import math

def verify_edge_pan(page):
    # Start far from world limits using an actual minimap click.
    mini=page.locator('#mini').bounding_box()
    cx,cy=mini['x']+mini['width']/2,mini['y']+mini['height']/2
    page.mouse.click(cx,cy)
    w,h=page.evaluate('[innerWidth,innerHeight]')
    page.mouse.move(w//2,h//2)
    page.wait_for_function('!RiftTest.view.locked')
    assert page.evaluate('Math.hypot(RiftTest.view.focus.x,RiftTest.view.focus.y)') < 1
    def motion():
        return page.evaluate("""async()=>{
          const view=RiftTest.view,frame=()=>new Promise(requestAnimationFrame);
          await frame();
          const {x,y}=view.focus;
          await frame();await frame();
          return [view.focus.x-x,view.focus.y-y];
        }""")
    before=page.evaluate('RiftTest.stats.inputs.length')
    cases=[
        (w//2,h-1,0,1,'.lower'),(w-100,1,0,-1,'.topbar'),
        (w-6,h-75,1,0,'#mini'),(w-75,h-6,0,1,'#mini'),
        (1,h//2,-1,0,'#world'),(w-1,h//2,1,0,'#world'),
        (1,1,-1,-1,'#world'),(w-1,1,1,-1,'.topbar'),
        (1,h-1,-1,1,'#world'),(w-1,h-1,1,1,'.map-rim'),
        (w-6,h-6,1,1,'#mini'),(w//2,h//2,0,0,'#world')]
    for x,y,sx,sy,selector in cases:
        page.mouse.move(x,y)
        assert page.evaluate("([x,y,s])=>!!document.elementFromPoint(x,y)?.closest(s)",[x,y,selector]),(selector,x,y)
        dx,dy=motion()
        assert (dx*sx>0 if sx else dx==0) and (dy*sy>0 if sy else dy==0),(selector,x,y,dx,dy)
        if sx and sy:assert abs(abs(dx)-abs(dy))<1e-6
    # Holding the minimap pins the camera to the pointer, even on its outermost pixels.
    page.mouse.move(cx,cy)
    page.mouse.down()
    page.mouse.move(w-6,h-6)
    assert motion()==[0,0]
    page.mouse.up()
    page.mouse.click(cx,cy)
    page.mouse.move(w-1,h-1)
    page.evaluate("window.dispatchEvent(new Event('blur'))")
    assert motion()==[0,0], 'scrolling continued after focus loss'
    page.mouse.move(w-2,h-2)
    page.mouse.move(w+5,h+5)
    assert motion()==[0,0], 'scrolling continued outside the viewport'
    assert page.evaluate('RiftTest.stats.inputs.length')==before
    page.mouse.move(w//2,h//2)
    page.keyboard.press('y')
    assert page.evaluate('RiftTest.view.locked')
    page.mouse.move(w-1,h-1)
    assert page.evaluate('RiftTest.view.locked')
    page.keyboard.press('y')
    dx,dy=motion()
    assert dx>0 and dy>0
    page.mouse.move(w//2,h//2)
    page.keyboard.press('Space')
    assert page.evaluate('RiftTest.view.locked')
    print('Edge pan, diagonal corners, viewport exit and minimap drag passed',flush=True)

def verify_minimap_frame(page):
    # Inspect the actual viewport outline, independently of unit markers.
    frames=page.evaluate("""()=>{
       const {ui,view:v}=RiftTest,ctx=ui.mapCtx,focus=v.focus,stroke=ctx.strokeRect;
       const n=ui.mapCanvas.width,frames=[];
       ctx.strokeRect=function(x,y,w,h){
          if(w>25&&h>25)frames.push({x,y,w,h,n,fx:(v.focus.x/14850+.5)*n,fy:(v.focus.y/14850+.5)*n});
          stroke.call(this,x,y,w,h);
       };
       try{
          for(const p of [{x:0,y:0},{x:2200,y:-1800},...RiftContent.geometry.spawns,
                          {x:-7425,y:-7425},{x:7425,y:7425}]){
             v.focus=p;v.cam(p.x,p.y);ui.drawMap();
          }
       }finally{
          ctx.strokeRect=stroke;v.focus=focus;v.cam(focus.x,focus.y);ui.drawMap();
       }
       return frames;
    }""")
    assert len(frames)==6,frames
    for f in frames:
        assert f['w']>f['h']>0
        assert math.isclose(f['w']*14850/f['n'],3000),f
        for pos,span,center in [('x','w','fx'),('y','h','fy')]:
            assert abs(f[span]-frames[0][span])<1e-6
            assert 0<f[pos] and f[pos]+f[span]<f['n']
            if f[span]/2+2<=f[center]<=f['n']-f[span]/2-2:
                assert abs(f[pos]+f[span]/2-f[center])<1e-6
    print('Minimap rectangle',round(frames[0]['w'],2),round(frames[0]['h'],2),flush=True)

def verify(page):
    errors=opens(page,(ROOT/'峽谷對戰.html').as_uri()+'?measure=1&seed=7001')
    enter(page)
    # The bot-lane pool at tick 5240 used to cover the river when some of
    # its vertices fell behind the camera. Check actual Canvas coverage.
    coverage=page.evaluate("""()=>{
      const v=RiftTest.view, original=v.ctx;
      const canvas=document.createElement('canvas');
      canvas.width=160;canvas.height=90;
      const ctx=canvas.getContext('2d',{willReadFrequently:true});
      ctx.scale(canvas.width/v.w,canvas.height/v.h);
      const center={x:2979.895,y:6096.541};
      function sample(x,y){
        v.cam(x,y);
        ctx.clearRect(0,0,v.w,v.h);
        v.ring(center,280,'#fb8061',1.65,'#993dd156');
        const buf=ctx.getImageData(0,0,canvas.width,canvas.height).data;
        let pixels=0;
        for(let i=3;i<buf.length;i+=4)if(buf[i])pixels++;
        return pixels;
      }
      try{
        v.ctx=ctx;
        return {river:[1780,1920,2070,2210].map(x=>sample(x,x)),
                local:sample(center.x,center.y), edge:sample(center.x,center.y-880)};
      }finally{v.ctx=original;v.cam(v.focus.x,v.focus.y)}
    }""")
    assert not any(coverage['river']) and 0 < coverage['edge'] < coverage['local'] < 160*90,coverage
    # In one JS turn, sample the real camera without altering match state.
    probe=page.evaluate("""()=>{
       const v=RiftTest.view,ui=RiftTest.ui;
       const g=RiftContent.geometry;
       const points=[...g.spawns,...g.camps.map(c=>c.members[0].pos),...g.paths.flat()];
       const mini=document.getElementById('mini'),rect=mini.getBoundingClientRect();
       const marks=points.map(p=>{
          v.cam(p.x,p.y);
          const u=v.camera.position.clone();
          const direction=v.camera.getWorldDirection(new THREE.Vector3());
          const d=-u.y/direction.y;
          const at=u.clone().addScaledVector(direction,d);
          const pitch=180/Math.PI*Math.asin(-direction.y);
          const target=v.actorPoint(p.x,p.y);
          const click=v.ground(target.x,target.y);
          const miniPos=ui.mapPos({clientX:rect.left+rect.width*(p.x/14850+.5),
                                  clientY:rect.top+rect.height*(p.y/14850+.5)});
          return {point:p,height:Ridge.grid.heightAt(p),camera_height:u.y,focus_error:Math.hypot(at.x-p.x,at.z-p.y),
              fov:v.camera.fov,pitch,distance:d,click_error:Math.hypot(click.x-p.x,click.y-p.y),
              mini_error:Math.hypot(miniPos.x-p.x,miniPos.y-p.y)}
       });
       v.cam(v.focus.x,v.focus.y);
       return {marks,mini:[rect.width,rect.height],target:[mini.width,mini.height],rules:RiftTest.stats.rules}
    }""")
    area=page.locator('#mini').bounding_box()
    page.mouse.click(area['x']+.5*area['width'],area['y']+.5*area['height'],button='right')
    page.wait_for_function('RiftTest.stats.receipts.length')
    probe['move']=page.evaluate('RiftTest.stats.inputs.at(-1).kind.Move')
    probe['errors']=errors
    probe['area_pixels']=coverage
    summary={k:max(p[k]for p in probe['marks']) for k in ('focus_error','click_error','mini_error')}
    summary['heights']=[f(p['height']for p in probe['marks']) for f in (min,max)]
    probe['summary']=summary
    atomic_report(ENGINE/'reports'/'camera.json',probe)
    print('samples',len(probe['marks']),'map',probe['mini'],'center',probe['move'],'errors',summary,flush=True)
    assert not errors and len(probe['marks'])==65
    assert summary['heights'][1]-summary['heights'][0]>50
    assert all(abs(p['pitch']-56)<1e-8 and p['fov']==40 and abs(p['distance']-2306)<1e-7 for p in probe['marks'])
    assert summary['focus_error']<1e-7 and summary['mini_error']<1e-6 and summary['click_error']<1.
    assert all(probe[k][0]==probe[k][1] for k in ('mini','target'))
    assert math.hypot(*probe['move'].values())<=14850/area['width']
    verify_minimap_frame(page)
    verify_edge_pan(page)
    assert not errors,errors

if __name__=='__main__':
    with sync_playwright() as pw:
        b=launch(pw)
        try:verify(create_page(b))
        finally:b.close()
