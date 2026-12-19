// Test only the ABI of the supplied decision code. No training, optimization or weight I/O.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const root=path.resolve(__dirname,'..');
require('../play/reference.js');require('../client/reference-adapter.js');require('../client/core.js');
const load=p=>fs.readFileSync(path.resolve(root,p)),json=p=>JSON.parse(load(p));
const read=name=>load('../practice/web-lol-main/public/assets/maps/'+name);
const wasm=load('target/wasm32-unknown-unknown/release/sim_web.wasm');
const config={heroes:json('content/champions.json'),items:json('content/items.json'),seed:Number(process.argv[5]||7001),
  layout:JSON.parse(read('rift-layout.json')),meta:JSON.parse(read('rift-nav.json')),grid:Uint8Array.from(read('rift-nav.bin')).buffer};
const w=new WasmRift(wasm);
const seconds=Number(process.argv[2]||120),human=Number(process.argv[3]||-1);
const mask=human<0?1023:1023^(1<<human);
const refs=['blue','red'].map(t=>new ReferenceSeats(config,t,mask));
w.start(config.seed,refs,{record:true});
const start=performance.now();
const results=[],checks=[];
try{
  while(!w.terminal&&w.tick<seconds*60){
    w.run(Math.min(30*60,seconds*60-w.tick));
    checks.push({tick:w.tick,hash:w.hash()});
    const seats=w.description.roster.map((key,i)=>{
      const v=w.observe(i,Number.MAX_SAFE_INTEGER).me;
      return [key,Math.round(v.pos.x),Math.round(v.pos.y),v.level,v.kills,v.deaths,v.cs,v.rank.join(''),v.items.filter(Boolean).join('+')]
    });
    if(w.tick<=1800||w.terminal||w.tick>=seconds*60)console.table(seats);
    console.log(w.tick,'submitted',w.submitted.join('/'),'rejected',JSON.stringify(w.rejected),'ms',Math.round(performance.now()-start),w.winner);
    results.push({tick:w.tick,seats})
  }
}catch(e){console.error('tick',w.tick,'orders',w.commands.slice(-3));throw e}
assert(w.submitted.every((n,i)=>i===human?n===0:n>0));
const tape=w.tape();
if(process.argv[6])fs.writeFileSync(process.argv[6],JSON.stringify({...tape,checks,winner:w.winner}));
const fork=new WasmRift(wasm);
fork.start(tape.seed,null);
for(const c of tape.commands){
  fork.run(c.submitted-fork.tick);
  fork.seq[c.seat]=c.seq-1;
  assert.equal(fork.submit(c.seat,c.kind,c.tick),null)
}
fork.run(tape.until-fork.tick);assert.equal(fork.hash(),tape.hash);
console.log('replay verified',w.tick,tape.commands.length,tape.hash);
if(process.argv[4])fs.writeFileSync(process.argv[4],JSON.stringify({results,submitted:w.submitted,rejected:w.rejected,hash:tape.hash,winner:w.winner},null,2));
