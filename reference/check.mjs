// Differential tests use the same local commands on native and WASM.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';

const engine=new URL('../',import.meta.url);
const exe=fileURLToPath(new URL('target/release/sim-host.exe',engine));
const wasm=readFileSync(new URL('target/wasm32-unknown-unknown/release/sim_web.wasm',engine));
const api=new WebAssembly.Instance(new WebAssembly.Module(wasm)).exports;
const tickMs=api.ls_tick_ms();
assert.equal(tickMs,33);

const requests=[];
function run(obj){
 const query=JSON.stringify(obj);
 requests.push(query);
 const b=new TextEncoder().encode(query);
 const offset=api.ls_input(b.length);
 assert(offset>0);
 new Uint8Array(api.memory.buffer,offset,b.length).set(b);
 const len=api.ls_call();
 assert(len>0);
 const out=JSON.parse(new TextDecoder().decode(new Uint8Array(api.memory.buffer,api.ls_output(),len)));
 if(out.error)throw Error(JSON.stringify({obj,out}));
 return out;
}
const results=[];
const call=obj=>{const res=run(obj);results.push(res);return res};
const registry=call({op:'describe'});
assert.equal(registry.roster.length,10);
assert.equal(registry.seats,10);
assert(registry.roster.every(name=>registry.champions.includes(name)));
const a=call({op:'create',seed:7001,map:'Fixture'}).route;
const b=call({op:'create',seed:7002,map:'Fixture'}).route;
const start=[],dest=[];
for(let seat=0;seat<10;seat++){
 const initial=call({op:'observe',route:a,seat}).me;
 start.push(initial.pos);
 const point={x:initial.pos.x+400,y:initial.pos.y};
 dest.push(point);
 call({op:'submit',route:a,seat,seq:1,tick:0,kind:{Move:point}});
}
const walkTicks=Math.ceil(500/tickMs), walkSeconds=walkTicks*tickMs/1000;
call({op:'step',route:a,ticks:walkTicks});
const distances=[];
for(let seat=0;seat<10;seat++){
 const me=call({op:'observe',route:a,seat}).me;
 const dx=me.pos.x-start[seat].x;
 assert(Math.abs(dx-me.ms*walkSeconds)<1e-7);distances.push(dx)
}
assert.equal(call({op:'observe',route:b,seat:0}).tick,0);
call({op:'submit',route:a,seat:0,seq:2,tick:walkTicks,kind:'Stop'});
call({op:'submit',route:a,seat:0,seq:3,tick:walkTicks+1,kind:{Learn:'W'}});
call({op:'submit',route:a,seat:0,seq:4,tick:walkTicks+2,kind:{Cast:{slot:'W',point:dest[0],target:null}}});
call({op:'step',route:a,ticks:20});
assert.equal(call({op:'observe',route:a,seat:0}).me.rank[1],1);
const child=call({op:'fork',route:a}).route;
for(const route of [a,child])call({op:'step',route,ticks:160});
assert.deepEqual(call({op:'hash',route:a}).hash,call({op:'hash',route:child}).hash);
// Full supplied map. Both backends see the exact same tape, including a ward
// at spawn, both teams moving, combat, duplicate clocks and a midgame fork.
const real=call({op:'create',seed:9921,map:'Rift'}).route;
assert.equal(call({op:'trace',route:real}).ticks,0);
const send=(seat,tick,seq,kind)=>call({op:'submit',route:real,seat,tick,seq,kind});
for(let seat=0;seat<10;seat++){
 const pos=call({op:'observe',route:real,seat}).me.pos;
 send(seat,0,1,{Ward:pos});
 send(seat,0,2,{Learn:'W'});
 send(seat,0,3,{AttackMove:seat<5?{x:5818,y:-5810}:{x:-5874,y:5765}});
}
send(0,1400,4,{Cast:{slot:'W',point:{x:1800,y:-1800},target:null}});
let simTick=0;
for(const ticks of [1,1399,16,30,354,301,1199,1800,3600]){
 const res=call({op:'step',route:real,ticks});
 simTick+=ticks;
 assert.equal(res.tick,simTick);
 assert.equal(call({op:'trace',route:real}).ticks,simTick);
 call({op:'hash',route:real});
 for (const seat of [0,7])call({op:'observe',route:real,seat,after:0});
}
const other=call({op:'fork',route:real}).route;
for(const route of [other,real])call({op:'step',route,ticks:3600});
assert.deepEqual(call({op:'hash',route:other}).hash,call({op:'hash',route:real}).hash);
const combatTrace=call({op:'trace',route:real});
assert(combatTrace.contacts>0&&combatTrace.events.every(n=>n>0));
const dense=call({op:'create',seed:114,map:'Barrage'}).route;
call({op:'trace',route:dense});
for(let i=0;i<2;i++)call({op:'step',route:dense,ticks:3600});
const denseTrace=call({op:'trace',route:dense});
assert(denseTrace.contacts>50&&denseTrace.events.every(n=>n>1024));
const native=spawnSync(exe,['json'],{windowsHide:true,input:requests.join('\n')+'\n',encoding:'utf8',maxBuffer:32*1024*1024});
if(native.error)throw native.error;
assert.equal(native.status,0,native.stderr);
const nativeResults=native.stdout.trim().split(/\r?\n/).map(line=>JSON.parse(line));
assert.equal(nativeResults.length,results.length);
for(let n=0;n<results.length;n++){
 try{assert.deepEqual(nativeResults[n],results[n]);}
 catch(e){console.error('First mismatch',n,requests[n]);throw e}
}
console.log('Rust native and WASM match:',requests.length,'requests, fixture + Rift, 10 seats and simultaneous branches');

const maps=new URL('client/assets/maps/',engine);
const read=file=>readFileSync(new URL(file,maps));
const nav=read('rift-nav.bin'),metadata=JSON.parse(read('rift-nav.json'));
assert.equal(createHash('sha256').update(nav).digest('hex'),metadata.output.sha256);
const stats=JSON.parse(readFileSync(new URL('content/champions.json',engine)));
assert.equal(registry.catalog_size,stats.length);
const byKey=new Map(stats.map(row=>[row.key,row]));
for(const [i,d] of distances.entries()){
 const hero=byKey.get(registry.roster[i].toLowerCase());
 assert(Math.abs(d/walkSeconds-hero.ms)<1e-6,'movement rate '+hero.key);
}
console.log('Verified ten movement rates against the local champion catalog');
