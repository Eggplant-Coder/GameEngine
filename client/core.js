// All gameplay state resides behind the single WASM mailbox. This adapter
// does frame pacing, seat routing and recording, never movement or damage.
globalThis.WasmRift=class WasmRift {
  constructor(bytes){
    this.memory=new WebAssembly.Instance(new WebAssembly.Module(bytes)).exports;
    this.decoder=new TextDecoder();this.encoder=new TextEncoder();
    this.description=this.call({op:'describe'});
    if(this.description.version!==2||this.description.tick_ms!==this.memory.ls_tick_ms()||this.description.seats!==10)throw Error('Incompatible simulator');
  }
  call(input){
    const api=this.memory,bytes=this.encoder.encode(JSON.stringify(input));
    const offset=api.ls_input(bytes.length);
    if(!offset)throw Error('Oversized request');
    new Uint8Array(api.memory.buffer,offset,bytes.length).set(bytes);
    const len=api.ls_call();
    if(!len)throw Error('No response from simulator');
    return JSON.parse(this.decoder.decode(new Uint8Array(api.memory.buffer,api.ls_output(),len)))
  }
  check(input){
    const result=this.call(input);
    if(result.error)throw Error(input.op+': '+result.error);
    return result
  }
  start(seed,control,options={}){
    if(this.route)this.check({op:'close',route:this.route});
    this.tick=0;this.winner=null;this.terminal=false;this.seed=seed;
    this.seq=Array(10).fill(0);this.commands=[];this.record=!!options.record;
    this.roster=(options.roster??this.description.roster).slice();
    const created=this.check({op:'create',seed,map:options.map||'Rift',roster:this.roster,
      limit:options.limit,record:this.record||!!options.replay,practice:!!options.practice});
    this.route=created.route;this.config=created.config;this.roster=this.config.roster;
    this.control=control;
    this.next=this.tick;
    this.submitted=Array(10).fill(0);this.rejected={};
    this.cursors=Array(10).fill(0);
  }
  observe(seat,after=0){return this.check({op:'observe',route:this.route,seat,after})}
  delta(seat){
    const f=this.observe(seat,this.cursors[seat]);
    const gap=Math.max(0,f.first_event-this.cursors[seat]-1);
    this.cursors[seat]=f.next_event-1;
    f.dropped=gap;
    return f;
  }
  team(team,mask=1023){return this.check({op:'team',route:this.route,team,mask})}
  submit(seat,kind,tick=this.tick){
    const seq=++this.seq[seat];
    const r=this.call({op:'submit',route:this.route,seat,seq,tick,kind});
    if(r.error){this.rejected[r.error]=(this.rejected[r.error]||0)+1;return r.error}
    if(this.record)this.commands.push({submitted:this.tick,tick,seat,seq,kind});
    this.submitted[seat]++;return null
  }
  decisions(){
    if(!this.control||this.tick<this.next)return;
    // Local rule controllers only. Keyboard and mouse input remain immediate.
    this.next=this.tick+4;
    for(const side of this.control){
      const name=side.team;
      if(!(side.mask&(name==='Blue'?31:992)))continue;
      const state=this.team(name,side.mask);
      for(const input of side.update(state)){
        this.submit(input.seat,input.kind)
      }
    }
  }
  run(n){
    const target=this.tick+n;
    while(this.tick<target&&!this.terminal){
      this.decisions();
      const ticks=Math.min(target-this.tick,3600,this.control?this.next-this.tick:3600);
      const res=this.check({op:'step',route:this.route,ticks});
      this.tick=res.tick;this.winner=res.winner;this.terminal=!!res.winner||res.truncated;
      if(!res.actual_ticks&&!this.terminal)throw Error('Clock did not advance')
    }
    return this.tick
  }
  hash(){return this.check({op:'hash',route:this.route}).hash.map(n=>n.toString(16).padStart(2,'0')).join('')}
  replayDigest(){return this.check({op:'replay_digest',route:this.route}).hash.map(n=>n.toString(16).padStart(2,'0')).join('')}
  tape(){
    if(!this.record)throw Error('Recording was not enabled at creation');
    const d=this.description;
    return {version:d.replay_version,...d.release,rules_fingerprint:d.rules_fingerprint,
      digest_version:d.digest_version,...this.config,until:this.tick,commands:this.commands.slice(),hash:this.replayDigest()}
  }
  validateTape(t){
    const d=this.description, uint=n=>Number.isSafeInteger(n)&&n>=0;
    if(t.version!==d.replay_version||t.digest_version!==d.digest_version)throw Error('不支援的回放或摘要格式');
    if(t.r!==d.release.r||!Array.isArray(t.rules_fingerprint)||t.rules_fingerprint.length!==32||
       t.rules_fingerprint.some((x,i)=>x!==d.rules_fingerprint[i]))throw Error('回放的規則版本或指紋不符');
    if(!uint(t.seed)||!uint(t.until)||!uint(t.limit)||!t.limit||t.until>t.limit||
       !['Rift','Barrage','Teamfight','Fixture'].includes(t.map)||
       !Array.isArray(t.roster)||t.roster.length!==d.seats||!t.roster.every(c=>d.champions.includes(c))||
       typeof t.hash!=='string'||!/^[a-f0-9]{64}$/.test(t.hash)||
       !Array.isArray(t.commands)||t.commands.length>500000)throw Error('回放設定或摘要無效');
    let previous=0;
    for(const c of t.commands){
      if(!c||!uint(c.seat)||c.seat>=d.seats||!uint(c.seq)||!uint(c.tick)||!uint(c.submitted)||
        c.submitted<previous||c.submitted>t.until||c.tick<c.submitted||c.tick>=t.limit)throw Error('回放指令或時間無效');
      previous=c.submitted
    }
  }
  startReplay(t){
    this.validateTape(t);
    this.start(t.seed,null,{roster:t.roster,map:t.map,limit:t.limit,replay:true});
    if(this.roster.some((key,i)=>key!==t.roster[i]))throw Error('回放名單與地圖不符')
  }
};
