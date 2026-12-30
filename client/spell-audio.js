// Load offline WEMs just like the existing model packs. Only the shared
// Vorbis framing is rebuilt in a worker. Web Audio owns the PCM decoder.
globalThis.RiftSpellAudio=(()=>{
  const base=new URL('.',document.currentScript.src);
  const root='assets/audio/skills/',rate=44100;
  const banks=new Map(),media=new Map(),pending=new Map(),cache=new Map();
  const limit=32*1024*1024,polyphony=64;
  const report={loaded:0,decoded:0,hits:0,bytes:0,peakBytes:0,started:0,dropped:0,errors:0,latency:[],
    maxVoices:0,late:0,merged:0,preempted:0,tailCuts:0,packedBytes:0};
  let loader,decoder,worker,ctx,master,tracker,warm;
  const waits=new Map();
  let serial=0,active=0,epoch=0,paused=false,speed=1,clock=0;
  const script=file=>new Promise((ok,fail)=>{
    const tag=document.createElement('script');
    tag.src=new URL(file,base);
    tag.onload=()=>{tag.remove();ok()};
    tag.onerror=()=>{tag.remove();fail(Error('Cannot load '+file))};
    document.head.append(tag)
  });
  // A Blob worker keeps file:// usable without CORS, a localhost service,
  // or an install of the authoring tools. Only this function and the codec
  // run there. Script text never comes from the sound bank.
  function dispatch(codec){
    self.onmessage=({data:{id,ids,bytes}})=>{
      try{
        const value=codec.add(ids,bytes);
        for(const row of value)row.packet=codec.remux(row.id);
        codec.remove(ids);
        self.postMessage({id,value},value.map(row=>row.packet))
      }catch(e){self.postMessage({id,error:String(e)})}
    }
  }
  function startWorker(){
    const source='('+dispatch+')(('+RiftWemCodec+')('+JSON.stringify(RiftWemSetups)+'));';
    const url=URL.createObjectURL(new Blob([source],{type:'text/javascript'}));
    try{worker=new Worker(url,{name:'Rift WEM'})}finally{URL.revokeObjectURL(url)}
    worker.onmessage=({data:{id,value,error}})=>{
      const waiter=waits.get(id);
      if(!waiter)return;
      waits.delete(id);
      if(error)waiter.fail(Error(error));else waiter.ok(value)
    };
    worker.onerror=e=>{
      for(const waiter of waits.values())waiter.fail(Error(e.message));
      waits.clear();worker.terminate();worker=null;report.errors++
    }
  }
  function prepareBank(ids,bytes){
    return new Promise((ok,fail)=>{
      if(!worker)return fail(Error('Decoder worker unavailable'));
      const id=++serial;
      waits.set(id,{ok,fail});
      worker.postMessage({id,ids,bytes})
    })
  }
  function receive(meta,bytes){
    const ready=prepareBank(meta.ids,bytes).then(rows=>{
      for(const row of rows){
        media.set(row.id,row);
        report.packedBytes+=row.packet.byteLength
      }
      report.loaded+=rows.length
    });
    // A failed bank is reported by prepare() once all script tags have loaded.
    ready.catch(()=>{});
    banks.set(meta.hero,{events:meta.events,ready})
  }
  function prepare(lineup,replayOnly=false){
    if(loader)return loader;
    loader=(async()=>{
      const begin=performance.now();
      const files=['ashe','garen','masteryi','ahri','leona','ezreal','darius','vi','lux','morgana',
        'nasus','amumu','kassadin','blitzcrank','veigar'];
      await Promise.all([script('wem.js'),replayOnly||script('spell-cues.js'),script(root+'setups.js')]);
      if(!globalThis.AudioContext)throw Error('Web Audio unavailable');
      decoder=new OfflineAudioContext(2,1,rate);
      startWorker();
      const required=files.filter(key=>!lineup||lineup.some(u=>u.key===key));
      try{
        await Promise.all(required.map(key=>script(root+key+'.js')));
        await Promise.all([...banks.values()].map(b=>b.ready))
      }finally{
        worker?.terminate();worker=null;
        for(const waiter of waits.values())waiter.fail(Error('Bank loading cancelled'));
        waits.clear()
      }
      if(banks.size!==required.length)throw Error('Incomplete WEM roster');
      // Verify the actual browser codec before replacing the original WAV path.
      const shortest=[...media.values()].reduce((a,b)=>a.samples<b.samples?a:b);
      await bufferFor(shortest.id);
      if(!replayOnly)tracker=new RiftSpellCues.Tracker();
      report.prepareMs=Math.round(performance.now()-begin);
      return report.loaded
    })();
    return loader
  }
  // Bound both simultaneous decodes and the LRU. A real cast jumps in front
  // of lobby warm-up. No synchronous codec work is done in the render loop.
  async function decode(id){
    const row=media.get(id);
    // decodeAudioData detaches its input. Keep the compressed packet for
    // subsequent cache misses, without another worker round trip in combat.
    const full=await decoder.decodeAudioData(row.packet.slice(0));
    if(full.length<row.samples||full.length-row.samples>=2048||full.numberOfChannels!==row.ch)
      throw Error('Unexpected Vorbis length for '+id);
    let buffer=full;
    if(full.length!==row.samples){
      buffer=decoder.createBuffer(row.ch,row.samples,rate);
      for(let ch=0;ch<row.ch;ch++)buffer.copyToChannel(full.getChannelData(ch).subarray(0,row.samples),ch)
    }
    const bytes=row.ch*row.samples*4;
    while(cache.size&&report.bytes+bytes>limit){
      const first=cache.keys().next().value;
      report.bytes-=cache.get(first).bytes;cache.delete(first)
    }
    const entry={buffer,bytes,loop:row.loop};
    cache.set(id,entry);report.decoded++;report.bytes+=bytes;
    report.peakBytes=Math.max(report.peakBytes,report.bytes);
    return entry
  }
  function pump(){
    while(active<3){
      let job=null;
      for(const it of pending.values()){
        if(it.busy)continue;
        if(!job||it.urgent)job=it;
        if(it.urgent)break
      }
      if(!job)break;
      job.busy=true;active++;
      decode(job.id).then(job.ok,e=>{
        report.errors++;job.fail(e)
      }).finally(()=>{active--;pending.delete(job.id);pump()})
    }
  }
  function bufferFor(id,urgent=true){
    const result=cache.get(id);
    if(result){
      report.hits++;cache.delete(id);cache.set(id,result);return Promise.resolve(result)
    }
    const other=pending.get(id);
    if(other){other.urgent||=urgent;return other.promise}
    const job={id,urgent,busy:false};
    job.promise=new Promise((ok,fail)=>{job.ok=ok;job.fail=fail});
    pending.set(id,job);pump();
    return job.promise
  }
  function preload(){
    if(warm)return warm;
    const ids=new Set();
    let cost=0;
    for(const bank of banks.values())for(const [name,actions]of Object.entries(bank.events)){
      if(!/(_oncast|_cast|_missilecast|_cast_self)$/i.test(name))continue;
      for(const {pool}of actions){
        if(!Array.isArray(pool))continue;
        const id=pool[0],row=media.get(id);
        if(!row||ids.has(id))continue;
        cost+=row.samples*row.ch*4;
        if(cost<limit*.6)ids.add(id)
      }
    }
    return warm=Promise.all([...ids].map(id=>bufferFor(id,false))).then(()=>ids.size)
  }
  // A visible cast is an opportunity to warm its missile, never permission
  // to play it. Preloading does not advance the native variation selection.
  const contactsBySpell={
    'Ahri.Q':'AhriQDamage_hit','Darius.Q':'DariusCleave_hit_outter','Darius.R':'DariusExecute_OnHit',
    'Vi.R':'ViRDunkTarget_land','Garen.E':'GarenE_hit','Garen.R':'GarenR_OnHit',
    'Lux.Q':'LuxLightBindingMis_OnBuffActivate','Lux.W':'LuxPrismaticWaveShield_buffactivate',
    'Lux.E':'LuxLightStrikeKugel_buffactivate','Lux.R':'LuxRBeam_beammiddle',
    'MasterYi.Q':'AlphaStrike_hit','Leona.E':'LeonaZenithBladeMissile_hitchampion',
    'Leona.R':'LeonaSolarFlare_hit','Leona.W':'LeonaSolarBarrier_hit',
    'Veigar.W':'VeigarDarkMatter_hit','Nasus.E':'NasusE_hit','Kassadin.E':'ForcePulse_OnHit'
  };
  function anticipate(cue){
    if(!tracker||pending.size>5)return;
    const key=cue.hero+'.'+cue.slot;
    const flight=RiftSpellCues.flights[key];
    let expected=cue.phase==='cast'&&flight||RiftSpellCues.impacts[key]||contactsBySpell[key];
    if(cue.event==='AhriQReturnMissile_OnMissileLaunch')expected='AhriQReturnDamage_hit';
    if(!expected||expected===cue.event)return;
    const actions=banks.get(cue.hero)?.events[expected];
    for(const action of actions??[]){
      const id=pick(action.pool,cue,cue.hero+':'+action.id,false);
      if(!pending.has(id)&&!cache.has(id))bufferFor(id,false).catch(()=>{})
    }
  }
  function unlock(){
    if(!globalThis.AudioContext)return;
    if(!ctx){
      ctx=new AudioContext({sampleRate:rate,latencyHint:'interactive'});
      master=ctx.createDynamicsCompressor();
      master.threshold.value=-9;master.knee.value=6;master.ratio.value=8;
      master.attack.value=.003;master.release.value=.14;
      master.connect(ctx.destination)
    }
    if(!paused&&ctx.state!=='running')ctx.resume().catch(()=>{})
  }
  const voices=new Set(),tails=new Set(),choices=new Map(),contacts=new Set();
  // Use authored relative dB per leaf. Master level and world attenuation
  // here belong to this Client, outside the original Wwise output bus.
  const gains={cast:.22,flight:.17,hit:.235,sustain:.18,end:.2,passive:.21,ready:.16};
  const priority={cast:5,flight:2,hit:4,sustain:1,end:3,passive:3,ready:2};
  function pick(pool,cue,key,advance=true){
    if(pool.sequence)pool=pool.sequence[Math.min(cue.contact??0,pool.sequence.length-1)];
    if(!Array.isArray(pool))pool=pool[cue.material]??pool.Flesh;
    const n=choices.get(key)??0;
    if(advance)choices.set(key,n+1);
    return pool[n%pool.length]
  }
  function end(v,ms=0,after=0){
    if(!voices.delete(v)&&!tails.delete(v))return;
    if(!v.source)return;
    const at=ctx.currentTime+after/(1000*speed),fade=ms/(1000*speed);
    const amp=v.node.gain;
    if(fade>0&&at>v.start){
      if(amp.cancelAndHoldAtTime)amp.cancelAndHoldAtTime(at);
      else{amp.cancelScheduledValues(at);amp.setValueAtTime(amp.value,at)}
      amp.linearRampToValueAtTime(0,at+fade);
      tails.add(v);
      v.source.stop(at+fade+.003)
    }else v.source.stop()
  }
  function stop(cue){
    for(const v of voices){
      if(v.owner!==cue.owner)continue;
      if(cue.op==='clear'){end(v,35);continue}
      if(!v.group||v.group!==cue.group)continue;
      const [after,ms]=v.action.stop??[0,cue.fade??65];
      end(v,ms,after)
    }
  }
  function reset(){
    epoch++;
    tracker?.reset();
    for(const voice of voices)end(voice);
    for(const voice of tails)end(voice);
    choices.clear();contacts.clear();selfId=null;
    if(ctx&&paused)ctx.resume().catch(()=>{});
    paused=false;speed=1;clock=0
  }
  function transport(freeze,rate){
    const next=Math.max(.25,Math.min(4,rate||1));
    if(speed!==next){
      speed=next;
      for(const v of voices)if(v.source)v.source.playbackRate.value=next
    }
    if(freeze===paused)return;
    paused=freeze;
    if(ctx)(freeze?ctx.suspend():ctx.resume()).catch(()=>{})
  }
  function play(cue,action,index,amount){
    const id=pick(action.pool,cue,cue.hero+':'+action.id);
    const [db,cents,continuous]=action.voices[id];
    const volume=cue.shared?cue.level*frostGains[id]:gains[cue.phase]*amount*(cue.scale??1)*10**(db/20);
    if(!volume||volume<=.0008)return;
    const score=priority[cue.phase]*amount+(cue.owner===selfId?5:0);
    while(voices.size+tails.size>=polyphony&&tails.size){
      end(tails.values().next().value);report.tailCuts++
    }
    if(voices.size>=polyphony){
      let low;
      for(const other of voices)if(!low||other.score<low.score)low=other;
      if(low.score>=score){report.dropped++;return}
      end(low);report.preempted++
    }
    const v={id,owner:cue.owner,group:cue.group,action,score,epoch,start:0};
    voices.add(v);
    report.maxVoices=Math.max(report.maxVoices,voices.size+tails.size);
    const stamp=performance.now(),at=ctx.currentTime+(action.delay||0)/(1000*speed);
    bufferFor(id).then(({buffer,loop})=>{
      if(v.epoch!==epoch||!voices.has(v))return;
      const lag=Math.max(0,(ctx.currentTime-at)*speed);
      if(lag>.18&&!cue.loop&&!continuous){report.dropped++;report.late++;end(v);return}
      const source=v.source=ctx.createBufferSource(),node=v.node=ctx.createGain();
      const start=v.start=Math.max(ctx.currentTime,at);
      source.buffer=buffer;
      source.playbackRate.value=speed;
      source.detune.value=cents;
      if(cue.group&&(cue.loop||continuous)){
        source.loop=true;
        if(loop){source.loopStart=loop[0]/44100;source.loopEnd=loop[1]/44100}
      }
      const rise=(action.rise||0)/(1000*speed);
      if(rise){
        node.gain.setValueAtTime(0,start);
        node.gain.linearRampToValueAtTime(volume,start+rise)
      }else node.gain.value=volume;
      source.connect(node).connect(master);
      source.onended=()=>{voices.delete(v);tails.delete(v);source.disconnect();node.disconnect()};
      source.start(start);
      report.started++;
      if(report.latency.length<2048)report.latency.push(performance.now()-stamp);
      if(observer)observer({...cue,op:'started',id,volume,delay:action.delay||0,index})
    }).catch(e=>{end(v);if(report.errors<=2)console.warn('技能音效解碼失敗',id,e)})
  }
  let observer=null,selfId=null;
  // The same 20 ms block and peak trim as build_attack_audio.render. Use
  // the gain on the decoded float buffer instead of baking another WAV.
  const frostGains={69888753:.73449,67757603:.75045,147327516:.5998};
  function frost(owner,pos,level,tick){
    if(!ctx||!tracker||!banks.has('Ashe')||!level)return false;
    submit({op:'play',hero:'Ashe',owner,slot:'P',phase:'hit',event:'AsheBasicAttack_OnHit',
      pos,tick,shared:true,level});
    return true
  }
  function submit(cue,amount=1){
    if(observer)observer(cue);
    if(cue.op==='link')return;
    if(cue.op!=='play'){stop(cue);return}
    if(!ctx||!amount)return;
    const actions=banks.get(cue.hero)?.events[cue.event];
    if(!actions)return;
    const level=amount/Math.sqrt(actions.length);
    for(let i=0;i<actions.length;i++)play(cue,actions[i],i,level)
  }
  function frame(f,focus,freeze,rate){
    if(!tracker)return;
    if(clock>f.tick+.5)reset();
    transport(freeze,rate);
    if(freeze)return;
    clock=f.tick;
    selfId=RiftSpellCues.key(f.me?.id);
    contacts.clear();
    const cues=tracker.update(f);
    for(const cue of cues){
      let level=1;
      if(cue.pos&&focus){
        const d=Math.hypot(cue.pos.x-focus.x,cue.pos.y-focus.y);
        level=Math.max(0,1-d/2250)*(cue.owner===selfId?1:.72)
      }
      // Several targets on the same screen sample can ask for the same
      // one-shot (e.g. a Garen spin). Keep bound and per-leg sounds separate.
      if(level>0&&cue.phase==='hit'&&!cue.group&&cue.contact==null){
        const k=cue.owner+'|'+cue.event;
        if(contacts.has(k)){report.merged++;continue}
        contacts.add(k)
      }
      submit(cue,level)
    }
    if(focus)for(const cue of cues)if((cue.phase==='cast'||cue.phase==='flight')&&
        Math.hypot(cue.pos.x-focus.x,cue.pos.y-focus.y)<1850)anticipate(cue)
  }
  return {prepare,receive,preload,unlock,transport,reset,frame,submit,frost,
    handles:hero=>!!tracker&&banks.has(hero),
    observe:fn=>{observer=fn},
    stats:()=>({...report,latency:report.latency.slice(),voices:voices.size+tails.size,pending:pending.size,
      cache:cache.size,worker:!!worker,paused,limit,polyphony,state:ctx?.state})}
})();
