// Check the public projection only. No renderer or bot required.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
require('../play/data.js');
require('../client/roster.js');
const elements = new Map();
const document = { getElementById(id) {
  if (!elements.has(id)) elements.set(id, {innerHTML:'',replaceChildren(){this.innerHTML=''},querySelectorAll(){return []}});
  return elements.get(id);
}};
const js = fs.readFileSync('client/hud.js','utf8');
const ui = vm.runInNewContext(js+'\n;RiftHUD',{RiftContent,RiftDraft,document});
const get = id => document.getElementById(id).innerHTML;
const hud = Object.assign(Object.create(ui.HUD.prototype),{
  lineup:ui.defaultLineup, bySeat:Array(10).fill(null), seat:1, feed:[], view:{team:'Blue'}
});
const tab = hud.lineup.map(()=>({items:[0,0,0,0,0,0]}));
const scoreboard = tab.map((_,i)=>({kills:i===0?1:0,deaths:i===5?1:0,assists:0,
    cs:i===5?40:0,level:1,dead:i===5,respawn_seconds:i===5?9:0}));
const f={tick:772,seat:1,kills:[1,0],units:[],tab,scoreboard,me:scoreboard[1],events:[],
  kill_feed:[{killer_seat:0,victim_seat:5,assist_mask:20,age_seconds:0.132}]};
hud.frame(f,true);
hud.board();
const feed=get('feed');
assert.match(feed,/garen\.png/);
assert.match(feed,/darius\.png/);
assert.equal((feed.match(/<img/g)||[]).length,4);
assert.match(get('scoreboard'),/40 CS/);
assert.match(get('scoreboard'),/0 \/ 1 \/ 0/);
assert.match(get('scoreboard'),/9s/);
assert.equal((get('scoreboard').match(/class="scoreline/g)||[]).length,10);
hud.frame(f);
assert.equal(get('feed'),feed);
hud.bySeat[5]={score:{kills:100,cs:99},level:18};
hud.frame({...f,kill_feed:[]});
hud.board();
assert.equal(get('feed'),'');
assert.doesNotMatch(get('scoreboard'),/99 CS/);
assert.match(get('scoreboard'),/40 CS/);
console.log('V7 TAB, assist portraits, expiry and stale client cache isolation passed');

require('../client/core.js');
const game = new WasmRift(fs.readFileSync('target/wasm32-unknown-unknown/release/sim_web.wasm'));
game.start(42,null,{record:true,roster:['Ashe','Garen','MasterYi','Ahri','Leona','Ezreal','Darius','Vi','Lux','Morgana']});
hud.lineup = game.roster.map(name=>ui.champions.find(h=>h.key===name.toLowerCase()));
const oldTape = JSON.parse(fs.readFileSync('releases/R006.A002.B0008/sample.rift'));
assert.throws(()=>game.startReplay(oldTape), /規則版本或指紋不符/);
const opening = [game.observe(1), game.observe(6)];
const draft = opening[0].tab.map(row => row.champion);
assert.ok(draft.length === 10 && draft.every(name => name != null));
assert.deepEqual(opening[1].tab.map(row => row.champion), draft);
for (const [side, frame] of opening.entries()) {
  assert.equal(frame.tick, 0);
  assert.equal(frame.last_seen.length, 0);
  assert.equal(frame.units.some(u => u.seat != null && Math.floor(u.seat / 5) !== side), false);
}
hud.frame(opening[0],true);
hud.board();
assert.equal((get('scoreboard').match(/\bunseen" data-seat-id=/g)||[]).length,5);
const submit = (i,kind) => assert.equal(game.submit(i,kind),null);
submit(0,{Move:{x:-300,y:300}});
submit(5,{Move:{x:300,y:-300}});
game.run(485);
submit(0,{Attack:game.observe(0).units.find(u=>u.seat===5).id});
game.run(33);
submit(0,'Stop');
submit(5,{Move:{x:-1400,y:930}});
game.run(230);
const killed=game.observe(1);
const event=killed.events.find(e=>e.kind==='Death'&&e.target?.slot===5);
assert.equal(killed.units.find(u=>u.id.slot===event.source.slot).kind,'Turret');
assert.equal(event.death.killer_seat,0);
assert.equal(event.death.assist_mask,0);
assert.ok(!('death_id' in event.death));
assert.deepEqual(killed.kills,[1,0]);
hud.frame(killed,true);
hud.board();
assert.match(get('scoreboard'),/10s/);
assert.match(get('feed'),/ashe\.png/);
assert.match(get('feed'),/ezreal\.png/);
game.run(150);
hud.frame(game.observe(1));
hud.board();
assert.equal(get('feed'),'');
assert.match(get('scoreboard'),/6s/);
game.run(161);
const respawned=game.observe(1);
assert.equal(respawned.scoreboard[5].dead,false);
assert.equal(respawned.scoreboard[5].respawn_seconds,0);
assert.equal(respawned.units.some(u=>u.seat===5),false);
console.log('V7 WASM tower finisher, original damage source, delayed respawn and feed expiry passed');
if (process.argv[2]) fs.writeFileSync(process.argv[2], JSON.stringify(game.tape()), {flag:'wx'});
