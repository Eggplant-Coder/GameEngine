// Real WASM outcomes, projected at fixed DisplayTicks for deterministic comparison.
async () => {
  const view=RiftTest.view,ms=RiftContent.tick_ms;
  await view.prepareBattle(RiftTest.ui.lineup);
  const fx=view.fx;
  const check=(ok,msg)=>{if(!ok)throw Error(msg)};
  check(fx?.ready,'no shared effect player');
  check(fx.sprites?.isMesh&&fx.sprites.geometry.isInstancedBufferGeometry,'sprites not batched');
  check(fx.arrows?.isInstancedMesh,'ice mesh unavailable');
  const packs=['Ahri','Lux'].map(name=>fx.native?.get(name)?.batch);
  check(packs.every(b=>b?.sheet?.isDataTexture),'base skin packs missing');
  const rosterPacks=Array.from(fx.roster.packs.values(),g=>g.b);
  check(rosterPacks.length===10,'missing roster sheets');
  const allPacks=packs.concat(rosterPacks);
  const packed=()=>allPacks.flatMap(b=>Array.from(b.buf.array.subarray(0,b.n*b.buf.stride)));
  const w=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm),c=>c.charCodeAt(0)));
  const labels=[];
  const paint=(tick,paused=false)=>view.render((tick+view.motion.buffer)*ms,1/60,null,false,paused);
  function scene(i,slot){
    const other=(i+5)%10,y=(i%5-2)*220;
    view.sceneReset();view.motion.buffer=1.25;
    check(!fx.drawn.size&&fx.arrows.count===0&&fx.sprites.geometry.instanceCount===0&&
      allPacks.every(b=>!b.count&&!b.mesh.geometry.drawRange.count),'reset left visible effects');
    w.start(7001,null,{map:'Fixture'});w.submit(i,{Learn:slot});
    w.submit(i,{Move:{x:-310,y}});w.submit(other,{Move:{x:310,y}});w.run(228);
    const b=w.delta(i),foe=b.units.find(u=>u.seat===other);
    view.frameIn(b,w.tick*ms,true);paint(w.tick);
    const cast=()=>w.submit(i,{Cast:{slot,point:foe.pos,target:null}});
    const advance=(n,display=true)=>{
      w.run(n);const f=w.delta(i);view.frameIn(f,w.tick*ms);
      if(display)paint(w.tick);
      return f
    };
    cast();
    return {advance,cast,foe}
  }
  const sprites=()=>fx.sprites.geometry.instanceCount;
  const buffers=()=>Object.values(fx.sprites.geometry.attributes).filter(x=>x.isInstancedBufferAttribute).map(x=>x.array);
  const signature=()=>buffers().map(a=>Array.from(a.slice(0,sprites()*4))).flat();
  const initial=buffers();
  const programs=new Set(view.renderer.info.programs);
  for(const [i,slot,label] of [[3,'Q','Ahri.Q'],[3,'W','Ahri.W'],[3,'E','Ahri.E'],[8,'Q','Lux.Q'],[8,'W','Lux.W'],[8,'E','Lux.E'],[4,'E','Leona.E'],[0,'W','Volley'],[0,'E','Hawk'],[9,'Q','Morgana.Q'],[5,'Q','Ezreal.Q'],[5,'W','Ezreal.W'],[5,'E','Ezreal.E']]){
    const x=scene(i,slot);
    x.advance(10,false);
    paint(w.tick-3);
    check(!fx.drawn.size,'early '+label);
    paint(w.tick);
    const shots=view.frame.projectiles;
    check(shots.length&&shots.every(p=>fx.drawn.has(p)&&RiftEffects.shotProfile(p)===label),label+' not drawn');
    const base=['Ahri.Q','Ahri.E','Lux.Q','Lux.W','Lux.E'].includes(label);
    if(base){
      const pack=fx.native.get(label.split('.')[0]).batch;
      check(!sprites()&&pack.count&&pack.mesh.geometry.drawRange.count===pack.count,'wrong renderer '+label);
      check(!pack.dropped&&packed().every(Number.isFinite),'invalid skin particles '+label)
    }else{
      const g=fx.roster.packs.get(RiftRosterShots.kinds[label][0]);
      check(g.b.count&&g.used.has(RiftRosterShots.kinds[label][1])&&!g.b.dropped&&
        packed().every(Number.isFinite)&&signature().every(Number.isFinite),'invalid roster particles '+label)
    }
    if(i===0&&slot==='W')check(fx.arrows.count===7,'wrong volley mesh count');
    const sig=signature(),nativeSig=packed();
    paint(w.tick+30,true);
    check(JSON.stringify(signature())===JSON.stringify(sig),'pause drift '+label);
    check(JSON.stringify(packed())===JSON.stringify(nativeSig),'native pause drift '+label);
    paint(w.tick);
    if(label==='Ahri.Q'){
      x.advance(9);x.advance(9);x.advance(6);
      check(fx.history.returning(view.frame.projectiles[0]),'no visible return');
    }
    if(label==='Lux.E'){
      x.advance(8);
      check(!fx.drawn.size&&fx.fields===1&&packs[1].count>0,'missing Lux field');
      x.cast();x.advance(2);
      check(!fx.fields&&!fx.drawn.size,'lingering field after recast');
      check(fx.bursts.length===1,'missing allied field ending');
      paint(w.tick);
      check(fx.bursts.length===1,'repeated field ending');
      x.advance(10);check(!fx.bursts.length,'field ending did not expire');
    }
    labels.push(label)
  }
  // An opponent's area can vanish in fog. Removal does not prove a recast.
  const fog=scene(8,'E');fog.advance(12);fog.advance(6);
  const other=w.observe(3,Number.MAX_SAFE_INTEGER);
  view.frameIn(other,other.tick*ms,true);paint(other.tick);
  check(fx.fields===1,'opponent did not see the fixture field');
  view.frameIn({...other,tick:other.tick+1,areas:[]},(other.tick+1)*ms);paint(other.tick+1);
  check(!fx.bursts.length&&!fx.fields,'invented unseen detonation');
  // Control, protection and flight have independent lifetimes. Read genuine
  // Fixture results at 1-tick and coarser spectator-like cadences.
  const charm=scene(3,'E');charm.advance(8);charm.advance(4);
  const ahri=view.actors.get(3);
  check(ahri.tailLight.value.w>0,'missing cast-only tail material');
  charm.advance(5);charm.advance(2);
  check(!fx.drawn.size&&fx.native.controls.get(8)?.kind==='Ahri.E','missing charm impact');
  for(let i=0;i<10;i++)charm.advance(4);
  check(!fx.native.controls.size&&!fx.native.hits.length&&!ahri.tailLight.value.w,'charm state persisted');
  for(const [seat,slot,impact] of [[3,'E',19],[8,'Q',17]]){
    const midway=scene(seat,slot);
    midway.advance(9);midway.advance(impact-10);midway.advance(1,false);
    paint(w.tick-.5);
    check(fx.native.pendingHits.length===1&&!fx.native.controls.size,'control shown on pre-hit interpolation');
    paint(w.tick);
    check(!fx.native.pendingHits.length&&fx.native.controls.has((seat+5)%10),'fractional display lost impact');
    paint(w.tick,true);
    check(fx.native.controls.size===1,'impact duplicated on pause')
  }
  const root=scene(8,'Q');
  for(let i=0;i<6;i++)root.advance(3);
  check(fx.native.controls.get(3)?.kind==='Lux.Q'&&fx.drawn.size===1,'root swallowed the missile');
  for(let i=0;i<8;i++)root.advance(4);
  check(fx.native.controls.has(3)&&!fx.drawn.size&&packs[1].count,'root ended with flight');
  for(let i=0;i<8;i++)root.advance(4);
  check(!fx.native.controls.size&&!packs[1].count,'stale root');
  const wand=scene(8,'W');
  for(let i=0;i<6;i++)wand.advance(2);
  check(fx.native.shields.has(8)&&fx.drawn.size===1,'missing shield or wand');
  for(let i=0;i<4;i++)wand.advance(4);
  check(fx.history.returning(view.frame.projectiles[0]),'wand never turned');
  for(let i=0;i<4;i++)wand.advance(4);
  check(fx.native.shields.get(8)?.stacked&&!fx.drawn.size,'return did not refresh self shield');
  for(let i=0;i<10;i++)wand.advance(8);
  check(!fx.native.shields.size&&!packs[1].count,'shield persisted after expiry');
  check(!packs.some(p=>p.dropped),'skin particle pool exhausted');
  const pool=scene(9,'W');pool.advance(10);
  check(fx.fields===1&&fx.roster.packs.get('Morgana').used.has('w_tar_update'),'missing pool');
  const ch=scene(2,'W');ch.advance(9);
  check(fx.roster.packs.get('MasterYi').used.has('w_buf'),'meditation has no follow effect');
  w.submit(2,{Move:{x:-1000,y:300}});ch.advance(4);
  check(!fx.roster.packs.get('MasterYi').used.has('w_buf'),'channel after interrupt');
  // Teamfight uses the real ability pipeline with all ultimates learned.
  view.sceneReset();w.start(7001,null,{map:'Teamfight'});
  const observed=new Set();let beam=false,solar=false;
  for(let i=0;i<=100;i++){
    if(i)w.run(1);
    const f=w.delta(0);view.frameIn(f,f.tick*ms,i===0);paint(w.tick);
    for(const p of fx.drawn)observed.add(RiftEffects.shotProfile(p));
    if(fx.beams.get(8)?.beam)beam=true;
    if(fx.bursts.some(e=>e.kind==='Leona.R'))solar=true;
  }
  check(beam&&solar,'missing Lux beam or Leona field ending');
  check(observed.has('Crystal')&&observed.has('Ezreal.R'),'ultimate flight not shown');
  view.sceneReset();w.start(7001,null,{map:'Teamfight'});w.run(10);
  const rush=w.delta(3);
  view.frameIn(rush,w.tick*ms,true);paint(w.tick);
  w.submit(3,{Cast:{slot:'R',point:rush.units.find(u=>u.seat===8).pos,target:null}});
  for(let i=0;i<12;i++){
    w.run(1);const f=w.delta(3);view.frameIn(f,w.tick*ms);paint(w.tick);
    for(const p of fx.drawn)observed.add(RiftEffects.shotProfile(p,view.shown.get(p.owner?.slot)))
  }
  check(observed.has('Ahri.R'),'spirit rush bolts missing');
  const ice=scene(0,'Q');w.submit(0,{Attack:ice.foe.id});
  for(let i=0;i<41;i++){
    ice.advance(4);
    if(fx.arrows.count)observed.add('Ashe.Attack')
  }
  check(observed.has('Ashe.Attack')&&view.frame.me.actions.cast[0],'basic arrows or focus missing');
  ice.cast();w.submit(0,{Attack:ice.foe.id});
  for(let i=0;i<25;i++){
    ice.advance(1);
    if(fx.arrows.count&&[...fx.drawn].some(p=>p.kind==='Flurry'))observed.add('Flurry')
  }
  check(observed.has('Flurry'),'flurry never used the mesh');
  const volley=scene(0,'W');volley.advance(10);
  view.locked=false;view.focus={x:6700,y:6700};paint(w.tick);
  check(!sprites()&&!fx.arrows.count&&!allPacks.some(b=>b.count),'offscreen emitters');
  view.sceneReset();
  check(initial.every((a,i)=>a===buffers()[i]),'particle buffers were reallocated');
  check(!view.renderer.info.programs.some(p=>!programs.has(p)),'new shaders in combat');
  return {profiles:labels,extra:[...observed].filter(x=>!labels.includes(x)),capacity:fx.capacity,atlas:fx.tiles,
    status:['Ahri tails','Charm impact','Q root','W return','W shield expiry']}
}
