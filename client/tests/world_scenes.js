// Deterministic public-API drills. No world state, damage or units are injected.
globalThis.WorldReview=(()=>{
  const v=RiftTest.view,ms=RiftContent.tick_ms,id=RiftView.entityKey;
  const verify=(value,msg)=>{if(!value)throw Error(msg)};
  const world=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm),x=>x.charCodeAt(0)));
  const tool=(seat,action)=>world.check({op:'practice',route:world.route,seat,action});
  const place=(seat,x,y)=>tool(seat,{Teleport:{x,y}});
  const order=(seat,action)=>{const e=world.submit(seat,action);if(e)throw Error(e)};
  function arm(i){
    for(let n=0;n<17;n++)tool(i,'LevelUp');
    for(let n=0;n<22;n++)tool(i,'Gold');
    for(const item of [3072,3031,6672,3046,6692,3142])order(i,{Buy:item})
  }
  async function warm(){
    await v.prepareBattle(RiftHUD.defaultLineup);
    verify(v.arenaFX?.brush,'no map effects');
    verify(RiftScene.pieces('blue').size===16&&RiftScene.pieces('red').size===17,'missing fragments')
  }
  function scenario(label,seed=7781,stride=1){
    const tower=label.endsWith('-tower'),alert=label.endsWith('-alert'),fort=tower||alert;
    const bottom=label.startsWith('blue'),site=fort?(bottom?13:18):({crab:12,dragon:14,elder:14,herald:15})[label];
    const player=bottom?5:0,center=fort?RiftContent.geometry.forts[site].pos:RiftContent.geometry.camps[site].members[0].pos;
    const sign=bottom?-1:1,focus={x:center.x-sign*(alert?363:fort?146:137),y:center.y+(alert?113*sign-86:fort?-101:-76)};
    const find=f=>f.units.find(u=>u.site===site&&u.kind===(fort?'Turret':'Monster'));
    const cues=[],events=[],clips=new Set(),fx=new Set(),levels=new Set(),log=[];
    world.start(seed,null,{practice:true,map:'Rift',roster:RiftHUD.defaultLineup.map(c=>world.description.champions[c.index])});
    if(tower){
      for(let i=player;i<player+5;i++)arm(i);
      world.run(5);
      for(let i=0;i<5;i++){
        const a=2.3+(i-2)*.55+(bottom?Math.PI:0);
        place(i+player,center.x+352*Math.cos(a),center.y+352*Math.sin(a))
      }
      world.run(2);
      const target=find(world.delta(player));verify(target?.attackable,label+' tower not visible');
      for(let i=player;i<player+5;i++)order(i,{Attack:target.id});
      // Advance using only the public simulation until a single volley is left.
      for(let i=0;i<170;i++){
        world.run(6);const fort=find(world.delta(player));
        verify(fort?.hp,label+' passed the end of the tower');
        if(fort.hp<290)break
      }
    }else if(alert){
      for(let i=0;i<17;i++)tool(player,'LevelUp');
      place(player,center.x-862*sign,center.y+483*sign);
      world.run(2)
    }else if(label==='elder'){
      // Earn the spawn normally. No contract data, timer or actor is edited.
      arm(player);
      let spawn=Math.ceil(300000/ms)+1;
      for(let n=0;n<4;n++){
        world.run(spawn-5-world.tick);place(player,center.x-362,center.y+72);world.run(6);
        const target=find(world.delta(player));
        verify(target&&target.monster!=='Elder','prerequisite dragon '+n);
        order(player,{Attack:target.id});
        let death;
        for(let j=0;j<900&&!death&&!world.terminal;j+=6){
          world.run(6);death=world.delta(player).events.find(e=>e.kind==='Objective')
        }
        verify(death&&death.value<100,'missing objective '+n);
        spawn=death.tick+Math.ceil((n===3?360000:300000)/ms)+1
      }
      world.run(spawn-8-world.tick);
      for(const ally of [1,3])arm(ally);
      world.run(2);
      place(player,center.x-365,center.y+99);
      place(1,center.x-243,center.y-205);
      place(3,center.x-257,center.y+268)
    }else{
      arm(player);
      const spawn=({crab:175,dragon:300,herald:900})[label];
      world.run(Math.floor(spawn*1000/ms)-6);
      place(player,center.x-365,center.y+99)
    }
    const start=world.tick,initial=world.delta(player);
    const result={label,site,origin:start,cues,events,death:null,first:null,maxPieces:0,maxTier:0,maxVerts:0,frames:0};
    if(tower)result.unit=id(find(initial).id);
    v.sceneReset();v.motion.speed=1;v.motion.buffer=stride===1?1.25:8;
    const draw=(t,paused=false)=>v.render((start+t+v.motion.buffer)*ms,paused?0:1/60,null,false,paused);
    v.frameIn(initial,start*ms,true);draw(0);v.locked=false;v.focus={...focus};
    let prev=initial,n=0;
    const issued=t=>{
      if(alert&&(t===1||t===134))order(player,{Move:{x:center.x-421*sign,y:center.y+258*sign}});
      if(alert&&t===77)order(player,{Move:{x:center.x-890*sign,y:center.y+480*sign}});
      if(!fort&&t===56){
        const target=find(prev);
        verify(target,label+' spawn not visible');order(player,{Attack:target.id});
        if(label==='elder')for(const ally of [1,3])order(ally,{Attack:target.id})
      }
    };
    function feed(t){
      while(n<Math.ceil(t/stride)*stride){
        for(let i=0;i<stride;i++){n++;issued(n);world.run(1)}
        const f=world.delta(player),u=find(f);prev=f;
        if(u&&result.first==null){result.first=n;result.unit=id(u.id);result.monster=u.monster}
        for(const e of f.events){
          if(id(e.target)===result.unit&&e.kind==='Death')result.death=e.tick-start;
          if(id(e.source)===result.unit||id(e.target)===result.unit)events.push([e.kind,e.tick-start,id(e.source),id(e.target)])
        }
        v.frameIn(f,(n+start)*ms)
      }
      const s=draw(t),f=s.frame,track=v.arenaFX;
      for(const cue of track.cues)cues.push({name:cue.name,t:cue.tick-start,level:cue.level,at:f.tick-start});
      const actor=v.actors.get(result.unit),clip=actor?.current?.getClip().name;
      if(actor)result.rig=actor.key;
      for(const body of v.fallen)if(body.river){
        result.fallen=body.actor.current.getClip().name;
        result.deathSeconds=Math.max(result.deathSeconds??0,body.actor.current.time)
      }
      if(clip)clips.add(clip);
      const a=track.aims.get(result.unit);
      if(a){result.maxTier=Math.max(result.maxTier,a.tier);levels.add(a.tier)}
      const pieces=track.pieces.get(site);
      result.maxPieces=Math.max(result.maxPieces,pieces?.children.length??0);
      for(const system of track.brush.used)fx.add(system);
      const batch=track.brush.b;
      result.maxVerts=Math.max(result.maxVerts,batch.n);result.frames++;
      verify(!batch.dropped,'world particle overflow '+label);
      if(Number.isInteger(t)){
        verify(batch.buf.array.subarray(0,batch.n*batch.buf.stride).every(Number.isFinite),label+' invalid geometry');
        if(!log.length||clip!==log.at(-1)[1])log.push([t,clip])
      }
      return f
    }
    function report(){
      return {...result,clips:[...clips],log,levels:[...levels],used:[...fx]}
    }
    return {feed,report,result,draw,focus}
  }
  // Two lane last hits from ordinary orders. Use the actual audio calls to
  // capture both the release and payout, including their relative gains.
  function lastHits(stride=1,hero='Garen',maxPayouts=2){
    const seat=1,focus={x:-24,y:-106},cues=[],events=[],rewards=[];
    const result={label:'last-hit',hero,cues,events,rewards,frames:0};
    const roster=world.description.roster.slice(),i=roster.indexOf(hero);
    if(i>=0)roster[i]=roster[seat];
    roster[seat]=hero;
    world.start(42,null,{roster});
    order(seat,{Move:{x:-156,y:95}});world.run(1710);
    const start=world.tick;
    result.origin=start;
    v.sceneReset();v.motion.buffer=stride===1?1.25:8;v.motion.speed=1;
    let prev=world.delta(seat),target=null,n=0,shown=0;
    const draw=t=>v.render((start+t+v.motion.buffer)*ms,1/60,null,false,false);
    v.frameIn(prev,start*ms,true);draw(0);v.locked=false;v.focus={...focus};
    const audio=HTMLMediaElement.prototype.play,voices=[];
    LocalSound.reset();
    LocalSound.enter(document.querySelector('#audio'));
    function log(){
      const asset=this.src.split('/assets/audio/')[1];
      if(asset){
        const cue={asset,at:shown,level:this.volume};
        cues.push(cue);voices.push({voice:this,cue})
      }
      return audio.call(this)
    }
    function feed(t){
      while(n<Math.ceil(t/stride)*stride){
        for(let j=0;j<stride;j++){
          const next=prev.units.find(u=>u.team==='Red'&&['Melee','Caster','Siege'].includes(u.kind)&&
            u.in_range&&u.hp>0&&u.hp<=prev.me.ad);
          if(rewards.length<maxPayouts&&next&&target!==id(next.id)){order(seat,{Attack:next.id});target=id(next.id)}
          n++;world.run(1);
          if(j+1<stride)prev=world.observe(seat)
        }
        prev=world.delta(seat);v.frameIn(prev,(n+start)*ms)
      }
      const f=draw(t).frame;
      shown=f.tick-start;
      for(const e of f.events)if(id(e.source)===seat){
        if(e.kind==='LastHit')rewards.push({tick:e.tick-start,shown,gold:e.value});
        if(['BasicRelease','Hit','LastHit'].includes(e.kind))events.push([e.kind,e.tick-start,e.value])
      }
      HTMLMediaElement.prototype.play=log;
      try{LocalSound.frame(f,focus)}finally{HTMLMediaElement.prototype.play=audio}
      result.frames++;
      return f
    }
    function report(){
      for(const {voice,cue}of voices){
        const stop=voice.flightStop;
        if(stop)cue.fade={after:Math.max(0,(stop.tick-start-cue.at)*ms),ms:stop.ms}
      }
      return result
    }
    return {feed,report}
  }
  // From the ordinary 8-minute spawn to the Voidmite summoned by the
  // next structure attack. Use actual kills, not a preloaded buff.
  function grubs(seed=7781,stride=1,durations=null){
    const seat=0,center=RiftContent.geometry.camps[15].members[0].pos;
    const turret=RiftContent.geometry.forts[18].pos;
    world.start(seed,null,{practice:true,map:'Rift',roster:RiftHUD.defaultLineup.map(c=>world.description.champions[c.index])});
    arm(seat);
    const start=Math.floor(480000/ms)-7;
    world.run(start);
    place(seat,center.x+366,center.y+177);
    v.sceneReset();v.motion.speed=1;v.motion.buffer=stride===1?1.25:8;
    const draw=t=>v.render((start+t+v.motion.buffer)*ms,1/60,null,false,false);
    let prev=world.delta(seat),n=0,tracked=null;
    v.frameIn(prev,start*ms,true);draw(0);v.locked=false;
    const cues=[],events=[],deaths=[],seen=new Set(),clips=new Set(),small=new Set();
    const result={label:'grub',origin:start,cues,events,deaths,frames:0,count:0,stacks:0,mite:null,shots:0};
    const audio=HTMLMediaElement.prototype.play,voices=new Map();
    LocalSound.reset();LocalSound.enter(document.querySelector('#audio'));
    function log(){
      const asset=this.src.split('/assets/audio/')[1];
      if(!asset)return audio.call(this);
      cues.push({asset,at:v.frame.tick-start,level:this.volume});
      if(!durations)return audio.call(this);
      // Encode the actual WAVs in the final mix. Playing them in real time
      // here would use up the eight voices while advancing hundreds of ticks.
      verify(durations[asset]>0,'unknown capture duration for '+asset);
      voices.set(this,v.frame.tick+durations[asset]*1000/ms);
      return Promise.resolve()
    }
    function feed(t){
      while(n<Math.ceil(t/stride)*stride){
        for(let j=0;j<stride;j++){
          n++;
          const live=prev.units.filter(u=>u.monster==='Grub'&&u.hp>0);
          if(n>61&&n<380&&live.length&&!live.some(u=>id(u.id)===tracked)){
            tracked=id(live[0].id);order(seat,{Attack:live[0].id})
          }
          if(n===380){
            verify(prev.grubs[0]===3,'did not secure all three grubs');
            place(seat,turret.x-405,turret.y+217)
          }
          if(n===386){
            const target=prev.units.find(u=>u.kind==='Turret'&&u.site===18);
            verify(target?.attackable,'target turret unavailable');
            order(seat,{Attack:target.id})
          }
          world.run(1)
        }
        prev=world.delta(seat);v.frameIn(prev,(start+n)*ms)
      }
      v.focus=t<380?{x:center.x+80,y:center.y-75}:{x:turret.x-218,y:turret.y-76};
      const frame=draw(t).frame;
      for(const u of frame.units){
        if(u.monster!=='Grub'&&u.pet!=='Voidmite')continue;
        const mite=u.pet==='Voidmite',k=id(u.id),actor=v.actors.get(k);
        if(!u.hp||!actor?.root.visible)continue;
        const expected=mite?'sru-voidmite-base':'sru-voidgrub-base';
        verify(actor.key===expected&&actor.clips.attack&&actor.clips.death,'wrong rig '+k);
        result[mite?'smallRig':'rig']=actor.key;
        if(mite){result.mite??=frame.tick-start;small.add(actor.current.getClip().name)}
        else{seen.add(k);clips.add(actor.current.getClip().name)}
      }
      for(const e of frame.events){
        if(id(e.source)===seat&&e.kind==='BasicRelease')result.shots++;
        if(seen.has(id(e.target))&&e.kind==='Death')deaths.push(e.tick-start);
        if(seen.has(id(e.source)))events.push([e.tick-start,e.kind,id(e.source)])
      }
      for(const body of v.fallen)if(body.actor.key==='sru-voidgrub-base')clips.add(body.actor.current.getClip().name);
      result.count=seen.size;result.frames++;result.stacks=Math.max(result.stacks,frame.grubs[0]);
      for(const [voice,until] of voices)if(frame.tick>=until){
        voice.onended();voices.delete(voice)
      }
      HTMLMediaElement.prototype.play=log;
      try{LocalSound.frame(frame,v.focus,false,1,v.arenaFX.cues)}finally{HTMLMediaElement.prototype.play=audio}
      return frame
    }
    return {feed,report:()=>({...result,clips:[...clips],small:[...small]})}
  }
  function picture(width=780,height=464,span=1470,format='image/jpeg'){
    const c=document.createElement('canvas'),ctx=c.getContext('2d');
    c.width=width;c.height=height;
    const sw=span*v.world.width/1920,sh=sw*height/width;
    for(const layer of [v.world,v.glass]){
      ctx.drawImage(layer,(layer.width-sw)*.5,(layer.height-sh)*.5,sw,sh,0,0,width,height)
    }
    return c.toDataURL(format,.94)
  }
  return {warm,scenario,lastHits,grubs,picture}
})();
