"""Projection and minimap checks against actual terrain and a running 5v5."""
from browser import *
from display_bench import opens,enter
from multiplay import atomic_report
import math

def verify(page):
    errors=opens(page,(ROOT/'峽谷對戰.html').as_uri()+'?measure=1&seed=7001')
    enter(page)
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
