"""Projection and minimap checks against actual terrain and a running 5v5."""
from browser import *
from display_bench import opens,enter
from multiplay import atomic_report
import math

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
if __name__=='__main__':
    with sync_playwright() as pw:
        b=launch(pw)
        try:verify(create_page(b))
        finally:b.close()
