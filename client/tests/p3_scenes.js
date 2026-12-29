// Client-only scenes. All casts and attack outcomes come from the offline WASM.
// Fixture exposes level-one slots. Teamfight provides learned ultimates.
() => {
  const w=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm),c=>c.charCodeAt(0)));
  const v=RiftTest.view, ms=RiftContent.tick_ms, log=[], failed=[];
  const check=(ok,why)=>{if(!ok)throw Error(why)};
  const test=(label,run)=>{
    try{run();log.push(label)}catch(e){failed.push(label+' / '+e.message)}
  };
  const draw=(t,paused=false)=>v.render((t+v.motion.buffer)*ms,1/60,null,false,paused);
  function start(i,slot,distance=400,observer=i){
    v.sceneReset();v.motion.buffer=1.25;v.motion.speed=1;
    const foe=(i+5)%10,y=(i%5-2)*220;
    w.start(7001,null,{map:slot==='R'?'Teamfight':'Fixture'});
    if(slot==='R')w.run(10);
    else{
      if(slot)w.submit(i,{Learn:slot});
      w.submit(i,{Move:{x:-distance/2,y}});
      w.submit(foe,{Move:{x:distance/2,y}});
      w.run(228);
    }
    const feed=(n,first=false)=>{
      if(n)w.run(n);
      const f=w.delta(observer);
      v.frameIn(f,f.tick*ms,first);
      return f
    };
    const base=feed(0,true);
    draw(base.tick);
    const enemy=base.units.find(u=>u.seat===foe);
    check(enemy,'fixture target not present');
    const actor=()=>v.actors.get(i);
    const clip=()=>actor()?.current?.getClip()?.name;
    const state=()=>v.frame.units.find(u=>u.seat===i);
    const advance=n=>{const f=feed(n);draw(f.tick);return f};
    const did=(f,kind,key)=>f.events.some(e=>e.source?.slot===i&&
      (key?e.kind?.[kind]===key:e.kind===kind));
    const cast=(point=enemy.pos)=>w.submit(i,{Cast:{slot,point,target:i===2&&slot==='Q'?enemy.id:null}});
    const attack=()=>w.submit(i,{Attack:enemy.id});
    const move=()=>w.submit(i,{Move:{x:-1080,y:y+210}});
    return {base,enemy,actor,clip,state,advance,feed,did,cast,attack,move}
  }

  test('first casts use prepared clips and no new WebGL program in a team fight',()=>{
    const initial=new Set(v.renderer.info.programs);
    const gl=v.renderer.getContext(),readLog=gl.getProgramInfoLog;
    let logReads=0;
    // Three.js can defer the blocking first-use check past compileAsync.
    gl.getProgramInfoLog=function(...args){logReads++;return readLog.apply(this,args)};
    try{
      v.sceneReset();
      w.start(7001,null,{map:'Teamfight'});
      for(let t=0;t<=6;t++){
        if(t)w.run(1);
        const f=w.delta(0);
        v.frameIn(f,t*ms,t===0);draw(t);
      }
    }finally{gl.getProgramInfoLog=readLog}
    check(!logReads,'first-use GPU status check during gameplay: '+logReads);
    check(v.frame.units.some(u=>u.spin),'expected a real spin at the opener');
    const added=v.renderer.info.programs.filter(p=>!initial.has(p));
    check(!added.length,'compiled during combat: '+added.map(p=>p.name||p.id).join(','));
    for(const seat of [0,2,3,4,8]){
      const a=v.actors.get(seat);
      for(const key of ['attack','Q','W','E','R']){
        if(a.clips[key])check(a.actions.has(a.clips[key]),'cold clip '+a.key+' '+key);
      }
    }
  });
  // All eleven timed spells use a sampled cast, independent of render FPS.
  for(const [i,slots] of [[0,'WER'],[3,'QE'],[4,'ER'],[8,'QWER']]){
    for(const slot of slots)test(w.description.roster[i]+' '+slot+' windup and release',()=>{
      const x=start(i,slot);
      x.cast();x.advance(2);
      const pose=x.state().cast_pose, a=x.actor(), tr=a.trigger;
      const label=i===3&&slot==='E'?'spell3_north':'spell'+('QWER'.indexOf(slot)+1);
      check(pose?.slot===slot&&x.clip()===label,'wrong windup '+x.clip());
      const time=a.current.time;
      draw(w.tick,true);draw(w.tick+20,true);
      check(a.current.time===time,'pause changed pose');
      draw(w.tick);
      while(w.tick+6<pose.finish)x.advance(5);
      const end=x.feed(pose.finish+1-w.tick);
      check(x.did(end,'Release',slot),'missing WASM release');
      draw(pose.finish);
      check(x.clip()===label&&a.trigger===tr&&a.current.time>time,'windup reset at release');
      // A long idle tail must not get squeezed into the windup.
      const contact=i===0&&slot==='E'?11.31/30:i===8&&slot==='W'?10.845/30:i===8&&slot==='R'?1:.25;
      check(Math.abs(a.current.time-contact)<.002,'wrong contact '+a.current.time);
      check(a.current.time<=(pose.finish-pose.start)*ms/1000+.16,'late clip anchor');
      check(!a.strike,'cast mistaken for a melee swing');
      draw(pose.finish+1);
      check(a.trigger===tr||a.current.getClip()===a.clips.walk,'release replayed');
    })
  }
  for(const i of [0,2,3,4,8])test(w.description.roster[i]+' basic and move',()=>{
    const x=start(i,null,155);
    x.attack();x.advance(2);
    const end=x.state().windup, a=x.actor();
    check(end>w.tick&&a.current.getClip()===a.clips.attack&&!a.strike,'wrong windup');
    const release=x.feed(end+1-w.tick);draw(end);
    check(x.did(release,'BasicRelease')&&a.trigger.released,'no contact');
    check(!!a.strike===(i===2||i===4),'wrong strike type');
    x.move();x.advance(2);
    check(!a.strike&&a.current.getClip()===a.clips.walk,'attack blocked movement');
  });

  test('Ahri Q recovery chooses idle or movement and yields to the next attack',()=>{
    for(const walk of [true,false]){
      const x=start(3,'Q');
      x.cast();x.advance(4);x.advance(5);
      if(walk)x.move();
      x.advance(7);
      const expected=walk?'spell1_torun':'spell1_toidle';
      check(x.clip()===expected,'wanted '+expected+', got '+x.clip());
      const t=x.actor().current.time;
      x.advance(1);check(x.actor().current.time>t,'restarted transition');
      x.attack();x.advance(2);
      check(x.actor().trigger?.swing,'recovery delayed next attack');
    }
  });
  test('Ahri W exit tracks movement without a second release',()=>{
    for(const walk of [false,true]){
      const x=start(3,'W');
      x.cast();const f=x.advance(3);
      check(x.did(f,'Release','W')&&x.clip()==='spell2','no initial W');
      if(walk)x.move();
      x.advance(8);x.advance(8);x.advance(7);x.advance(10);x.advance(8);
      check(x.clip()===(walk?'spell2_torun':'spell2_toidle'),'W transition '+x.clip());
    }
  });
  test('Ahri E follows visible direction with one stable body clip',()=>{
    for(const [x,y] of [[1,0],[0,1],[-1,0],[0,-1],[1,-1]]){
      const a=start(3,'E'),p=a.state().pos;
      a.cast({x:p.x+400*x,y:p.y+400*y});a.advance(2);
      const tr=a.actor().trigger;
      a.advance(3);
      const heading=a.actor().lastHeading;
      check(Math.sin(heading)*x+Math.cos(heading)*y>.99*Math.hypot(x,y),'wrong direction');
      check(a.clip()==='spell3_north'&&a.actor().trigger===tr,'changed clip');
    }
  });
  test('Ahri R follows actual dash and restarts on confirmed recast',()=>{
    const x=start(3,'R');
    x.cast();const f=x.advance(3);
    check(x.did(f,'Release','R')&&x.state().dash&&x.clip()==='spell4','first dash');
    const initial=x.actor().trigger;
    x.advance(9);
    check(!x.state().dash&&x.clip()!=='spell4','stale dash');
    for(let j=0;j<18&&!v.frame.me.actions.cast[3];j++)x.advance(4);
    check(v.frame.me.actions.cast[3],'no available recast');
    const p=x.state().pos;
    x.cast({x:p.x-470,y:p.y});const second=x.advance(2);
    check(x.did(second,'Release','R')&&x.state().dash&&x.clip()==='spell4','no second dash');
    check(x.actor().trigger!==initial&&x.actor().current.time<.15,'old dash progress');
  });
  test('Ashe Q arms once then uses the attack variant only on a real swing',()=>{
    const x=start(0,'Q');
    x.attack();w.run(160);w.submit(0,'Stop');x.advance(4);
    check(v.frame.me.actions.cast[0],'not enough focus');
    x.cast();const arm=x.advance(2);
    check(x.did(arm,'Release','Q')&&x.clip()==='spell1_in','Q activation played a shot');
    check(!arm.events.some(e=>e.kind==='BasicRelease'),'shot on activation');
    x.advance(10);
    check(!x.actor().trigger,'activation stuck');
    x.attack();x.advance(2);
    check(x.actor().trigger?.swing&&x.clip()==='spell1','missing flurry attack');
    const rel=x.advance(x.state().windup+1-w.tick);
    check(x.did(rel,'BasicRelease')&&v.frame.projectiles.some(p=>p.kind==='Flurry'),'missing flurry');
  });

  test('Lux E recast removes the zone without a second throw',()=>{
    const x=start(8,'E');
    x.cast();x.advance(5);x.advance(5);
    check(v.frame.projectiles.some(p=>p.kind.Spell?.join('.')==='Lux.E'),'no flight');
    x.advance(8);
    check(v.frame.areas.some(z=>z.kind>=10),'no field');
    x.cast();x.advance(2);
    check(!v.frame.areas.some(z=>z.kind>=10)&&x.clip()!=='spell3','second throw');
  });
  test('Leona Q arms before the shield strike and remains distinct from W',()=>{
    const x=start(4,'Q',170);
    x.cast();x.advance(2);
    check(x.state().attack_buff==='Q'&&!x.actor().trigger&&!x.actor().strike,'early bash');
    x.attack();x.advance(2);
    check(x.clip()==='spell1','not an empowered attack');
    const end=x.state().windup;
    x.feed(end+1-w.tick);draw(end);
    check(x.actor().strike&&Math.abs(x.actor().current.time-.25)<.002,'bad Q contact');
  });
  test('Leona W uses confirmed local stance while running, idle and attacking',()=>{
    const x=start(4,'W',155);
    x.cast();x.advance(3);
    check(x.clip()==='spell2'&&v.frame.me.stance>w.tick,'no W raise');
    x.move();x.advance(3);
    check(x.clip()==='spell2_run','not running with guard '+x.clip());
    w.submit(4,'Stop');x.advance(12);x.advance(12);x.advance(4);
    check(x.clip()==='spell2_idle','no guarded idle');
    x.attack();x.advance(4);
    check(x.clip()==='spell2_attack'&&x.actor().trigger?.swing,'no W attack');
    w.submit(4,'Stop');
    while(w.tick<=v.frame.me.stance&&w.tick<x.base.tick+220)x.advance(10);
    check(!x.clip().startsWith('spell2'),'stale W');
  });
  test('spectator never borrows own stance for another visible champion',()=>{
    const x=start(4,'W',160,9);
    x.cast();x.advance(3);
    check(x.clip()==='spell2','no visible activation');
    x.move();x.advance(5);
    check(x.clip()==='run','inferred private W from another seat');
  });
  test('Leona E does not dash until the engine reports movement',()=>{
    const x=start(4,'E',570);
    x.cast();x.advance(4);x.advance(6);
    check(!x.state().dash&&x.state().pos.x===x.base.me.pos.x,'early dash');
    x.advance(8);x.advance(7);
    check(x.state().dash&&x.clip()==='spell3','no dash follow-through');
    x.advance(12);
    check(!x.state().dash&&x.clip()!=='spell3','stale dash pose');
  });
  test('Yi Q does not invent a basic attack or show a second unit on return',()=>{
    const x=start(2,'Q',340);
    x.cast();x.advance(3);
    check(!x.actor().root.visible&&!x.actor().strike,'still swinging during Q');
    x.advance(10);x.advance(10);x.advance(8);
    check(x.actor().root.visible&&x.actor().root.position.x===x.state().pos.x,'wrong return position');
    check(!x.actor().strike&&!x.actor().trigger?.swing,'invented swing');
    check(v.records.filter(r=>r.u.seat===2).length===1,'duplicate on return');
  });
  test('Yi W intro, loop, interrupt and complete',()=>{
    for(const interrupt of [true,false]){
      const x=start(2,'W');
      x.cast();x.advance(2);
      check(x.clip()==='spell2_in','missing intro');
      x.advance(10);
      check(x.clip()==='spell2_loop'&&x.actor().current.time<.12,'loop clock not relative to intro');
      if(interrupt)x.move();
      else for(let i=0;i<11;i++)x.advance(10);
      x.advance(3);check(!x.actor().trigger?.sustained&&x.clip()!=='spell2_loop','channel did not end');
    }
  });
  test('Yi E yields to movement and R never plays a critical attack',()=>{
    const x=start(2,'E');
    x.cast();x.advance(2);
    check(x.clip()==='spell3','missing E');
    x.move();x.advance(3);
    check(x.clip()==='run','E ignored move');
    const r=start(2,'R');
    r.cast();const f=r.advance(2);
    check(r.did(f,'Release','R'),'missing R event');
    check(!r.actor().clips.R&&!r.actor().strike,'R mapped to '+r.clip());
    check(r.actor().cue?.slot==='R','no non-attack R cue');
    r.advance(5);
    check(r.clip()==='run_haste'||r.clip()==='2013_run_haste','haste run missing');
    r.advance(8);
    check(!r.actor().cue,'R activation outlived cue');
  });
  test('timed pose skipped between packets never replays the windup',()=>{
    const x=start(8,'Q');
    v.motion.buffer=8;x.cast();
    const end=x.feed(12),release=end.events.find(e=>e.kind?.Release==='Q');
    check(release,'no release in coalesced observation');
    draw(release.tick-1);check(x.clip()!=='spell1','early Q');
    draw(release.tick);
    check(x.clip()==='spell1'&&x.actor().current.time>=.24,'no release-only pose');
    draw(release.tick+.5);
    check(x.actor().current.time>.25,'stuck on contact');
  });
  test('Ashe and Leona can arm and swing on the very same tick',()=>{
    for(const i of [0,4]){
      const x=start(i,'Q',150);
      if(i===0){x.attack();w.run(160);w.submit(i,'Stop');x.advance(4)}
      const t=w.tick;
      x.cast();x.attack();
      // At 2x this 14-tick batch arrives within the clock's gap limit.
      v.motion.setSpeed(2,(t+v.motion.buffer)*ms);
      w.run(14);const end=w.delta(i);
      v.frameIn(end,(t+7)*ms);
      const show=tick=>v.render((t+(tick-t+v.motion.buffer)/2)*ms,1/60,null,false,false);
      const basic=end.events.find(e=>e.kind==='Basic'&&e.source?.slot===i);
      const release=end.events.find(e=>e.kind==='BasicRelease'&&e.source?.slot===i);
      check(basic?.tick===t&&release,'missing coalesced events');
      show(t);
      check(v.frame.tick===t&&v.frame.events.includes(basic),'missed grouped attack');
      check(x.clip()==='spell1'&&!x.actor().strike,'wrong combined swing '+i+' '+x.clip());
      show(release.tick);
      check(x.clip()==='spell1'&&x.actor().trigger?.released,'release changed clip');
    }
  });
  test('Leona guarded auto uses the basic contact marker, not the Q marker',()=>{
    const x=start(4,'W',160);
    x.cast();x.advance(10);x.advance(10);x.advance(10);x.advance(5);
    x.attack();x.advance(3);
    const release=x.state().windup;
    x.feed(release+1-w.tick);draw(release);
    check(x.clip()==='spell2_attack','guarded attack missing');
    check(Math.abs(x.actor().current.time-11/30)<.002,'wrong W attack marker');
  });
  test('Yi reappears early if Alpha ends at the first victim death',()=>{
    const x=start(2,'Q',330);
    w.submit(0,{Move:{x:-135,y:-60}});
    // A second enemy stays in sight but out of bounce range. Only the test
    // reads its observations, to check when the engine makes Yi visible again.
    w.submit(6,{Move:{x:990,y:-140}});
    w.run(220);w.submit(0,{Attack:x.enemy.id});
    // Let an ally's attack coincide with Alpha. No edited world data.
    let ready=false;
    for(let n=0;n<1300;n++){
      w.run(1);
      const f=w.delta(2),u=f.units.find(u=>u.seat===7),ally=f.units.find(u=>u.seat===0);
      if(!u)break;
      if(u.hp<35&&ally.windup){ready=true;break}
    }
    check(ready,'no lethal allied attack');
    v.frameIn(w.delta(2),w.tick*ms,true);draw(w.tick);
    x.cast();x.advance(5);
    check(!x.actor().root.visible,'did not phase');
    x.advance(7);const finish=x.advance(6);
    check(finish.events.some(e=>e.kind==='Death'&&e.target?.slot===7),'missing death');
    const revealed=()=>w.delta(6).units.some(u=>u.seat===2);
    check(!revealed()&&!x.actor().root.visible,'revealed too early');
    x.advance(4);
    check(revealed()&&x.actor().root.visible,'stayed hidden after next bounce boundary');
  });
  test('activated stance clears on seat change and rebinds from a confirmed local sample',()=>{
    const x=start(4,'W',160);
    x.cast();x.advance(3);x.move();x.advance(5);
    check(x.clip()==='spell2_run','no local guard');
    const see=seat=>{
      const f=w.observe(seat,Number.MAX_SAFE_INTEGER);
      v.frameIn(f,f.tick*ms,true);
      draw(f.tick);
    };
    see(9);
    check(x.clip()==='run','guard leaked on seat change');
    see(4);
    check(x.clip()==='spell2_run','guard did not rejoin');
  });
  test('Yi R cue never starts a second strike',()=>{
    const x=start(2,'R');
    x.cast();x.advance(2);
    check(x.actor().cue?.slot==='R'&&!x.actor().clips.R,'wrong R binding');
    check(!x.actor().trigger?.swing&&!x.actor().strike,'R fired a basic');
    x.advance(12);
    check(!x.actor().cue,'cue did not expire');
  });
  test('Ahri E start cue is attached to the supplied rig and cleans up in fog',()=>{
    const x=start(3,'E',400,8);
    x.cast();x.advance(3);
    const a=x.actor();
    check(a.cue?.slot==='E'&&a.cueBone?.name==='C_Buffbone_Glb_Center_Loc','missing start cue');
    // Re-deliver a visible team frame without the caster to model loss of sight.
    const f=w.observe(8,Number.MAX_SAFE_INTEGER);
    v.frameIn({...f,tick:f.tick+1,units:f.units.filter(u=>u.seat!==3)},(f.tick+1)*ms);
    draw(f.tick+1);
    check(!v.actors.has(3)&&!a.cue&&!a.cueBone,'stale attached light');
  });
  test('switching views and pooling do not preserve a cue or a channel',()=>{
    const x=start(2,'R');
    x.cast();x.advance(2);const a=x.actor();
    v.sceneReset();
    const b=RiftModels.take(a.key,new THREE.Scene());
    try{check(b===a&&!b.trigger&&!b.cue&&b.current===null,'pool leaked cue')}finally{RiftModels.drop(b)}
  });
  v.sceneReset();
  if(failed.length)throw Error(failed.join(' | '));
  return log;
}
