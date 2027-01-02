// Real commands only. Record before any follow-up arrow launches and after
// all five have hit. Python replays both cutoffs against the native host.
'use strict';
const assert = require('node:assert/strict');
require('../client/core.js');
require('../play/runtime.js');
const game = new WasmRift(Buffer.from(RiftRuntime.wasm, 'base64'));
game.start(184, null, {map:'Fixture', record:true, roster:['Ashe','Garen','MasterYi','Ahri','Leona','Ezreal','Darius','Vi','Lux','Morgana']});
assert.equal(game.submit(0, {Learn:'Q'}), null);
assert.equal(game.submit(0, {AttackMove:{x:2800,y:-440}}), null);
for (let i=0; i<900 && game.observe(0).me.focus!==4; i++) game.run(1);
const cast = game.tick;
assert.equal(game.observe(0).me.focus, 4);
assert.equal(game.submit(0, {Cast:{slot:'Q',point:{x:0,y:0},target:null}}), null);
const owner = game.observe(0).me.id;
const ours = e => e.source?.slot===owner.slot && e.source.generation===owner.generation;
const released = e => ours(e) && e.kind==='BasicRelease' && e.tick>=cast;
for(let i=0; i<60; i++){
  game.run(1);
  if(game.observe(0).events.some(released)) break;
}
const pending = game.tape();
const launch = pending.until-1;
assert(game.observe(0).events.some(e=>released(e) && e.tick===launch));
game.run(25);
const hits = game.observe(0).events.filter(e=>ours(e) && e.kind==='Hit' && e.tick>=launch);
assert.equal(hits.length, 5);
console.log(JSON.stringify([pending,game.tape()]));
