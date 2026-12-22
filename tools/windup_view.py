"""Single-world Chrome checks of pre-hit poses and projectile silhouettes."""
from browser import ROOT, create_page, launch, sync_playwright
from display_bench import opens


def verify(page):
    errors = opens(page, (ROOT / "峽谷對戰.html").as_uri() + "?measure=1&seed=7001")
    page.add_script_tag(path=str(ROOT / "client/core.js"))
    report = page.evaluate("""() => {
      const w=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm), c=>c.charCodeAt(0)));
      const ticks=ms=>Math.ceil(ms/RiftContent.tick_ms);
      const v=RiftTest.view, check=(ok,msg)=>{if(!ok)throw Error(msg)};
      const pose=()=>v.actors.get(6).current;
      function paint(initial=false,seat=0){
        const f=w.delta(seat),now=f.tick*RiftContent.tick_ms;
        v.frameIn(f,now,initial);v.render(now,RiftContent.tick_ms/1000,null);
        return f
      }
      const casts={};
      for(const [slot,duration] of [['Q',ticks(750)],['E',ticks(250)],['R',ticks(366.7)]]){
        w.start(42,null,{map:'Teamfight'});
        if(slot!=='Q')w.run(ticks(750)+1);
        const base=paint(true);
        w.submit(6,{Flash:base.me.pos});
        if(slot!=='Q')w.submit(6,{Cast:{slot,point:base.me.pos,target:slot==='R'?base.me.id:null}});
        w.run(1);
        const f=paint(),caster=f.units.find(u=>u.seat===6);
        const expected='spell'+('QWER'.indexOf(slot)+1);
        check(caster.cast_pose.slot===slot,slot+' missing pose');
        check(caster.cast_pose.finish-base.tick===duration,'deadline '+slot);
        check(pose().getClip().name===expected,'wrong clip '+slot);
        const swing=v.triggers.get(6);
        let prev=pose().time;
        for(let i=1;i<duration;i++){
          w.run(1);const step=paint();
          check(pose().time>prev,slot+' frozen at '+i);
          check(!step.events.some(e=>e.kind==='Hit'&&e.source?.slot===6&&e.target?.slot===0),
                slot+' premature hit');
          prev=pose().time;
        }
        w.run(1);const end=paint();
        if(slot!=='E')check(end.events.some(e=>e.kind==='Hit'&&e.source?.slot===6&&e.target?.slot===0),
                           slot+' missing hit');
        check(v.triggers.get(6)===swing&&pose().time>=prev,'clip restarted at release '+slot);
        casts[slot]={ticks:duration,clip:expected,contact:prev};
      }
      w.start(42,null);
      w.submit(0,{Move:{x:-80,y:80}});
      w.submit(6,{Move:{x:80,y:-80}});
      w.submit(6,{Learn:'W'});w.run(Math.ceil(19167/RiftContent.tick_ms));
      const before=paint(true);
      w.submit(6,{Cast:{slot:'W',point:before.me.pos,target:null}});
      w.run(1);paint();
      check(pose().getClip().name!=='spell2','W swung on activation');
      w.submit(6,{Attack:before.me.id});w.run(1);paint();
      check(pose().getClip().name==='spell2','W did not empower basic');
      casts.W=pose().getClip().name;
      w.start(42,null);
      w.submit(0,{Move:{x:-80,y:80}});
      w.submit(6,{Move:{x:80,y:-80}});
      w.run(Math.ceil(19167/RiftContent.tick_ms));
      const lane=paint(true);
      w.submit(6,{Attack:lane.me.id});
      w.run(1);
      const swing=paint().units.find(u=>u.seat===6);
      check(pose().getClip().name==='attack1','Darius basic attack did not start');
      while(w.tick<swing.windup){
        w.run(1);
        check(paint().me.hp===lane.me.hp,'basic hit during windup');
      }
      check(Math.abs(pose().time-.45)<.001,'Darius axe did not reach the contact frame');
      w.run(1);
      check(paint().me.hp<lane.me.hp,'basic hit missing');
      // Both stages of Vi Q emit Release. Do not punch while holding the key.
      w.start(42,null);
      w.submit(7,{Learn:'Q'});w.run(1);paint(true,7);
      const punch={Cast:{slot:'Q',point:{x:0,y:0},target:null}};
      w.submit(7,punch);w.run(3);
      const charging=paint(false,7);
      const vi=v.actors.get(7);
      check(charging.me.charge_start!=null&&vi.current.getClip()===vi.clips.charge,'Vi Q charge');
      w.run(ticks(583));paint(false,7);
      check(vi.current.getClip()===vi.clips.charge,'Vi Q did not hold');
      w.submit(7,punch);w.run(1);
      const dash=paint(false,7);
      check(dash.me.charge_start==null&&vi.current.getClip()===vi.clips.Q,'Vi Q release');
      // After one second several different champions have simultaneous non-instant casts.
      w.start(42,null,{map:'Teamfight'});
      w.run(ticks(1000));paint(true);w.run(1);
      const timed=paint().units.filter(u=>u.cast_pose);
      check(timed.length>=5,'expected multiple timed abilities');
      for(const u of timed){
        const a=v.actors.get(u.id.slot);
        check(a?.current?.getClip()===a?.clips?.[u.cast_pose.slot]&&a.current.time>0,
              u.champion+' did not animate during cast');
      }
      // A visible R holds only the feather joints, including through the
      // next attack. Changes in visual scale never resize the hitbox.
      w.start(42,null,{map:'Teamfight'});
      const cast=ticks(1000),release=cast+ticks(350),end=release+ticks(3000);
      w.run(cast-1);paint(true,9);
      const mage=v.actors.get(9),config=RiftContent.champion_display.morgana;
      const fold=()=>Math.abs(mage.root.getObjectByName('QuillR0').rotation.z);
      check(mage.root.scale.x===100*config.model_scale&&fold()>.8,'Morgana initial pose');
      for(let t=cast;t<=release+1;t++){
        w.run(1);const frame=paint(false,9);
        check(frame.units.find(u=>u.seat===9).radius===65,'gameplay radius changed');
        if(t===cast+ticks(166))check(fold()>.1&&fold()<.9,'R windup did not unfold gradually');
      }
      check(fold()<.01,'R release did not open wings');
      // Advance the mixer alongside simulation time, including cross-fades.
      for(let t=release+2;t<=end+2;t++){
        w.run(1);paint(false,9);
        if(t===release+ticks(417))check(mage.current.getClip()!==mage.clips.R&&fold()<.01,'R lost spread during follow-up');
        if(t===end-ticks(133))check(fold()>.15&&fold()<.8,'missing feather recovery');
      }
      check(fold()>.8,'wings did not fold after R');
      const canvas=document.createElement('canvas');
      canvas.width=v.w;canvas.height=v.h;
      const ctx=canvas.getContext('2d',{willReadFrequently:true});
      const old=v.ctx;v.ctx=ctx;v.cam(0,0);
      function footprint(kind,radius){
        ctx.clearRect(0,0,v.w,v.h);
        const shot={kind,radius,pos:{x:0,y:0},dir:{x:1,y:0},speed:1500,team:'Red'};
        v.missiles(0,{projectiles:[shot]},1);
        const data=ctx.getImageData(0,0,v.w,v.h).data;
        let left=v.w,right=0,top=v.h,bottom=0;
        for(let i=3;i<data.length;i+=4)if(data[i]>20){
          const x=(i>>2)%v.w,y=Math.floor((i>>2)/v.w);
          left=Math.min(x,left);right=Math.max(x,right);
          top=Math.min(y,top);bottom=Math.max(y,bottom);
        }
        return {width:right-left+1,height:bottom-top+1};
      }
      const basic=footprint('Attack',0),thin=footprint({Spell:['Ezreal','Q']},60);
      const wide=footprint({Spell:['Ahri','Q']},100),arrow=footprint('Crystal',130);
      v.ctx=old;
      check(basic.width<30&&basic.height<thin.height&&thin.height<wide.height&&wide.height<arrow.height,
            'projectile widths');
      return {casts,timed:timed.map(u=>u.champion),basic,thin,wide,arrow}
    }""")
    assert not errors, errors
    print(report)


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = launch(pw, default_compositor=True)
        try:
            verify(create_page(browser))
        finally:
            browser.close()
