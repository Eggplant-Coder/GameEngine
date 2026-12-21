"""Asset and UI regression using the shipped local HTML."""
from browser import *
from display_bench import opens
from pathlib import Path
with sync_playwright() as pw:
    b=launch(pw)
    try:
        p=create_page(b)
        errors=opens(p,(ROOT/'峽谷對戰.html').as_uri()+'?measure=1&teams=fixed')
        failed=[]
        p.on('requestfailed',lambda r:failed.append(r.url.split('/')[-1]))
        result=p.evaluate("""async()=>{
          const results=[];
          for(let i=0;i<10;i++){
            document.querySelector('[data-seat="'+i+'"]').click();
            await new Promise(requestAnimationFrame);
            const a=RiftTest.view.preview;
            const config=RiftContent.champion_display[RiftContent.champions[i].key];
            if(Math.abs(a.root.scale.x-100*config.model_scale*config.preview_scale)>1e-6)
              throw Error('wrong preview scale for '+a.key);
            const v=new THREE.Box3().setFromObject(a.root);
            const points=[];
            for(const x of [v.min.x,v.max.x])for(const y of [v.min.y,v.max.y])for(const z of [v.min.z,v.max.z]){
               const p=RiftTest.view.project(x,z,y);points.push([p.x,p.y])
            }
            const real=a.root.getObjectByProperty('isSkinnedMesh',true);
            results.push({index:i,key:a.key,animations:Object.keys(a.clips).filter(k=>!!a.clips[k]),
              rig:real?.skeleton?.bones?.length||0,height:v.max.y-v.min.y,draw:RiftTest.report().calls,
              screen_min:Math.min(...points.map(p=>p[1])),screen_max:Math.max(...points.map(p=>p[1]))});
          }
          const images=Array.from(document.querySelectorAll('#lobby img'));
          const broken=await Promise.all(images.map(i=>i.decode().then(()=>null,()=>i.src)));
          return {models:results,total:RiftModels.keys().length,missing:broken.filter(Boolean)};
        }""")
        result.update(errors=errors,failed=failed)
        if '--previews' in __import__('sys').argv:
            for seat in [2,3,4,6]:
                p.locator(f'button[data-seat="{seat}"]').click()
                p.wait_for_timeout(350);p.screenshot(path=str(ENGINE/'reports'/f'preview-{seat}.png'),clip=dict(x=545,y=65,width=830,height=820))
        print([(k['key'],k['rig'],round(k['height']))for k in result['models']])
        print('models',result['total'],'missing',result['missing'],errors,failed)
        (ENGINE/'reports'/'scene-qa.json').write_text(json.dumps(result,indent=2,ensure_ascii=False),encoding='utf8')
        assert not result['missing'] and not errors and not failed and result['total']==37
        assert all(k['rig'] and k['height']>0 and 'walk' in k['animations'] for k in result['models'])
    finally:b.close()
