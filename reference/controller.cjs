// Test only the ABI of the local rule controller. No training, optimization or weight I/O.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const root=path.resolve(__dirname,'..');
require('../play/data.js');require('../client/roster.js');require('../client/player-input.js');require('../client/core.js');
const load=p=>fs.readFileSync(path.resolve(root,p));
const wasm=load('target/wasm32-unknown-unknown/release/sim_web.wasm');
const args=process.argv.filter(v=>v!=='--paired');
const config=RiftContent,seed=Number(args[5]||7001);
const w=new WasmRift(wasm);
const seconds=Number(args[2]||120),human=Number(args[3]||-1);
const ticks=s=>Math.ceil(s*1000/w.description.tick_ms);
const limit=ticks(seconds);
const mask=human<0?1023:1023^(1<<human);
const bots=require('../rule_based_ai/controller');
const refs=['Blue','Red'].map(t=>bots.create(config,t,mask,seed));
const roster=process.argv.includes('--paired')?pairedRoster(seed).map(i=>w.description.roster[i]):undefined;
w.start(seed,refs,{record:true,roster});
const start=performance.now();
const results=[],checks=[],failed={},failureExamples=[];
function auditCommands(){
  for(const seat of [0,5]){
    const f=w.delta(seat);
    assert.equal(f.dropped,0,'controller audit missed events');
    for(const e of f.events)if(e.kind?.Rejected){
      const name=e.kind.Rejected;
      failed[name]=(failed[name]||0)+1;
      if(failureExamples.length<12)failureExamples.push([e.tick,e.source?.slot,e.seq,name]);
    }
  }
}
try{
  while(!w.terminal&&w.tick<limit){
    const until=Math.min(ticks((checks.length+1)*30),limit);
    while(w.tick<until&&!w.terminal){
      w.run(Math.min(ticks(3),until-w.tick));
      auditCommands();
    }
    checks.push({tick:w.tick,hash:w.replayDigest()});
    const seats=w.roster.map((key,i)=>{
      const v=w.observe(i,Number.MAX_SAFE_INTEGER).me;
      return [key,Math.round(v.pos.x),Math.round(v.pos.y),v.level,v.kills,v.deaths,v.cs,v.rank.join(''),v.items.filter(Boolean).join('+')]
    });
    if(w.tick<=ticks(30)||w.terminal||w.tick>=limit)console.table(seats);
    console.log(w.tick,'submitted',w.submitted.join('/'),'rejected',JSON.stringify(w.rejected),'ms',Math.round(performance.now()-start),w.winner);
    results.push({tick:w.tick,seats})
  }
}catch(e){console.error('tick',w.tick,'orders',w.commands.slice(-3));throw e}
assert(w.submitted.every((n,i)=>i===human?n===0:n>0));
const tape=w.tape();
if(args[6])fs.writeFileSync(args[6],JSON.stringify({...tape,checks,winner:w.winner}));
const fork=new WasmRift(wasm);
fork.startReplay(tape);
for(const c of tape.commands){
  fork.run(c.submitted-fork.tick);
  fork.seq[c.seat]=c.seq-1;
  assert.equal(fork.submit(c.seat,c.kind,c.tick),null)
}
fork.run(tape.until-fork.tick);assert.equal(fork.replayDigest(),tape.hash);
console.log('replay verified',w.tick,tape.commands.length,tape.hash);
if(args[4])fs.writeFileSync(args[4],JSON.stringify({results,submitted:w.submitted,rejected:w.rejected,failed,failureExamples,hash:tape.hash,winner:w.winner},null,2));
