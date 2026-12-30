// Loaded only by the browser test. Drive the real local clips and WASM ticks.
() => {
  const w=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm),c=>c.charCodeAt(0)));
  const v=RiftTest.view,ms=RiftContent.tick_ms;
  const logs=[],failures=[];
  const test=(name,run)=>{
    try{run();logs.push(name)}catch(e){failures.push(name+' / '+e.message)}
  };
  const check=(ok,msg)=>{if(!ok)throw Error(msg)};
  const clip=seat=>v.actors.get(seat)?.current?.getClip().name;
  const draw=(t,paused=false)=>v.render(t*ms,1/60,null,false,paused);
  const accept=(f,first=false)=>v.frameIn(f,f.tick*ms,first);
  function duel(seat,enemy,distance,learn,roster,daggers=0){
    v.sceneReset();v.motion.speed=1;v.motion.buffer=1.25;
    w.start(7001,null,{map:'Fixture',roster});
    for(let i=0;i<daggers;i++)w.submit(seat,{Buy:1042});
    const y=-440+(seat%5)*220;
    w.submit(seat,{Move:{x:-distance/2,y}});
    w.submit(enemy,{Move:{x:distance/2,y}});
    if(learn)w.submit(seat,{Learn:learn});
    w.run(228);
    const base=w.delta(seat);
    accept(base,true);draw(228);
    const victim=base.units.find(u=>u.seat===enemy);
    check(victim,'fixture target hidden');
    const paint=(ticks=1)=>{
      w.run(ticks);
      const f=w.delta(seat);
      accept(f);draw(w.tick);
      return f;
    };
    const cast=slot=>w.submit(seat,{Cast:{slot,point:base.me.pos,target:null}});
    const attack=()=>w.submit(seat,{Attack:victim.id});
    return {paint,cast,attack,base,victim};
  }

  test('spin while stationary and moving, cancel directly into a swing',()=>{
    const {paint,cast,attack}=duel(1,6,170,'E');
    cast('E');paint(4);paint(6);
    check(clip(1)==='spell3_0','stationary E uses '+clip(1));
    const action=v.actors.get(1).current;
    w.submit(1,{Move:{x:10,y:-220}});
    let moving=false;
    for(let i=0;i<40;i++){
      paint();
      const actor=v.actors.get(1);
      moving||=actor.root.position.x>-85;
      check(action===actor.current,'unexpected pose '+clip(1)+' at '+v.frame.tick);
      check(actor.current.time>0&&v.spins.has(1),'spin or body stopped');
      if(v.garenSpin)check(v.garenSpin.slots.get(1).active,'blade stopped');
    }
    check(moving,'E never moved');
    const frozen=action.time;
    draw(w.tick+6,true);draw(w.tick+8,true);
    check(action.time===frozen,'spin progressed while paused');
    draw(w.tick);
    cast('E');attack();const swing=paint(3);
    check(clip(1)==='attack1','a canceled spin masked the next attack');
    check(!v.spins.has(1),'spin did not stop');
    if(v.garenSpin)check(v.garenSpin.slots.get(1).stop!==Infinity,'emission did not stop');
    const releaseTick=swing.units.find(u=>u.seat===1).windup;
    check(releaseTick>w.tick,'fixture has no windup');
    w.run(releaseTick+1-w.tick);
    const hit=w.delta(1);
    check(hit.events.some(e=>e.kind==='BasicRelease'&&e.tick===releaseTick),'Garen release missing');
    accept(hit);draw(releaseTick+v.motion.buffer);
    check(Math.abs(v.actors.get(1).current.time-10/30)<.002,'Garen release frame');
  });

  test('windup at 4-tick cadence and skip straight to confirmation on a coalesced batch',()=>{
    for(const stride of [1,4,12]){
      const {paint,attack}=duel(0,5,450);
      attack();
      v.motion.buffer=stride===1?1.25:8;
      for(let t=0;t<12;t+=stride)paint(stride);
      // No new packets are required to advance to the release inside the current interval.
      draw(239+v.motion.buffer);
      const actor=v.actors.get(0);
      check(clip(0)==='attack1','no attack, stride '+stride);
      check(actor.trigger?.released,'unconfirmed release, stride '+stride);
      check(Math.abs(actor.current.time-9/30)<.002,'arrow contact time '+actor.current.time+' stride '+stride);
      const before=actor.current.time;
      draw(239+v.motion.buffer+.25);
      check(actor.current.time>before,'recovery stopped');
    }
  });

  test('movement before and after BasicRelease',()=>{
    for(const early of [true,false]){
      const {paint,attack}=duel(0,5,450);
      attack();paint(3);
      check(clip(0)==='attack1','windup not visible');
      paint(early?2:9);
      w.submit(0,{Move:{x:-1100,y:800}});
      paint(3);draw(w.tick+v.motion.buffer); // Wait for the first sample confirming the move.
      const a=v.actors.get(0);
      check(!v.triggers.has(0)&&!a.lock,'pose persisted after movement');
      check(v.frame.projectiles.some(p=>p.owner?.slot===0)===!early,'projectile after movement');
      check(clip(0)===a.clips.walk.name,'movement pose suppressed');
      paint(9);
      check(v.effects.some(e=>e.kind==='damage')===!early,'wrong outcome');
    }
  });

  test('reacquisition, generation isolation and pooled replay of the same E clip',()=>{
    const {paint,cast}=duel(1,6,170,'E');
    cast('E');const f=paint(12);
    const prev=v.actors.get(1);
    const red={...w.observe(6,Number.MAX_SAFE_INTEGER),events:[]};
    accept(red,true);draw(red.tick);
    check(clip(1)==='spell3_0','visible mid-spin did not join');
    const hide={...red,tick:f.tick+1,units:red.units.filter(u=>u.seat!==1)};
    accept(hide);draw(hide.tick);
    check(!v.actors.has(1)&&!v.spins.has(1)&&!v.garenSpin?.slots.get(1)?.active,'hidden spin remained');
    const back={...red,tick:f.tick+2};
    accept(back);draw(back.tick+2);
    check(clip(1)==='spell3_0','same pooled pose did not restart');
    check(v.actors.get(1)===prev,'pool did not reuse the test actor');
    check(v.actors.get(1).current.time<.1,'reused old time');
    v.sceneReset();
    check(!v.spins.has(1)&&!v.garenSpin?.slots.get(1)?.active&&!v.effects.length,'reset retained a cast');
  });

  test('sustained channel and charge use the display clock',()=>{
    const yi=duel(2,7,650,'W');
    yi.cast('W');
    for(let i=0;i<7;i++)yi.paint(5);
    check(clip(2)==='spell2_loop','early end to meditation '+clip(2));
    w.submit(2,{Move:{x:-1100,y:800}});
    yi.paint(4);draw(w.tick+v.motion.buffer);
    check(clip(2)!=='spell2_loop','continued to channel after moving');
    const vi=duel(7,2,650,'Q');
    const trigger=()=>w.submit(7,{Cast:{slot:'Q',point:{x:0,y:0},target:null}});
    trigger();vi.paint(4);vi.paint(8);
    check(clip(7)==='charge','missing charge');
    trigger();vi.paint(4);
    check(clip(7)!=='charge','charged through release');
  });

  test('all ten heroes have a valid basic clip and no shared animation state',()=>{
    const keys=RiftModels.keys().filter(k=>RiftContent.champion_display[k.replace(/-base$/,'')]);
    check(keys.length===10,'expected ten playable actors');
    for(const key of keys){
      const a=RiftModels.take(key,v.scene),b=RiftModels.take(key,v.scene);
      try{
        check(a.clips.attack&&a.clips.attack.duration>0,'no attack for '+key);
        check(a.mixer!==b.mixer&&a.root!==b.root&&a.clips.attack===b.clips.attack,'shared rig or copied clips');
      }finally{RiftModels.drop(a);RiftModels.drop(b)}
    }
  });
  test('only the struck actor flashes, zero damage and pooled reuse stay dark',()=>{
    const {attack,paint}=duel(0,5,450);
    const target=v.actors.get(5);
    const twin=RiftModels.take(target.key,new THREE.Scene());
    try{
      check(target.hitLight&&target.hitLight!==twin.hitLight,'no per-actor light');
      attack();paint(12);
      check(target.hitLight.value===0,'early flash on release');
      const f=paint(6),hit=f.events.find(e=>e.kind==='Hit'&&e.target?.slot===5);
      check(hit&&hit.value>0,'missing real hit');
      draw(hit.tick+1.25);
      check(target.hitLight.value>0&&twin.hitLight.value===0,'wrong actor lit');
      // Compare framebuffer pixels at the same pose and camera, with only
      // the actor-local uniform changed. Check both shader and actual output.
      const gl=v.renderer.getContext(), rec=v.records.find(r=>r.u.seat===5);
      function brightness(){
        const pixels=new Uint8Array(4*144*168);
        v.renderer.render(v.scene,v.camera);
        gl.readPixels(Math.round(rec.p.x*v.ratio)-72,gl.drawingBufferHeight-Math.round(rec.p.y*v.ratio)-22,
          144,168,gl.RGBA,gl.UNSIGNED_BYTE,pixels);
        return pixels.reduce((a,x)=>a+x,0)
      }
      const lit=brightness();
      target.hitLight.value=0;
      check(lit>brightness(),'shader did not change actual pixels');
      draw(hit.tick+1.25);
      const light=target.hitLight.value;
      draw(500,true);check(target.hitLight.value===light,'flash expired while paused');
      draw(w.tick+1.25);
      paint(4);draw(w.tick+1.25);
      check(target.hitLight.value===0,'flash did not expire');
      const base=w.observe(0,Number.MAX_SAFE_INTEGER);
      const block={...hit,tick:base.tick,id:base.next_event,value:0};
      accept({...base,tick:base.tick+1,events:[block],next_event:block.id+1});
      draw(base.tick+2.25);
      check(target.hitLight.value===0,'blocked hit flashed');
      target.hitLight.value=1;
      v.sceneReset();
      const reuse=RiftModels.take(target.key,new THREE.Scene());
      check(reuse===target&&reuse.hitLight.value===0,'flash survived pooling');
      RiftModels.drop(reuse);
    }finally{RiftModels.drop(twin)}
  });
  test('melee accent starts at confirmed release and is absent after cancellation',()=>{
    for(const early of [true,false]){
      const {attack,paint}=duel(1,6,170);
      attack();const swing=paint(3);
      const end=swing.units.find(u=>u.seat===1).windup;
      const actor=v.actors.get(1);
      check(end>w.tick&&!actor.strike,'early melee accent');
      if(early)w.submit(1,'Stop');
      paint(end+1-w.tick);
      draw(end+1.25);
      check(!!actor.strike===!early,'incorrect release accent');
      paint(5);
      check(!actor.strike,'stale melee accent');
    }
  });
  test('observed kills play once at Death, not at packet arrival',()=>{
    const {paint,attack}=duel(0,5,450);
    v.motion.buffer=8;
    attack();paint(576);paint(4);
    const finish=paint(4),death=finish.events.find(e=>e.kind==='Death'&&e.target?.slot===5);
    check(death?.tick===809,'missing death in real fixture');
    check(v.actors.has(5)&&!v.fallen.length,'actor hidden early');
    paint(4);draw(death.tick+8);
    check(!v.actors.has(5)&&v.fallen.length===1,'death clip missing or live actor duplicated');
    draw(death.tick+8.5);
    check(!v.actors.has(5)&&v.fallen.length===1,'stale sample resurrected dead actor');
  });
  test('increased attack speed moves the release pose and respects early/late movement',()=>{
    for(const [seat,other,distance,contact] of [[0,5,450,9/30],[1,6,170,10/30]]){
      for(const early of [false,true]){
        const {attack,paint,base}=duel(seat,other,distance,null,null,2);
        check(base.me.items.slice(0,2).every(x=>x===1042),'missing attack speed purchases');
        attack();const f=paint(3);
        const end=f.units.find(u=>u.seat===seat).windup;
        const a=v.actors.get(seat);
        check(end=== (seat?236:237)&&a.trigger?.finish===end,'wrong deadline '+end);
        if(early)w.submit(seat,{Move:{x:-1100,y:800}});
        const release=paint(end+1-w.tick);draw(end+1.25);
        check(release.events.some(e=>e.kind==='BasicRelease')===!early,'unexpected release');
        if(!early){
          check(Math.abs(a.current.time-contact)<.002,'missed contact pose');
          check(!!a.strike===(seat===1),'wrong melee effect');
          w.submit(seat,{Move:{x:-1100,y:800}});
        }
        paint(3);draw(w.tick+1.25);
        check(!a.strike&&a.current.getClip()===a.clips.walk,'walking blocked by attack');
        if(!seat)check(v.frame.projectiles.length===Number(!early),'wrong projectile after movement');
      }
    }
  });
  test('confirmed cast poses hold through release on all three timed slots',()=>{
    for(const slot of ['Q','E','R']){
      v.sceneReset();v.motion.buffer=1.25;
      w.start(42,null,{map:'Teamfight'});
      if(slot!=='Q')w.run(Math.ceil(750/ms)+1);
      const base=w.delta(0);
      accept(base,true);draw(w.tick);
      w.submit(6,{Flash:base.me.pos});
      if(slot!=='Q')w.submit(6,{Cast:{slot,point:base.me.pos,target:slot==='R'?base.me.id:null}});
      w.run(1);const first=w.delta(0);
      accept(first);draw(w.tick);
      if(slot!=='Q')check(v.frame.sampleTick===base.tick&&clip(6)!==v.actors.get(6).clips[slot].name,
        'used future clip before the first visible pose for '+slot);
      draw(w.tick+1.25);
      const cast=first.units.find(u=>u.seat===6).cast_pose;
      const a=v.actors.get(6),pose=v.triggers.get(6);
      // Darius Q has a separate windup and a forward-playing spin.
      // Its local clock restarts once, at the authored clip boundary.
      const windup=slot==='Q'?a.clips.qWindup:null;
      check(cast?.slot===slot&&a.current.getClip()===(windup??a.clips[slot]),slot+' cast mismatch');
      let transitions=0;
      while(w.tick<=cast.finish){
        const time=a.current.time,prior=a.current.getClip();
        w.run(1);accept(w.delta(0));draw(w.tick+1.25);
        check(v.triggers.get(6)===pose,'replaced pose at '+slot+' '+w.tick);
        const active=a.current.getClip();
        if(active===prior)check(a.current.time>=time,'restart at '+slot+' '+w.tick);
        else{
          const boundary=cast.finish-pose.contact*1000/ms;
          check(prior===windup&&active===a.clips.Q&&w.tick===Math.ceil(boundary),'unexpected clip switch '+slot);
          transitions++
        }
      }
      check(transitions===(windup?1:0)&&a.current.getClip()===a.clips[slot],'incomplete release '+slot);
    }
  });
  test('last hit reward and expiry follow displayed time, including a stalled feed',()=>{
    v.sceneReset();v.motion.buffer=1.25;
    w.start(42,null);
    w.submit(0,{Move:{x:-460,y:410}});
    w.run(Math.ceil(50000/ms));
    let lane,minion;
    while(w.tick*ms<65000){
      lane=w.delta(0);
      minion=lane.units.find(u=>u.team==='Red'&&u.kind==='Melee'&&u.in_range&&u.hp<=lane.me.ad);
      if(minion)break;
      w.run(1);
    }
    check(minion,'no last hit window');
    accept(lane,true);draw(w.tick);
    w.submit(0,{Attack:minion.id});
    let earned;
    for(let i=0;i<6&&!earned;i++){
      w.run(4);const f=w.delta(0);
      accept(f);draw(w.tick);
      earned=f.events.find(e=>e.kind==='LastHit');
    }
    check(earned&&earned.value>0,'no confirmed reward');
    draw(w.tick+1.25);
    const gold=()=>v.effects.filter(e=>e.kind==='gold');
    check(gold().length===1&&gold()[0].gold===earned.value,'wrong reward');
    draw(w.tick+6);
    check(gold().length===1,'wall-clock expiry');
    for(let i=0;i<9;i++){
      w.run(4);v.frameIn(w.delta(0),(w.tick+6)*ms);draw(w.tick+6)
    }
    check(!gold().length,'reward expired late');
  });
  test('a Release and the subsequent cast_pose are one uninterrupted action',()=>{
    v.sceneReset();v.motion.buffer=1.25;
    w.start(42,null,{map:'Teamfight'});
    const base=w.delta(0);
    accept(base,true);draw(w.tick);
    w.submit(6,{Flash:base.me.pos});
    w.run(1);
    const f=w.delta(0),cast=f.units.find(u=>u.seat===6).cast_pose;
    accept(f);draw(w.tick);
    const trigger=v.triggers.get(6);
    check(cast?.slot==='Q'&&trigger?.anim==='Q','missing initial release');
    while(w.tick<=cast.finish+1){
      w.run(1);accept(w.delta(0));draw(w.tick);
      check(trigger===v.triggers.get(6),'new trigger at display '+v.frame.tick);
    }
  });
  test('a move during windup cancels on the first confirming sample, never on receipt',()=>{
    const {paint,attack}=duel(0,5,450);
    attack();paint(4);
    w.submit(0,{Move:{x:-1100,y:1100}});
    const move=paint(1),a=v.actors.get(0);
    check(!move.units.find(u=>u.seat===0).windup,'fixture did not cancel');
    check(v.frame.sampleTick<move.tick&&a.trigger?.swing,'early cancellation');
    draw(move.tick+1.25);
    check(!v.triggers.has(0)&&!a.trigger&&!a.lock,'cancellation missing on first visible sample');
  });
  test('arming an empowered attack is distinct from the swing',()=>{
    const {paint,attack,cast}=duel(1,6,540,'Q');
    cast('Q');paint(3);draw(w.tick+1.25);
    const a=v.actors.get(1);
    check(!a.trigger&&!a.strike,'arming swung the weapon');
    attack();paint(3);draw(w.tick+1.25);
    check(a.current.getClip()===a.clips.qRun,'missing empowered approach');
    for(let i=0;i<40&&!a.trigger?.swing;i++)paint(1);
    check(a.trigger?.swing&&a.current.getClip()===a.clips.Q,'missing empowered strike');
    const finish=a.trigger.finish;
    w.submit(1,{Move:{x:-1000,y:300}});
    paint(finish+1-w.tick);draw(finish+1.25);
    check(a.strike&&a.trigger.released,'empowered attack lost confirmed release');
    paint(3);draw(w.tick+1.25);
    check(!a.strike&&a.current.getClip()===a.clips.walk,'movement after empowered attack blocked');
  });
  test('scene reset cannot select the previous world between packets',()=>{
    duel(0,5,450);
    check(v.records.length>0,'empty fixture');
    v.sceneReset();
    check(!v.records.length&&!v.hover&&!v.shown.size,'stale cursor candidates in new world');
  });
  v.sceneReset();
  if(failures.length)throw Error(failures.join(' | '));
  return logs;
}
