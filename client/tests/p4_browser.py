"""Offline Client entry and rendering verification. No releases or training jobs."""
import argparse
from pathlib import Path

from presentation_browser import ENGINE, launch, load, sync_playwright


def entry(browser):
    page, errors = load(browser, 1440, 900)
    page.wait_for_function("RiftModels.keys().includes('blue-caster')", timeout=12000)
    assert page.evaluate("""RiftModels.keys().filter(k=>RiftContent.champions.some(c=>k===c.key+'-base'))""")==["ashe-base"],"other heroes loaded in lobby"
    assert page.evaluate("!window.RiftSpellPacks"),"full VFX packs loaded in draft"
    page.evaluate("""()=>{
      const stats=window.bootProbe={starts:[],loads:{},paused:null};
      const send=Worker.prototype.postMessage;
      Worker.prototype.postMessage=function(m,...rest){
        if(m.op==='start')stats.starts.push({warm:RiftTest.view.warmed,paused:m.paused});
        return send.call(this,m,...rest);
      };
      const append=document.head.append.bind(document.head);
      document.head.append=(...nodes)=>{
        const url=nodes[0]?.src;
        if(url?.includes('/models/')){
          stats.loads[url]=(stats.loads[url]||0)+1;
          if(url.endsWith('ahri-base.js')||url.endsWith('vi-base.js')){
            window.resumeLoad=()=>{delete window.resumeLoad;append(...nodes)};
            return;
          }
        }
        return append(...nodes);
      };
      RiftTest.choose(3);RiftTest.choose(3);RiftTest.choose(8);
    }""")
    page.wait_for_function("window.resumeLoad && RiftTest.view.preview?.key==='lux-base'")
    page.evaluate("resumeLoad()")
    page.wait_for_function("RiftModels.keys().includes('ahri-base')")
    assert page.evaluate("RiftTest.view.preview.key==='lux-base'")
    page.locator("#enter").click()
    page.wait_for_function("window.resumeLoad && !document.querySelector('#matchLoading').hidden")
    page.keyboard.press("Enter")
    page.keyboard.press("q")
    page.mouse.click(730, 410, button="right")
    page.evaluate("""()=>{
      RiftTest.start();
      if(bootProbe.starts.length||RiftTest.frame||RiftTest.stats.inputs.length)
        throw Error('started before load');
      if(document.querySelectorAll('#matchLoading [data-seat]').length!==10)
        throw Error('incomplete lineup');
      if(!document.querySelector('#lobby').inert||!document.querySelector('#hud').inert)
        throw Error('controls enabled before activation');
      resumeLoad()
    }""")
    page.wait_for_function("RiftTest.view.frame?.tick>=5")
    report = page.evaluate("""()=>({
      starts:bootProbe.starts, duplicate:Object.values(bootProbe.loads).filter(n=>n!==1),
      displayed:RiftTest.view.frame.seat, first:RiftTest.stats.ticks[0][1],
      active:!document.querySelector('#hud').inert&&document.querySelector('#matchLoading').hidden,
      warmMs:RiftTest.stats.warmMs
    })""")
    assert report["starts"] == [dict(warm=True,paused=True)] and report["active"], report
    assert report["displayed"]==8 and report["first"]==0 and not report["duplicate"], report
    page.evaluate("RiftTest.returnLobby()")
    page.wait_for_function("!RiftTest.playing && RiftTest.view.preview")
    page.evaluate("RiftTest.start()")
    page.wait_for_function("RiftTest.frame?.tick>4")
    assert page.evaluate("bootProbe.starts.length===2 && Object.values(bootProbe.loads).every(n=>n===1)")
    assert not errors, errors
    print("Loading, input guard, reentry and cache", report, flush=True)
    page.close()


def retry(browser):
    page, errors=load(browser)
    page.evaluate("""()=>{
      const append=document.head.append.bind(document.head);
      document.head.append=(...nodes)=>{
        if(nodes[0].src?.endsWith('/vi-base.js')){
          document.head.append=append;
          return queueMicrotask(()=>nodes[0].dispatchEvent(new Event('error')));
        }
        return append(...nodes);
      };
    }""")
    page.locator("#enter").click()
    page.wait_for_function("!document.querySelector('#loadRetry').hidden")
    assert page.evaluate("!RiftTest.frame && !RiftTest.playing && document.querySelector('#matchLoading').textContent.includes('vi-base')")
    page.locator("#loadRetry").click()
    page.wait_for_function("RiftTest.frame?.tick>4")
    assert page.evaluate("RiftTest.stats.ticks[0][1]===0 && !RiftTest.loading")
    assert not errors, errors
    print("Missing required model recovered without starting early", flush=True)
    page.close()


def resources(browser):
    page, errors=load(browser,1280,720)
    result=page.evaluate("""async()=>{
      const {view:v,ui}=RiftTest;
      const check=(ok,msg)=>{if(!ok)throw Error(msg)};
      const requests=[];
      const append=document.head.append.bind(document.head);
      document.head.append=(...nodes)=>{
        if(nodes[0].src?.includes('/models/'))requests.push(nodes[0].src);
        return append(...nodes)
      };
      await v.common;
      for(const h of ui.lineup)await v.showHero(h.index);
      await v.prepareBattle(ui.lineup);
      check(requests.length===new Set(requests).size,'dropped an already selected rig');
      const programCount=v.renderer.info.programs.length;
      const textureCount=v.renderer.info.memory.textures;
      const meshCount=v.renderer.info.memory.geometries;
      const atlas=v.fx.batch.mesh.material.uniforms.sheet.value;
      const sheets=['Ahri','Lux'].map(name=>v.fx.native.get(name)?.batch.sheet);
      check(sheets.every(t=>t?.isDataTexture),'missing native texture sheet');
      const rosterSheets=new Map([...v.fx.roster.packs].map(([name,g])=>[name,g.b.sheet]));
      check(rosterSheets.size===10,'incomplete roster');
      const released=sheets.length+rosterSheets.size-1;
      const before=RiftModels.keys().length;
      await v.prepareBattle(ui.lineup);
      check(v.fx.batch.mesh.material.uniforms.sheet.value===atlas,'rebuilt atlas on restart');
      check(['Ahri','Lux'].every((name,i)=>v.fx.native.get(name).batch.sheet===sheets[i]),
            'same lineup rebuilt skin0 textures');
      check(v.renderer.info.programs.length===programCount,'program leak on restart');
      check(v.renderer.info.memory.textures===textureCount,'texture leak on restart');
      check(v.renderer.info.memory.geometries===meshCount,'geometry leak on restart');
      const mono=Array(10).fill(ui.lineup[0]);
      // Isolate effect allocation from the separate per-actor bone textures.
      for(let i=0;i<2;i++){
        await v.fx.loadSpells(mono);
        // Growing the survivor's dynamic buffer invalidates its old GPU
        // geometry until the normal warm-up submission rebinds it.
        v.fx.warm();v.renderer.render(v.scene,v.camera);v.fx.reset();
        check(!v.fx.native.packs.size&&v.fx.roster.packs.size===1&&
              v.fx.roster.packs.get('Ashe').b.sheet===rosterSheets.get('Ashe')&&
              v.renderer.info.memory.textures===textureCount-released,
              'unused native sheets on GPU');
        check(v.renderer.info.memory.geometries===meshCount-released,'unused native geometries');
        await v.fx.loadSpells(ui.lineup);
        v.fx.warm();v.renderer.render(v.scene,v.camera);v.fx.reset();
        check(v.fx.native.packs.size===2&&v.fx.roster.packs.size===10&&v.renderer.info.memory.textures===textureCount,
              'native sheets missing or duplicated');
        check(v.renderer.info.memory.geometries===meshCount&&v.renderer.info.programs.length===programCount,
              'reloading VFX changed active geometry or shader count')
      }
      // One genuine GLB shared by ten separate skeletons in the barrage fixture.
      await v.prepareBattle(mono);
      check(!RiftModels.keys().includes('lux-base'),'unreferenced champion retained');
      check(!v.fx.native.packs.size,'unselected GPU packs retained');
      const actors=Array.from({length:10},()=>RiftModels.take('ashe-base',v.scene));
      check(new Set(actors.map(a=>a.mixer)).size===10,'actors share a mixer');
      check(new Set(actors.map(a=>a.clips.attack)).size===1,'duplicated clips');
      const bones=new Set();
      for(const a of actors)a.root.traverse(o=>{if(o.skeleton?.boneTexture)bones.add(o.skeleton.boneTexture)});
      check(bones.size===actors.length,'expected one bone texture per Ashe actor');
      for(const a of actors)RiftModels.drop(a);
      const after=RiftModels.keys().length;
      await v.prepareBattle(ui.lineup);
      check(RiftModels.keys().length===before,'roster not restored');
      // Ashe stays pinned, retaining nine additional warmed rigs in the actor
      // pool. A second cycle must not allocate another set of them.
      const extras=bones.size-ui.lineup.filter(h=>h.key==='ashe').length;
      const restored=()=>v.fx.native.packs.size===2&&v.renderer.info.memory.textures===textureCount+extras&&
        v.renderer.info.memory.geometries===meshCount&&v.renderer.info.programs.length===programCount;
      check(restored(),'reentry leaked or lost textures');
      await v.prepareBattle(mono);await v.prepareBattle(ui.lineup);
      check(restored(),'memory continued growing after one full cycle');
      return {before,after,programCount,textureCount,meshCount,retainedBoneTextures:extras}
    }""")
    print('Resource reuse and eviction',result,flush=True)
    assert not errors,errors
    page.close()


def fallback(browser):
    page, errors=load(browser)
    page.evaluate("""()=>{
      const append=document.head.append.bind(document.head);
      document.head.append=(...nodes)=>{
        if(nodes[0].src?.endsWith('battle-textures.js')){
          return queueMicrotask(()=>nodes[0].dispatchEvent(new Event('error')));
        }
        return append(...nodes)
      };
    }""")
    page.locator('#enter').click()
    page.wait_for_function("RiftTest.view.frame?.projectiles.length")
    assert page.evaluate("""()=>{
      const v=RiftTest.view;
      return !v.fx?.ready&&!v.fx?.drawn.size&&!RiftTest.loading&&!RiftTest.paused
    }""")
    assert not errors,errors
    print('Optional texture failure retained playable basic rendering',flush=True)
    page.close()


def native_fallback(browser):
    page,errors=load(browser)
    page.evaluate("""async()=>{
      const {view,ui}=RiftTest;
      const append=document.head.append.bind(document.head);
      document.head.append=(...nodes)=>{
        if(nodes[0].src?.endsWith('/ahri-spells.js')){
          document.head.append=append;
          return queueMicrotask(()=>nodes[0].dispatchEvent(new Event('error')))
        }
        return append(...nodes)
      };
      await view.prepareBattle(ui.lineup);
      const packs=view.fx.native;
      if(!view.fx.ready||packs.has('Ahri.Q')||!packs.has('Lux.E'))throw Error('failure was not isolated');
      await view.prepareBattle(ui.lineup);
      if(!packs.has('Ahri.E')||packs.packs.size!==2)throw Error('missing pack did not retry')
    }""")
    assert not errors,errors
    print('Skin pack failure isolated and recovered on next load',flush=True)
    page.close()


def effects(browser,width=1920,height=1080,script='effects_scenes.js'):
    page,errors=load(browser,width,height)
    page.add_script_tag(path=str(ENGINE/'client/core.js'))
    result=page.evaluate(Path(__file__).with_name(script).read_text('utf8'))
    print("Effects", width,height,result,flush=True)
    assert not errors,errors
    page.close()


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--loading",action="store_true")
    parser.add_argument("--effects",action="store_true")
    parser.add_argument("--high-res",action="store_true")
    parser.add_argument("--resources",action="store_true")
    parser.add_argument("--skin-groups",action="store_true")
    args=parser.parse_args()
    with sync_playwright() as pw:
        browser=launch(pw)
        try:
            if args.loading:
                entry(browser)
                retry(browser)
            if args.resources:
                resources(browser)
                fallback(browser)
                native_fallback(browser)
            if args.skin_groups:
                effects(browser,script='skin0_group.js')
            if args.effects:
                effects(browser)
                if args.high_res:
                    effects(browser,2560,1440)
                    effects(browser,3840,2160)
        finally:
            browser.close()
