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
    this.route=this.check({op:'create',seed,map:options.map||'Rift',roster:this.roster}).route;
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
  tape(){return {version:2,seed:this.seed,roster:this.roster,rules:this.description.rules,until:this.tick,commands:this.commands,hash:this.hash()}}
};
