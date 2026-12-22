"""Check the live WASM event stream against the single-player renderer."""
from browser import ROOT, create_page, launch, sync_playwright
from display_bench import opens


def verify(page):
    errors = opens(page, (ROOT / "峽谷對戰.html").as_uri() + "?measure=1&seed=7001")
    page.add_script_tag(path=str(ROOT / "client/core.js"))
    result = page.evaluate("""() => {
      const w = new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm), c => c.charCodeAt(0)));
      const v = RiftTest.view;
      const check = (ok, msg) => { if (!ok) throw Error(msg) };
      const paint = (frame, initial=false) => {
        const now = frame.tick * RiftContent.tick_ms;
        v.frameIn(frame, now, initial);
        v.render(now, 1/60, null);
      };
      const has = (f, name) => f.events.some(e => e.kind===name && e.source?.slot===0);
      const outcomes = [];
      for (const early of [true, false]) {
        w.start(42, null);
        w.submit(0, {Move:{x:-250, y:220}});
        w.submit(5, {Move:{x:150, y:-150}});
        w.run(Math.ceil(19167/RiftContent.tick_ms));
        const base = w.delta(0);
        paint(base,true);
        const foe = base.units.find(u=>u.seat===5);
        check(foe, 'target outside vision');
        w.submit(0, {Attack:foe.id});
        w.run(1);
        const start = w.delta(0);
        paint(start);
        const actor = v.actors.get(0);
        check(has(start, 'Basic') && !has(start, 'BasicRelease'), 'windup event');
        check(actor.trigger?.anim==='attack' && actor.lock>0, 'attack pose');
        const end = start.units.find(u=>u.seat===0).windup;
        w.run(end - w.tick + (early ? -4 : 1));
        const release = w.delta(0);
        paint(release);
        check(has(release,'BasicRelease')===!early, 'release timing');
        const flying = f=>f.projectiles.some(p=>p.kind==='Attack' && p.owner?.slot===0);
        check(flying(release)===!early, 'arrow before move');
        w.submit(0, {Move:{x:-1100,y:1100}});
        w.run(1);
        const move = w.delta(0);
        paint(move);
        check(flying(move)===!early, 'arrow after move');
        check(!v.triggers.has(0) && actor.lock===0, 'stale attack pose');
        w.run(Math.ceil(500/RiftContent.tick_ms));
        const result=w.delta(0);
        check(has(result,'Hit')===!early, 'hit after move');
        outcomes.push({early,hit:has(result,'Hit')});
      }
      w.start(42, null);
      w.submit(1,{Learn:'Q'});
      w.submit(1,{Move:{x:-250,y:220}});
      w.submit(5,{Move:{x:100,y:-100}});
      w.run(Math.ceil(19167/RiftContent.tick_ms));
      const laneView=w.delta(1);
      paint(laneView,true);
      const garen=v.actors.get(1),enemy=laneView.units.find(u=>u.seat===5);
      w.submit(1,{Cast:{slot:'Q',point:laneView.me.pos,target:null}});
      w.run(1);
      const armed=w.delta(1);
      paint(armed);
      check(armed.me.stance-armed.tick===Math.ceil(4500/RiftContent.tick_ms)-1 && !v.triggers.has(1),'empty Q swing');
      w.submit(1,{Attack:enemy.id});
      w.run(1);
      paint(w.delta(1));
      const runClip=garen.current.getClip().name;
      check(runClip==='run_spell1','Q running clip: '+runClip);
      for(let n=0;n<60&&!v.triggers.has(1);n++){w.run(1);paint(w.delta(1))}
      const strikeClip=garen.current.getClip().name;
      check(strikeClip==='spell1','Q attack clip: '+strikeClip);
      const start=w.tick;
      w.submit(1,{Move:{x:-800,y:800}});
      let hit=false;
      for(let n=0;n<25;n++){
        w.run(1);
        const frame=w.delta(1);
        paint(frame);
        if(frame.events.some(e=>e.kind==='BasicRelease'&&e.source?.slot===1)){
          check(frame.units.find(u=>u.seat===5).effects.silenced>frame.tick,'no Q silence');
          hit=true;
          break;
        }
      }
      const windup=w.tick-start;
      check(hit&&windup===10,'Q failed to commit');
      w.run(1);paint(w.delta(1));
      check(garen.current.getClip()===garen.clips.walk,'Q recovery should allow walking');
      w.start(42, null);
      w.run(Math.ceil(40000/RiftContent.tick_ms));
      const f=w.delta(0);
      paint(f,true);
      const wave=f.units.filter(u=>u.lane===1 && ['Melee','Caster'].includes(u.kind) && u.hp===u.max_hp);
      check(wave.length===6,'first full-health mid wave');
      v.locked=false;
      v.focus=wave[2].pos;
      v.render(40000, 1/60, null);
      const bars = v.records.filter(r=>wave.includes(r.u)).filter(r=>{
        const y=Math.round(r.top-8)+2;
        const pixel=v.ctx.getImageData(Math.round(r.p.x),y,1,1).data;
        return pixel[1]>100 && pixel[2]>150 && pixel[3]===255;
      });
      check(bars.length===6,'full hp bars: '+bars.length);
      // Use the live, interpolated wave on the terrain. Pick well outside
      // the old combat radius and inside the independent selection radius.
      for(const rec of bars){
        const p=v.project(rec.x+90,rec.y,rec.base+rec.pickHeight/2);
        check(p.x-rec.p.x>rec.r,'test point within old body radius');
        check(v.hit(p.x,p.y,'ally')===rec.u,'missed minion selection margin');
      }
      w.start(42, null);
      w.submit(0,{Move:{x:-460,y:410}});
      // Wait for a visible last-hit window, independent of the wave's rounded attack periods.
      w.run(Math.ceil(50000/RiftContent.tick_ms));
      let lane,minion;
      while(w.tick*RiftContent.tick_ms<55000){
        lane=w.delta(0);
        minion=lane.units.find(u=>u.team==='Red'&&u.kind==='Melee'&&u.in_range&&u.hp<=lane.me.ad);
        if(minion)break;
        w.run(1);
      }
      check(minion,'missing last-hit opportunity');
      paint(lane,true);
      const rec=v.records.find(r=>r.u===minion);
      const p=v.project(rec.x,rec.y,rec.base+rec.pickHeight/2);
      const picked=v.hit(p.x,p.y,'enemy');
      check(picked===minion,'adjacent minion intercepted the last hit');
      w.submit(0,{Attack:picked.id});
      w.run(Math.ceil(667/RiftContent.tick_ms));
      const earned=w.delta(0),reward=earned.events.find(e=>e.kind==='LastHit');
      check(reward?.value===20 && earned.me.cs===1, 'actual CS reward');
      paint(earned);
      const gold=()=>v.effects.filter(e=>e.kind==='gold');
      check(gold().length===1&&gold()[0].gold===reward.value,'missing earned gold');
      const time=earned.tick*RiftContent.tick_ms;
      v.render(time+110,1/60,null);
      const pos=v.actorPoint(earned.me.pos.x,earned.me.pos.y,270);
      const pixels=v.ctx.getImageData(pos.x-50,pos.y-75,100,60).data;
      check(pixels.some((value,i)=>i%4===0&&value===255&&pixels[i+1]===224&&pixels[i+2]===124),
            'gold label not drawn');
      v.render(time+1020,1/60,null);
      check(!gold().length,'expired gold');
      const other={...reward,source:{slot:1,generation:1}};
      paint({...earned,events:[other,{...reward,kind:'Gold'}]});
      check(!gold().length,'unrelated gold');
      paint({...earned,events:[reward,{...reward,value:14}]});
      check(gold().length===1&&gold()[0].gold===34,'same-tick last hits');
      return {outcomes, bars:bars.length, lastHit:reward.value, runClip, strikeClip, windup};
    }""")
    assert not errors, errors
    print(result)


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = launch(pw, default_compositor=True)
        try:
            verify(create_page(browser))
        finally:
            browser.close()
