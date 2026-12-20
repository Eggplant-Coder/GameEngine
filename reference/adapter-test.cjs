// Adapter invariants against the unmodified controller's public world reads.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const root=path.resolve(__dirname,'..');
require('../play/reference.js');require('../client/reference-adapter.js');require('../client/core.js');
const load=p=>fs.readFileSync(path.resolve(root,p)),json=p=>JSON.parse(load(p));
const read=name=>load('client/assets/maps/'+name);
const wasm=load('target/wasm32-unknown-unknown/release/sim_web.wasm');
const config={heroes:json('content/champions.json'),items:json('content/items.json'),seed:7001,
  layout:JSON.parse(read('rift-layout.json')),meta:JSON.parse(read('rift-nav.json')),grid:Uint8Array.from(read('rift-nav.bin')).buffer};
const w=new WasmRift(wasm);w.start(config.seed,null);
const blue=new ReferenceSeats(config,'blue',1023);
const observation=w.team('Blue',1023);
const own=observation.shared.units.find(q=>q.kind==='Turret'&&q.site===10);
assert(own&&!own.vulnerable);
blue.update(observation);
assert.equal(blue.ref.targetable(blue.sites[10]),false);
// Simulated network delta: the hidden outer tower is gone; the authoritative
// visible next tower now reports itself as vulnerable.
observation.shared.units=observation.shared.units.filter(q=>q.site!==13||q.kind!=='Turret');
own.vulnerable=true;
blue.update(observation);
assert.equal(blue.ref.targetable(blue.sites[10]),true);
// Reusing a slot must not turn the previous controller target into a different unit.
const sample={...own,id:{slot:45,generation:1},kind:'Melee',site:null,seat:null};
observation.shared.units.push(sample);
blue.update(observation);
const prior=blue.entities.get(blue.entityKey(sample.id));
sample.id={slot:45,generation:2};sample.kind='Caster';
blue.update(observation);
assert.equal(blue.handles.has(prior.id),false);
assert.equal(blue.entities.get(blue.entityKey(sample.id)).kind,'caster');
for(const team of ['blue','red']){
 for(let seat=0;seat<10;seat++){
   const adapter=new ReferenceSeats(config,team,1023^(1<<seat));
   const frame=w.team(team==='blue'?'Blue':'Red',adapter.mask);
   const actions=adapter.update(frame);
   assert(actions.every(c=>c.seat!==seat&&(c.seat<5)===(team==='blue')));
   assert(actions.some(c=>c.kind.Move));
 }
}
console.log('Topology delta and all ten human seat masks passed');
// No frames are read during contact. Both teams get the Rust TAB history.
assert.equal(w.submit(5,{Buy:1036}),null);
w.run(1);
assert.deepEqual(w.observe(0).tab[5].items,[0,0,0,0,0,0]);
assert.equal(w.observe(5).tab[5].items[0],1036);
assert.equal(w.submit(0,{Move:{x:-300,y:300}}),null);
assert.equal(w.submit(5,{Move:{x:300,y:-300}}),null);
w.run(960);
assert.equal(w.submit(5,'Recall'),null);
w.run(600);
assert.equal(w.submit(5,{Sell:0}),null);
w.run(1);
const remembered=w.observe(0);
assert(!remembered.units.some(u=>u.seat===5));
assert.equal(remembered.tab[5].items[0],1036);
assert.equal(w.observe(5).tab[5].items[0],0);
console.log('WASM TAB inventory survives contact between observations');
