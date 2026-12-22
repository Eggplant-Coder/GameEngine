// Offline verification of the player's action boundary using the packaged game.
const assert=require('node:assert/strict');
require('../play/data.js');
require('../play/runtime.js');
require('../client/core.js');
require('../client/roster.js');
require('../client/controller.js');
require('../client/player-input.js');
const w=new WasmRift(Buffer.from(RiftRuntime.wasm,'base64')),data=RiftContent;
w.start(7001,null);
const blue=new PlayerSeats(data,'Blue',31);
const observation=w.team('Blue',31);
const actor=observation.actors[0], pos={x:200,y:400},id={slot:45,generation:1};
const creep={...observation.shared.units[0],champion:null,seat:null,kind:'Melee',team:'Red',attackable:true,
  id,pos,radius:48,hp:340,max_hp:450};
const rival={...creep,kind:'Hero',champion:'Darius',id:{slot:7,generation:2},pos:{x:380,y:400}};
const resolve=(op,x=300,units=[creep,rival],name='MasterYi')=>
  blue.resolve({op,point:[x,400]},actor,name,units,true);
assert.deepEqual(resolve('RightClick',315,[creep]),{Attack:id});
assert.deepEqual(resolve('RightClick',316,[creep]),{Move:{x:316,y:400}});
assert.deepEqual(resolve('RightClick',285),{Attack:id});
assert.deepEqual(resolve('RightClick',300),{Attack:rival.id});
assert.deepEqual(resolve('RightClick',300,[rival,creep]),{Attack:rival.id});
assert.deepEqual(resolve('Q',285).Cast.target,id);
assert.deepEqual(resolve('R',285,[creep,rival],'Garen').Cast.target,rival.id);
assert.equal(resolve('R',285,[creep],'Garen'),'Hold');
assert.equal(resolve('W',285,[creep],'Ashe').Cast.target,null);
assert.deepEqual(resolve('E',285,[creep],'Morgana').Cast.target,actor.id);
assert.deepEqual(resolve('AttackMove'),{AttackMove:{x:300,y:400}});
assert.deepEqual(resolve('D',305,[creep]),{Smite:id});
assert.equal(resolve('Smite',320,[creep]),'Hold');
assert.deepEqual(resolve('F'),{Flash:{x:300,y:400}});
for(const bad of [{op:'Attack',target:id},{op:'RightClick',point:[0,0],target:id},
  {op:'Move',point:[NaN,2]},{op:'Q',point:[9000,1]},{op:'Hold',seat:3},{op:'Learn',slot:'QQ'}]){
  assert.throws(()=>blue.resolve(bad,actor,'Ashe',[],false))
}
const fort={...creep,kind:'Turret',attackable:false};
assert.ok(resolve('RightClick',300,[fort]).Move);
fort.attackable=true;
assert.deepEqual(resolve('RightClick',300,[fort]),{Attack:id});
const replacement={...creep,id:{...id,generation:2}};
assert.deepEqual(resolve('RightClick',300,[replacement]),{Attack:replacement.id});
assert.ok(resolve('RightClick',300,[]).Move);
const clock=[];
const recorder=new PlayerSeats(data,'Blue',1,()=>({decide(obs){
  assert.doesNotMatch(JSON.stringify(obs),/"(id|target|seat|owner|generation|route|order|last_seq)":/);
  clock.push(obs.tick);
  return {op:'Hold'}
}}));
w.start(7001,[recorder]);
assert.equal(w.description.tick_ms,33);
assert.equal(data.tick_ms,w.description.tick_ms);
const ticks=ms=>Math.ceil(ms/w.description.tick_ms);
w.run(ticks(1000));
assert.deepEqual(clock,[0,4,8,12,16,20,24,28]);
w.start(7001,null);
for(const team of ['Blue','Red'])for(let seat=0;seat<10;seat++){
  const adapter=new PlayerSeats(data,team,1023^(1<<seat));
  const frame=w.team(team,adapter.mask),first=team==='Blue'?0:5;
  const actions=adapter.update(frame);
  assert.equal(actions.length,5-Number(seat>=first&&seat<first+5));
  assert(actions.every(c=>c.seat!==seat&&c.seat>=first&&c.seat<first+5&&c.kind.Buy));
  adapter.mask=0;
  assert.deepEqual(adapter.update(frame),[]);
}
// Full bags cannot use slots reserved for a sibling ingredient.
const bot=new LanePlayer(data,'Blue','bot');
assert.equal(bot.shop({champion:'Ashe',gold:350,items:[1055,3006,6672,3153,6670,3035]}),null);
assert.deepEqual(bot.shop({champion:'Ashe',gold:3500,items:[1055,3006,6672,3153,6670,3035]}),{op:'Buy',item:3036});
assert.equal(bot.shop({champion:'Ashe',gold:350,items:[1055,3006,6672,3153,6670,1036]}),null);
// Same masked inputs and coordinate actions used by the actual player worker.
const me={champion:'Ashe',x:0,y:0,hp:600,max_hp:600,range:600,radius:65,ad:60,
  level:6,items:[],mana:0,max_mana:300,attackWait:0,charging:null,gold:0,
  can:{locomotion:true,attack:true,cast:[false,false,false,false],learn:[],recall:true}};
const ctx={me,tick:3000,units:[],projectiles:[]};
const foe={kind:'Caster',team:'Red',x:290,y:-290,lane:2,attackable:true,armor:0,radius:48,shield:0,hp:30};
const mid=new LanePlayer(data,'Blue','mid');
const minions=[foe,{...foe,hp:150,x:90,y:-90}];
assert.deepEqual(mid.decide({...ctx,units:minions}),{op:'RightClick',point:[290,-290]});
assert.deepEqual(mid.decide({...ctx,me:{...me,windup:true},units:minions}),{op:'Hold'});
assert.deepEqual(mid.decide({...ctx,me:{...me,hp:80}}).op,'Move');
assert.deepEqual(mid.decide({...ctx,tick:3200,me:{...me,hp:80}}).op,'Recall');
const incoming={x:-270,y:0,dx:1,dy:0,speed:1200,radius:60};
const dodge=mid.decide({...ctx,tick:3600,projectiles:[incoming]});
assert.equal(dodge.op,'Move');assert.equal(dodge.point[0],0);
assert(Math.abs(dodge.point[1])>incoming.radius+me.radius);
const nearTower={...foe,kind:'Turret',x:450,y:-450,range:750,radius:88};
const escape=mid.decide({...ctx,tick:3800,units:[nearTower]});
assert.equal(escape.op,'Move');assert(escape.point[0]<0&&escape.point[1]>0);
const escort={...foe,team:'Blue',attackable:false,lane:1};
assert.deepEqual(mid.decide({...ctx,tick:3808,units:[nearTower,escort]}),{op:'RightClick',point:[450,-450]});
const jungler=new LanePlayer(data,'Blue','jungle');
const start=jungler.route[0];
const setup={...me,...start,champion:'MasterYi',treats:0,can:{...me.can,smite:true}};
assert.equal(jungler.decide({...ctx,tick:3400,me:setup,units:[{...foe,...start,monster:'Blue',kind:'Monster',max_hp:2000,hp:560}]}).op,'D');
console.log('Verified 2D actions, slot reuse, target filters, masked HUD, 4-tick rule controller, seat takeover and purchases');
// No frames are read during contact. Both teams get the Rust TAB history.
assert.equal(w.submit(5,{Buy:1036}),null);
w.run(1);
assert.deepEqual(w.observe(0).tab[5].items,[0,0,0,0,0,0]);
assert.equal(w.observe(5).tab[5].items[0],1036);
assert.equal(w.submit(0,{Move:{x:-300,y:300}}),null);
assert.equal(w.submit(5,{Move:{x:300,y:-300}}),null);
w.run(ticks(16000));
assert.equal(w.submit(5,'Recall'),null);
w.run(ticks(10000));
assert.equal(w.submit(5,{Sell:0}),null);
w.run(1);
const remembered=w.observe(0);
assert(!remembered.units.some(u=>u.seat===5));
assert.equal(remembered.tab[5].items[0],1036);
assert.equal(w.observe(5).tab[5].items[0],0);
console.log('WASM TAB inventory survives contact between observations');

// Exercise each same-role pairing through the real create/observe path.
const drafts=new Set();
for(let seed=0;seed<32;seed++){
  const indices=pairedRoster(seed);
  assert.equal(new Set(indices).size,10);
  assert(indices.every((hero,seat)=>hero%5===seat%5));
  drafts.add(indices.join(','));
  const roster=indices.map(i=>w.description.roster[i]);
  const human=seed%10,mask=1023^(1<<human);
  w.start(seed,['Blue','Red'].map(t=>new PlayerSeats(data,t,mask)),{roster,record:true});
  w.run(16);
  for(let i=0;i<10;i++){
    assert.equal(w.observe(i).tab[i].champion,roster[i]);
    assert.equal(w.submitted[i]>0,i!==human);
  }
  assert.deepEqual(w.tape().roster,roster);
}
assert.equal(drafts.size,32);
assert.deepEqual(pairedRoster(1234567),[5,1,7,8,4,0,6,2,3,9]);
w.start(1234567,null);
assert.deepEqual(w.roster,w.description.roster);
console.log('All 32 paired lineups, player masks and fixed fallback verified');
