// Adapter invariants against the unmodified controller's public world reads.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const root=path.resolve(__dirname,'..');
require('../play/reference.js');require('../client/reference-adapter.js');require('../client/core.js');
const load=p=>fs.readFileSync(path.resolve(root,p)),json=p=>JSON.parse(load(p));
const read=name=>load('../practice/web-lol-main/public/assets/maps/'+name);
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
