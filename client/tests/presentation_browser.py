"""Read-only browser probes against the local offline build. No release or AI job."""
import argparse
import json
from pathlib import Path
import sys

ENGINE = Path(__file__).resolve().parents[2]
DISPLAY_SIZES = ((1920,1080),(2560,1440),(3840,2160))
sys.path.insert(0, str(ENGINE / "tools"))
from browser import launch, sync_playwright


def load(browser, width=1920, height=1080, scenario="Teamfight", scale=1):
    page = browser.new_page(viewport={"width": width, "height": height}, device_scale_factor=scale)
    errors = []
    page.on("pageerror", lambda err: errors.append(str(err)[:350]))
    page.on("console", lambda msg: errors.append(msg.text[:250]) if msg.type == "error" else None)
    page.set_default_timeout(60000)
    uri = (ENGINE / "峽谷對戰.html").as_uri()
    page.goto(f"{uri}?measure=1&seed=7001&scenario={scenario}&teams=fixed")
    page.wait_for_function("window.RiftTest?.ready || !document.querySelector('#error').hidden")
    assert not errors and page.locator("#error").is_hidden(), (errors, page.locator("#error p").text_content())
    return page, errors


def opening_check(browser, scale=1):
    """Report cold frame gaps separately from the warmed-up 60 s benchmark."""
    page = browser.new_page(viewport={"width":1920, "height":1080}, device_scale_factor=scale)
    errors=[]
    page.on("pageerror",lambda e: errors.append(str(e)))
    page.add_init_script("""(() => {
      const probe=window.bootCheck={prepared:false,practice:false,interactive:false};
      const observe=new MutationObserver(()=>{
        const hud=document.querySelector('#hud');
        if(!hud || hud.hidden || window.RiftTest?.ready)return;
        const skills=hud.querySelectorAll('#skills .ability');
        if(!skills.length)return;
        probe.prepared=true;
        if(!hud.querySelector('#practiceTools').hidden)probe.practice=true;
        const rect=skills[0].getBoundingClientRect();
        const top=document.elementFromPoint(rect.x+rect.width/2,rect.y+rect.height/2);
        if(!hud.inert||hud.contains(top)||parseInt(getComputedStyle(hud).zIndex)>=0)probe.interactive=true;
      });
      observe.observe(document,{subtree:true,childList:true,attributes:true,attributeFilter:['hidden','inert']});
      window.doneBoot=()=>{observe.disconnect();return probe};
    })()""")
    page.goto((ENGINE / "峽谷對戰.html").as_uri()+"?measure=1&seed=7001&scenario=Teamfight&teams=fixed")
    page.wait_for_function("window.RiftTest?.ready || !document.querySelector('#error').hidden",timeout=60000)
    boot=page.evaluate("""()=>{
      const h=document.querySelector('#hud');
      return {...doneBoot(),hidden:h.hidden,restored:!h.inert&&!h.style.zIndex&&h.querySelector('#practiceTools').hidden,ready:RiftTest.ready};
    }""")
    assert boot==dict(prepared=True,practice=True,interactive=False,hidden=True,restored=True,ready=True),boot
    page.locator('#enter').click()
    page.wait_for_function("RiftTest.view.frame?.tick>=186")
    result=page.evaluate("""()=>{
      const s=RiftTest.stats, rows=s.frames.filter(row=>row[0]>=(s.controlsAt||0));
      const gaps=rows.slice(1).map((r,i)=>r[0]-rows[i][0]).sort((a,b)=>a-b);
      const hud=document.querySelector('#hud');
      return {readyMs:s.loaded,preflight:s.warmMs,entryMs:s.entryMs,frames:rows.length,over33:gaps.filter(t=>t>33).length,
        max:gaps.at(-1),p99:gaps[Math.ceil(.99*gaps.length)-1],lost:s.lost,
        restored:!hud.hidden&&!hud.inert&&!hud.style.zIndex};
    }""")
    print("Opening",result,flush=True)
    assert not errors and not result["lost"] and result["restored"], (errors,result)
    page.close()


def benchmark(browser, scale=1):
    page, errors = load(browser, scale=scale)
    page.locator("#enter").click()
    page.wait_for_function("RiftTest.frame?.tick * RiftContent.tick_ms >= 10000")
    page.evaluate("""() => {
      const view=RiftTest.view, original=view.render;
      const start=RiftTest.frame.tick;
      window.measurement={start,frames:[],done:false};
      view.render=function(...args){
        const begin=performance.now();
        const slice=original.apply(this,args);
        const end=performance.now(), m=window.measurement;
        if(m.done)return slice;
        const tick=RiftTest.frame.tick;
        m.frames.push([args[0],end,end-begin,this.renderer.info.render.calls,
          this.frame.units.some(u=>u.spin),this.motion.samples.length,this.garenSpin?.count??0,this.fx?.sprites?.geometry.instanceCount??0,
          this.fx?.arrows?.count??0,this.fx?.drawn.size??0,
          this.fx?.native?.get('Ahri')?.batch.n??0,this.fx?.native?.get('Lux')?.batch.n??0,
          [...(this.fx?.native?.packs.values()??[])].reduce((n,p)=>n+p.batch.dropped,0)+
            [...(this.fx?.roster?.packs.values()??[])].reduce((n,p)=>n+p.b.dropped,0),
          [...(this.fx?.roster?.packs.values()??[])].reduce((n,p)=>n+p.b.n,0)]);
        if((tick-start)*RiftContent.tick_ms>=60000) {
          m.done=true;m.end=tick;this.render=original;
        }
        return slice;
      };
    }""")
    page.wait_for_function("measurement.done", timeout=125000)
    info = page.evaluate("""() => {
      const gl=RiftTest.view.renderer.getContext(), ext=gl.getExtension('WEBGL_debug_renderer_info');
      const {frames:r,start,end}=measurement;
      const delta=(rows,k)=>rows.slice(1).map((v,i)=>v[k]-rows[i][k]);
      const mean=x=>x.reduce((a,b)=>a+b,0)/x.length;
      const percentile=(x,p)=>x.sort((a,b)=>a-b)[Math.ceil(x.length*p)-1];
      const spin=r.filter(x=>x[4]);
      const gaps=delta(r,0);
      return {rules:RiftContent.rules_hash, tickMs:RiftContent.tick_ms, seed:7001, start,end,
        gpu:ext&&gl.getParameter(ext.UNMASKED_RENDERER_WEBGL),
        width:gl.drawingBufferWidth,height:gl.drawingBufferHeight,
        frames:r.length,fps:1000/mean(gaps),frameP99:percentile(gaps,.99),
        submitP99:percentile(delta(r,1),.99),over25:gaps.filter(x=>x>25).length,
        medianRender:percentile(r.map(x=>x[2]),.5),drawCalls:mean(r.map(x=>x[3])),
        peakCalls:Math.max(...r.map(x=>x[3])),spinFrames:spin.length,
        spinCalls:mean(spin.map(x=>x[3])),spinMedianRender:percentile(spin.map(x=>x[2]),.5),
        vfx:!!RiftTest.view.fx?.ready,peakSprites:Math.max(...r.map(x=>x[7])),
        skinFrames:r.filter(x=>x[10]+x[11]+x[13]>0).length,
        peakSkinVertices:Math.max(...r.map(x=>x[10]+x[11]+x[13])),
        skinDrops:r.reduce((n,x)=>n+x[12],0),
        peakArrows:Math.max(...r.map(x=>x[8])),peakShots:Math.max(...r.map(x=>x[9])),
        peakSamples:Math.max(...r.map(x=>x[5])),particleAddon:!!RiftTest.view.garenSpin,
        peakParticles:Math.max(...r.map(x=>x[6])),
        lost:RiftTest.stats.lost,errors:RiftTest.stats.errors}
    }""")
    print(json.dumps(info, ensure_ascii=False), flush=True)
    assert not errors and not info['errors'] and not info['lost'], errors
    assert not info['skinDrops'], info
    if scale==2:
        assert (info['width'],info['height'])==(2560,1440),info
    assert info['spinFrames'] and (not info['particleAddon'] or info['peakParticles'])
    page.close()


def frame_limit_check(browser):
    """Feed high-refresh callbacks to the real Client loop, counting rendered frames."""
    page=browser.new_page(viewport={"width":1280,"height":720})
    errors=[]
    page.on('pageerror',lambda e:errors.append(str(e)))
    page.add_init_script("""(()=>{
      const raf=window.requestAnimationFrame.bind(window);
      window.requestAnimationFrame=fn=>{
        if(fn.name!=='animate'||!window.manual)return raf(fn);
        window.drawNext=fn;
        return 0;
      };
    })()""")
    page.goto((ENGINE/'峽谷對戰.html').as_uri()+'?measure=1&seed=7001&teams=fixed')
    page.wait_for_function('window.RiftTest?.ready',timeout=60000)
    page.locator('#practiceStart').click()
    page.wait_for_function('RiftTest.view.frame?.tick>6&&!RiftTest.loading')
    page.evaluate('RiftTest.pause(true)')
    page.wait_for_function('RiftTest.view.motion.frozen')
    page.evaluate('window.manual=true')
    page.wait_for_function('!!window.drawNext')
    counts=page.evaluate("""()=>{
      const counts={},v=RiftTest.view;
      let origin=performance.now()+1000;
      for(const hz of [30,60,75,120,144,165,240]){
        const before=v.frameNo;
        for(let i=0;i<hz;i++)drawNext(Math.round((origin+i*1000/hz)*10)/10);
        counts[hz]=v.frameNo-before;
        origin+=2000;
      }
      return counts
    }""")
    print('Display Hz to rendered frames in one second',counts,flush=True)
    assert all(count==min(60,int(hz)) for hz,count in counts.items()),counts
    assert not errors,errors
    page.close()


def watch_check(browser):
    """Use real WASM frames over the spectator entry with deterministic message/paint timing."""
    page = browser.new_page(viewport={"width":1280, "height":720}, device_scale_factor=1)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.add_init_script("""(() => {
      const raf = window.requestAnimationFrame.bind(window);
      window.requestAnimationFrame = fn => {
        if (fn.name !== 'animate') return raf(fn);
        window.paintOnce = fn;
        return 0;
      };
      window.WebSocket = class {
        constructor(){window.testSocket=this;this.readyState=1;}
        send(){}
      };
    })()""")
    page.goto((ENGINE / "峽谷對戰.html").as_uri()+"?measure=1&live=watch&worlds=1&port=5418&rate=1#"+"1"*48)
    page.wait_for_function("!!(window.testSocket && window.paintOnce) || !document.querySelector('#error').hidden", timeout=30000)
    assert not errors and page.locator("#error").is_hidden(), (errors, page.locator("#error p").text_content())
    page.add_script_tag(path=str(ENGINE / "client/core.js"))
    result = page.evaluate("""() => {
      const w=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm),c=>c.charCodeAt(0)));
      const v=RiftTest.view,ui=RiftTest.ui,ms=RiftContent.tick_ms;
      const check=(ok,reason)=>{if(!ok)throw Error(reason)};
      const cue=[], audio=LocalSound.frame, events=[];
      LocalSound.frame=(f,focus)=>{for(const e of f.events)cue.push([e.id,f.tick]);audio(f,focus)};
      const send=(f,initial=false,paused=false)=>testSocket.onmessage({data:JSON.stringify({
        type:'frame',index:0,frame:f,initial,paused})});
      let lastMapTick=-1;
      const originalMap=ui.drawMap;
      ui.drawMap=function(){lastMapTick=ui.f.tick;return originalMap.call(this)};
      const paint=t=>{paintOnce(t*ms);events.push(...v.frame.events.map(e=>e.id));
        check(ui.f.tick===v.frame.tick,'HUD diverged from world');};
      check(v.motion.buffer===8,'watch buffer');
      // The release and impact ticks below depend on Ashe firing at Ezreal.
      const roster=w.description.roster.slice();
      roster[0]='Ashe';roster[5]='Ezreal';
      w.start(7001,null,{map:'Fixture',roster});
      w.submit(0,{Move:{x:-225,y:-440}});
      w.submit(5,{Move:{x:225,y:-440}});
      w.run(228);
      const base=w.delta(0),enemy=base.units.find(u=>u.seat===5);
      w.submit(0,{Attack:enemy.id});
      let release,hit,shotFrame;
      const real=performance.now.bind(performance);
      try{
        for(let t=232;t<=248;t+=4){
          w.run(4);
          const f=w.delta(0);
          performance.now=()=>t*ms;
          send(f,t===232);paint(t);
          if(t===240){
            release=f.events.find(e=>e.kind==='BasicRelease');
            check(release?.tick===239,'fixture: expected release 239');
            check(!cue.some(([i])=>i===release.id),'audio consumed release at arrival');
            check(v.frame.tick===232,'latest frame leaked into displayed state');
            check(!v.frame.projectiles.length,'arrow before release');
          }
          if(t===244){
            paint(246.4);check(!events.includes(release.id),'early shot');
            paint(247);check(events.includes(release.id),'missing release');
          }
          if(t===248){
            hit=f.events.find(e=>e.kind==='Hit');
            check(hit?.tick===245 && !f.projectiles.length,'fixture: expected contact 245');
            check(v.frame.tick===240 && v.frame.projectiles.length===1,'arrow removed before display reached hit');
            check(!v.effects.some(e=>e.kind==='damage'),'early damage text');
            check(ui.f.units.find(u=>u.seat===5).hp===enemy.hp,'early HP loss');
            shotFrame=f;
          }
        }
        performance.now=()=>252*ms;
        w.run(4);
        // Leave at least one 60 Hz paint interval between adjacent probes.
        const next=w.delta(0);send(next);paint(252.4);
        check(!events.includes(hit.id),'early hit');
        paint(253);
        check(v.effects.filter(fx=>fx.kind==='damage').length===1,'hit not presented once');
        check(cue.filter(([i,t])=>i===hit.id&&t===245).length===1,'hit not synchronized');
        send(next,false,true);paint(254);
        const frozen=v.frame.tick;
        paint(389);check(v.frame.tick===frozen,'pause advanced combat');
        performance.now=()=>390*ms;
        send(next);paint(390);
        ui.selected=5;
        paint(392.4);
        const oldHP=document.querySelector('#target small')?.textContent;
        paint(393);
        check(ui.f.units.find(u=>u.seat===5).hp<enemy.hp,'discrete HP sample missing');
        check(oldHP&&oldHP!==document.querySelector('#target small')?.textContent,'DOM HP one frame behind');
        check(lastMapTick===v.frame.tick,'minimap one frame behind');
        const lost={...next,tick:256,events:[],units:next.units.filter(u=>u.seat!==5)};
        performance.now=()=>393.8*ms;
        send(lost);paint(393.8);
        check(document.querySelector('#target').hidden&&!v.actors.has(5),'hidden enemy still selected');
        check(events.filter(i=>i===release.id).length===1,'duplicate release');
        check(events.filter(i=>i===hit.id).length===1,'duplicate hit');
        send({...shotFrame,route:{...shotFrame.route,generation:2}},true);paint(395);
        check(!v.effects.length&&!v.triggers.size&&!v.fallen.length,'old match leaked into next one');
        // A native spectator frame can carry the end flag without a
        // separate Worker "end" message, right before resubscription.
        w.start(7001,null,{map:'Fixture',limit:12});
        performance.now=()=>400*ms;
        send(w.delta(0),true);paint(400);
        for(const t of [4,8,12]){
          w.run(4);performance.now=()=>(400+t)*ms;
          send(w.delta(0));paint(400+t);
        }
        check(v.frame.truncated&&v.frame.tick===w.tick,'spectator missed final state');
        return {release:release.tick,hit:hit.tick,pausedAt:frozen,terminal:w.tick};
      }finally{performance.now=real;LocalSound.frame=audio}
    }""")
    print("Watch", result, flush=True)
    assert not errors, errors
    page.close()


def play_check(browser):
    """Real click, Worker, seat switch and in-memory replay with no file download."""
    page, errors = load(browser)
    page.locator("#enter").click()
    page.wait_for_function("RiftTest.view.frame?.tick>6")
    page.evaluate("""() => {
      const world=RiftTest.view.world;
      world.addEventListener('pointerdown',()=>{
        window.clickState={received:RiftTest.frame.tick, displayed:RiftTest.view.frame.tick,
          sent:RiftTest.stats.inputs.at(-1)?.tick, marker:RiftTest.view.effects.at(-1)?.kind};
      },{once:true});
    }""")
    page.mouse.click(1480, 368, button='right')
    state = page.evaluate("clickState")
    assert state["sent"] == state["received"] and state["marker"] in ("move","attack"), state
    page.wait_for_function("RiftTest.stats.receipts.length>0")
    assert page.evaluate("RiftTest.view.motion.buffer===1.1 && !RiftTest.stats.receipts[0].error")
    page.evaluate("RiftTest.pause(true)")
    page.wait_for_function("RiftTest.paused && RiftTest.view.motion.frozen")
    page.evaluate("""async () => {
      const {view:v,ui}=RiftTest, snapshot=()=>JSON.stringify([
        v.frame.tick,ui.f.tick,v.focus,[...v.actors.values()].map(a=>a.current?.time),
        v.garenSpin?.count??0,v.effects.filter(e=>!['attack','move'].includes(e.kind))
      ]);
      const before=snapshot();
      for(let i=0;i<5;i++)await new Promise(requestAnimationFrame);
      if(snapshot()!==before)throw Error('paused combat changed');
      RiftTest.switchSeat(6)
    }""")
    page.wait_for_function("RiftTest.view.frame?.seat===6 && RiftTest.ui.f?.seat===6")
    assert page.evaluate("RiftTest.view.motion.samples.every(s=>s.frame.seat===6) && !RiftTest.view.motion.pending.length")
    page.evaluate("RiftTest.pause(false)")
    page.wait_for_function("!RiftTest.paused && RiftTest.view.motion.samples.length>=4")
    page.evaluate("RiftTest.returnLobby()")
    page.add_script_tag(path=str(ENGINE / "client/core.js"))
    page.evaluate("""() => {
      const w=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm),c=>c.charCodeAt(0)));
      w.start(7001,null,{map:'Fixture',record:true});
      w.submit(0,{Move:{x:-225,y:-440}});w.submit(5,{Move:{x:225,y:-440}});
      w.run(228);w.submit(0,{Attack:w.delta(0).units.find(u=>u.seat===5).id});
      w.run(150);
      const tape=w.tape();
      RiftTest.choose(0);
      RiftTest.start({...tape,version:-1});
      if(!document.querySelector('#replayNotice').open||RiftTest.playing)throw Error('version guard');
      document.querySelector('#replayNotice').close();
      const seen=[],audio=LocalSound.frame;
      LocalSound.frame=(f,...rest)=>{
        for(const e of f.events)seen.push([e.id,e.tick,f.tick,e.kind]);
        audio(f,...rest);
      };
      window.replayCues=seen;
      RiftTest.start(tape);
    }""")
    page.wait_for_function("RiftTest.view.frame?.tick>=3")
    assert page.evaluate("RiftTest.view.motion.buffer===1.25")
    for speed in [2,4,8,16,0.5,1,2,4]:
        page.locator("#toggleSpeed").click()
        assert page.evaluate("RiftTest.view.motion.speed") == speed
        assert page.evaluate("RiftTest.view.motion.buffer") == max(1,speed*1.25)
    page.wait_for_function("RiftTest.stats.final?.verified && RiftTest.view.frame.tick===RiftTest.stats.final.tick")
    final = page.evaluate("""() => {
      const cues=replayCues, v=RiftTest.view;
      return {tick:v.frame.tick, verified:RiftTest.stats.final.verified, count:cues.length,
        unique:new Set(cues.map(x=>x[0])).size, early:cues.some(x=>x[1]>x[2]),
        releases:cues.filter(x=>x[3]==='BasicRelease').length,
        pending:v.motion.pending.length, synced:RiftTest.ui.f.tick===v.frame.tick}
    }""")
    print("Play", state, "Replay", final, flush=True)
    assert final["count"] == final["unique"] and final["releases"] and not final["early"], final
    assert final["synced"] and not final["pending"] and not errors, errors
    page.close()


def native_check(browser):
    """Exercise the existing local viewer, switching two watched worlds in memory."""
    sys.path.insert(0, str(ENGINE / "python"))
    from multiplay import PoolRun

    for mode in ("play", "watch"):
        watch = mode == "watch"
        with PoolRun(mode=mode, count=2 if watch else 1, threads=1, rate=1) as run:
            page=browser.new_page(viewport={"width":1280,"height":720})
            errors=[]
            page.on("pageerror",lambda e: errors.append(str(e)))
            run.run_thread(20)
            page.goto(run.url(measure=True, fixed=1))
            page.wait_for_function("window.RiftTest?.view?.frame?.tick>15 || !document.querySelector('#error').hidden")
            assert page.locator("#error").is_hidden() and not errors, errors
            if watch:
                first=page.evaluate("RiftTest.view.frame.route.match_id")
                page.locator('#nextMatch').click()
                page.wait_for_function("id=>RiftTest.view.frame?.route.match_id!==id && RiftTest.view.motion.samples.length>=3", arg=first)
                page.wait_for_function("RiftTest.ui.f?.seat===RiftTest.view.frame.seat")
            else:
                page.mouse.click(980,280,button="right")
                page.wait_for_function("RiftTest.stats.receipts.length")
            results=page.evaluate("""()=>{
              const {motion:m,frame:f}=RiftTest.view;
              return {buffer:m.buffer,display:f.tick,latest:RiftTest.frame.tick,
                synced:RiftTest.ui.f.tick===f.tick&&m.samples.every(s=>
                  s.frame.route.match_id===f.route.match_id&&s.frame.route.generation===f.route.generation),
                samples:m.samples.length,received:RiftTest.stats.receipts.length}
            }""")
            print("Native",mode,results,flush=True)
            assert results["buffer"]==(8 if watch else 1.1) and results["synced"], results
            assert not errors and not run.error, (errors,run.error)
            page.close()


def embedded_check(browser):
    """Shared view also loads in a page that omits the optional spin add-on."""
    page=browser.new_page(viewport={"width":1280,"height":720})
    errors=[]
    page.on("pageerror",lambda err: errors.append(str(err)[:350]))
    for name in ("garen-e-data.js","garen-spin.js"):
        page.route("**/"+name,lambda route: route.fulfill(body="",content_type="application/javascript"))
    page.goto((ENGINE/"峽谷對戰.html").as_uri()+"?measure=1&scenario=Teamfight&teams=fixed&seed=7001")
    page.wait_for_function("window.RiftTest?.ready || !document.querySelector('#error').hidden")
    assert not errors and page.locator("#error").is_hidden(), (errors,page.locator("#error p").text_content())
    page.locator("#enter").click()
    page.wait_for_function("RiftTest.view.frame?.tick>8")
    page.evaluate("""() => {
      const v=RiftTest.view;
      const tick=v.frame.tick;
      v.render(performance.now()+300,0,null);
      if(v.frame.tick!==tick)throw Error('zero-delta render advanced embedded view');
    }""")
    assert not errors,errors
    print("Embedded view without optional effects OK",flush=True)
    page.close()


def scenes(browser, width, height, script="presentation_scenes.js"):
    page,errors=load(browser,width,height)
    page.evaluate("RiftTest.view.prepareBattle(RiftTest.ui.lineup)")
    page.add_script_tag(path=str(ENGINE / "client/core.js"))
    result=page.evaluate(Path(__file__).with_name(script).read_text("utf8"))
    print(width, height, result, flush=True)
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--opening", action="store_true")
    parser.add_argument("--frame-limit", action="store_true")
    parser.add_argument("--hidpi", action="store_true", help="Opening and benchmark at 1920x1080 CSS, 2x display scale")
    parser.add_argument("--bench", action="store_true")
    parser.add_argument("--watch", action="store_true")
    parser.add_argument("--play", action="store_true")
    parser.add_argument("--native", action="store_true")
    parser.add_argument("--embedded", action="store_true")
    parser.add_argument("--scenes", action="store_true")
    parser.add_argument("--p3", action="store_true", help="Check the five base rigs against the local WASM")
    parser.add_argument("--high-res", action="store_true")
    args = parser.parse_args()
    with sync_playwright() as pw:
        chrome = launch(pw)
        try:
            if args.opening:
                opening_check(chrome,scale=2 if args.hidpi else 1)
            if args.frame_limit:
                frame_limit_check(chrome)
            if args.bench:
                benchmark(chrome,scale=2 if args.hidpi else 1)
            if args.watch:
                watch_check(chrome)
            if args.play:
                play_check(chrome)
            if args.native:
                native_check(chrome)
            if args.embedded:
                embedded_check(chrome)
            sizes = DISPLAY_SIZES if args.high_res else DISPLAY_SIZES[:1]
            for width, height in sizes:
                if args.scenes or (args.high_res and not args.p3 and width != 1920):
                    scenes(chrome, width, height)
                if args.p3:
                    scenes(chrome, width, height, "p3_scenes.js")
        finally:
            chrome.close()
