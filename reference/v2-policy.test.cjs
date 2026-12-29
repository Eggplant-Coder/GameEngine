'use strict';
const test=require('node:test'), assert=require('node:assert/strict');
require('../play/data.js');
require('../play/runtime.js');
require('../client/core.js');
require('../client/roster.js');
require('../client/player-input.js');
const config=RiftContent, wasm=Buffer.from(RiftRuntime.wasm,'base64');
const {create}=require('../rule_based_ai/controller');
const {dist,blocked}=require('../rule_based_ai/shared');
// Use the original paired lineup for these scenarios. Other tests exercise swaps.
const fixture=new WasmRift(wasm).description.roster;
function run({seconds,seed,mask=1023,verify=false}){
  const sim=new WasmRift(wasm);
  const roster=pairedRoster(seed).map(i=>sim.description.roster[i]);
  sim.start(seed,['Blue','Red'].map(t=>create(config,t,mask,seed)),{record:true,roster});
  sim.run(Math.ceil(seconds*1000/config.tick_ms));
  if(verify){
    const tape=sim.tape(),other=new WasmRift(wasm);
    other.startReplay(tape);
    for(const cmd of tape.commands){
      other.run(cmd.submitted-other.tick);
      other.seq[cmd.seat]=cmd.seq-1;
      assert.equal(other.submit(cmd.seat,cmd.kind,cmd.tick),null);
    }
    other.run(sim.tick-other.tick);
    assert.equal(other.replayDigest(),tape.hash);
  }
  return {audit:{submitted:sim.submitted,admission:sim.rejected},hash:sim.hash()};
}
const setup=(seed=93,team='Blue')=>create(config,team,1023,seed);
const can={cast:[false,false,false,false],attack:true,learn:[false,false,false,false],locomotion:true};
function hero(champion,x=0,y=0,team='Blue'){
  const base=config.champions.find(c=>c.key===champion.toLowerCase());
  return {x,y,champion,role:PlayerSeats.roleOf(fixture.indexOf(champion)),kind:'Hero',team,max_hp:1000,hp:1000,armor:30,ad:85,radius:base.radius,range:base.range,
    moving:{x:0,y:0},attackable:team!=='Blue',shield:0,marked:0,mana:500,max_mana:500,level:7,items:[0,0,0,0,0,0],
    gold:0,rank:[3,1,2,1],can:{...can},itemReady:[],attackWait:0,charging:null};
}
function minion(x,y,hp=400,lane=1,team='Red'){
  return {kind:'Melee',team,x,y,hp,max_hp:465,armor:0,shield:0,radius:48,lane,range:110,moving:{x:0,y:0},attackable:team==='Red'};
}
function play(bot,me,others=[],t=130,shots=[]){
  assert.equal(bot.role,me.role);
  return bot.decide({me,units:[me,...others],tick:Math.ceil(t/.132)*4,projectiles:shots});
}
test('same seed repeats, both directions and recall timings vary, no shared team state',()=>{
  function style(n,side){
    const bot=setup(n,side).create('jungle','Vi');
    return [bot.direction,bot.buyAt];
  }
  for(const side of ['Blue','Red']){
    const styles=Array.from({length:32},(_,n)=>style(n,side));
    assert.deepEqual(styles,Array.from({length:32},(_,n)=>style(n,side)));
    assert.equal(new Set(styles.map(r=>r[0])).size,2);
    assert.ok(new Set(styles.map(r=>r[1])).size>5);
  }
  const a=setup(),b=setup();
  assert.notEqual(a.create('mid','Ahri').teamPlan,b.create('mid','Ahri').teamPlan);
  assert.equal(a.create('bot','Ashe').teamPlan,a.create('jungle','Vi').teamPlan);
});
test('one blocker stops charm, two stop binding, off-axis or behind does not count',()=>{
  const m=hero('Ahri'),target=hero('Lux',850,0,'Red');
  const line=[minion(200,0),minion(1050,0),minion(450,145),target];
  assert.equal(blocked(m,target,target,line,60,1),true);
  assert.equal(blocked(m,target,target,line,70,2),false);
  assert.equal(blocked(m,target,target,[...line,minion(550,0)],70,2),true);
});
test('do not cancel a basic attack or a recall',()=>{
  const bot=setup().create('mid','Lux'),m=hero('Lux');
  const target=hero('Ahri',400,0,'Red');
  m.can.cast=[true,true,true,true];
  m.windup=true;
  assert.deepEqual(play(bot,m,[target]),{op:'Hold'});
  m.windup=false;m.recalling=true;
  assert.deepEqual(play(bot,m,[target],131),{op:'Hold'});
});
test('take lethal last hit, leave it to the ADC when supporting',()=>{
  const m=hero('Ashe',4900,5300),s=hero('Leona',5030,5220);
  const creep=minion(5120,5140,36,2);
  const side=setup();
  assert.equal(play(side.create('bot','Ashe'),m,[s,creep]).op,'RightClick');
  assert.notEqual(play(side.create('support','Leona'),s,[m,creep]).op,'RightClick');
});
test('exit turret range when focused, even with minions',()=>{
  const bot=setup().create('mid','Ahri'),m=hero('Ahri',1200,-1000);
  const tower={kind:'Turret',x:1530,y:-1085,hp:2000,max_hp:5000,team:'Red',attackable:true,range:750,radius:88,lane:1};
  m.towerFocus=true;
  const act=play(bot,m,[tower,minion(1250,-1000,430,1,'Blue')]);
  assert.equal(act.op,'Move');assert.ok(dist({x:act.point[0],y:act.point[1]},tower)>950);
});
test('one choice per invitation, responses arrive on the following decision',()=>{
  const outcomes=new Set();
  for(let seed=0;seed<32;seed++){
    const side=setup(seed),mid=side.create('mid','Ahri'),jg=side.create('jungle','Vi');
    const m=hero('Ahri'),j=hero('Vi',1700,2270);
    const wave=[minion(400,-300),minion(510,-310),minion(530,-275)];
    play(mid,m,[j,...wave],287);
    const plan=mid.teamPlan,call=plan.call;
    assert.equal(call.key,'dragon');
    assert.equal(call.replies.mid,undefined);
    const choice=mid.choice.plan;
    outcomes.add(choice);
    play(jg,j,[m,...wave],287);
    assert.equal(call.promised.length,0);
    play(mid,m,[j,...wave],287.16);
    assert.equal(call.replies.mid.plan,choice);
    assert.equal(mid.choice.plan,choice);
    assert.equal(call.promised.length,choice==='stay'?0:1);
    if(choice==='stay'){
      assert.notEqual(mid.mode,'rotate-dragon');
      play(jg,j,[m,...wave],291);
      assert.equal(plan.call,null);
    }
  }
  assert.deepEqual(outcomes,new Set(['stay','push']));
});
test('a tower plate increases the chance of staying, even with the same seed',()=>{
  let take=0,plain=0;
  for(let n=0;n<80;n++){
    const m=hero('Ezreal',5800,3950),j=hero('MasterYi',2100,2700);
    const cover=[minion(6300,3200,440,2,'Blue'),minion(6100,3350,445,2,'Blue')];
    const tower={kind:'Turret',team:'Red',lane:2,x:6441,y:2920,range:750,radius:88.4,hp:4600,max_hp:5000,attackable:true};
    for(const visible of [false,true]){
      const adc=setup(n).create('bot','Ezreal');
      play(adc,m,visible?[j,tower,...cover]:[j],288);
      if(adc.response==='stay'){
        if(visible){
          take++;
          assert.ok(['siege','mark-tower'].includes(adc.mode));
        }else plain++;
      }
    }
  }
  assert.ok(take>plain+12&&plain>0&&take<80);
});
test('when enemy team has numbers, call is withdrawn and not spammed',()=>{
  const mid=setup().create('mid','Lux'),m=hero('Lux'),j=hero('MasterYi',2400,3120);
  const bot=hero('Ashe',4500,4500);
  play(mid,m,[j,bot],290);
  assert.ok(mid.teamPlan.call);
  const threats=['Leona','Ahri','Darius','Ezreal'].map((h,i)=>hero(h,2450+50*i,3000,'Red'));
  play(mid,m,[j,bot,...threats],299);
  assert.equal(mid.teamPlan.call,null);
  play(mid,m,[j,bot],300);
  assert.equal(mid.teamPlan.call,null);
});
test('oscillation against the red Nexus causes a lateral detour',()=>{
  const mid=setup(7250,'Red').create('mid','Ahri'),m=hero('Ahri',6280,-5810,'Red');
  m.attackable=false;
  m.moveGoal={x:4800,y:-4600};
  let moved=false;
  for(let i=0;i<22;i++){
    m.x=6280+12*(i%2);
    const action=play(mid,m,[],340+i*.132);
    if(mid.mode==='detour'){
      assert.equal(action.op,'Move');
      assert.ok(action.point[1]>m.y+300);
      moved=true;break;
    }
  }
  assert.ok(moved);
});
test('if two paths fail and no one is nearby, recall instead of circling',()=>{
  const bot=setup(7254,'Red').create('jungle','Vi'),m=hero('Vi',2912,2685,'Red');
  m.can.recall=true;
  m.attackable=false;
  let action;
  for(let i=0;i<66;i++){
    action=play(bot,m,[],375+i*.132);
    if(action.op==='Recall')break;
  }
  assert.equal(bot.mode,'unstick-recall');
  assert.equal(action.op,'Recall');
});
test('skip a camp if repeated attacks make no progress',()=>{
  const jungler=setup().create('jungle','Vi');
  const site=jungler.camps.find(s=>s.name==='raptors');
  jungler.site=site;
  const m=hero('Vi',site.pos.x,site.pos.y);
  const mob={...minion(m.x+100,m.y,1500),max_hp:1500,monster:'Raptor',kind:'Monster',team:'Neutral'};
  m.attackTarget=mob;
  for(let i=0;i<60&&jungler.site===site;i++)play(jungler,m,[mob],120+i*.132);
  assert.equal(jungler.mode,'leave-resetting-camp');
  assert.equal(jungler.site,null);
  assert.ok(site.next>200);
});
test('gank or roam terminates when a target loses vision',()=>{
  for(const role of ['mid','jungle']){
    const bot=setup().create(role,role==='mid'?'Ahri':'MasterYi'),m=hero(role==='mid'?'Ahri':'MasterYi');
    const ally=hero('Ashe',4500,5150);
    bot.mission={type:role==='mid'?'roam':'gank',lane:2,point:{x:4920,y:5200},seen:128,until:159,champion:'Ezreal',targetRole:'bot'};
    play(bot,m,[ally],130);
    assert.ok(bot.mission);
    play(bot,m,[ally],134);
    assert.equal(bot.mission,null);
  }
});
test('supervised seats never send an order to the human',()=>{
  const a=run({seconds:3,seed:11,mask:1023^(1<<6)});
  assert.equal(a.audit.submitted[6],0);
  assert.ok(a.audit.submitted.every((n,i)=>i===6||n>0));
});
test('Garen and Darius reserve R for targets inside execution range',()=>{
  for(const champ of ['Garen','Darius']){
    const bot=setup().create('top',champ),m=hero(champ,-5100,-5300);
    m.can.cast=[false,false,false,true];
    const enemy=hero(champ==='Garen'?'Darius':'Garen',-4840,-5300,'Red');
    assert.notEqual(play(bot,m,[enemy]).op,'R');
    enemy.hp=107;
    assert.equal(play(bot,m,[enemy],131).op,'R');
    if(champ==='Darius'){
      m.pose='Q';
      assert.notEqual(play(bot,m,[enemy],132).op,'R');
    }
  }
});
test('Leona needs follow-up, Morgana shields an endangered marksman',()=>{
  const m=hero('Leona',4900,5200),enemy=hero('Ezreal',5320,4970,'Red');
  m.can.cast=[false,false,true,false];
  assert.notEqual(play(setup().create('support','Leona'),m,[enemy]).op,'E');
  const adc=hero('Ashe',4810,5280);
  assert.equal(play(setup().create('support','Leona'),m,[enemy,adc]).op,'E');
  const morg=hero('Morgana',4900,5200);
  morg.can.cast=[false,false,true,false];adc.hp=370;
  assert.deepEqual(play(setup().create('support','Morgana'),morg,[enemy,adc]),{op:'E',point:[adc.x,adc.y]});
});
test('marksmen kite during recovery and Ezreal keeps a blink for turret aggro',()=>{
  const enemy=hero('Leona',5200,5080,'Red');
  for(const champ of ['Ashe','Ezreal']){
    const bot=setup().create('bot',champ),m=hero(champ,4850,5300);
    m.attackWait=19;m.can.attack=false;
    const act=play(bot,m,[enemy]);
    assert.equal(act.op,'Move');assert.equal(bot.mode,'kite');
    assert.ok(dist({x:act.point[0],y:act.point[1]},enemy)>dist(m,enemy));
    if(champ==='Ezreal'){
      m.towerFocus=true;m.can.cast=[false,false,true,false];
      assert.equal(play(bot,m,[enemy],131).op,'E');
    }
  }
});
test('jungler reserves smite, ally arriving does not create an extra action',()=>{
  for(const champion of ['MasterYi','Vi']){
    const bot=setup().create('jungle',champion),m=hero(champion,2400,2700);
    m.treats=14;m.can.smite=true;
    const dragon={...minion(2450,3010,580),max_hp:5100,monster:'Ocean',kind:'Monster',team:'Neutral'};
    const ally=hero('Lux',2240,2900);
    const action=play(bot,m,[dragon,ally],305);
    assert.deepEqual(action,{op:'D',point:[2450,3010]});
    assert.equal(bot.mode,'smite');
    dragon.hp=800;
    assert.notEqual(play(bot,m,[dragon,ally],305.2).op,'D');
    m.treats=15;
    assert.equal(play(bot,m,[dragon,ally],305.4).op,'D');
  }
});
test('a nearby player intercepts a super wave instead of crossing the map',()=>{
  const bot=setup().create('jungle','MasterYi'),m=hero('MasterYi',-3600,3800);
  const home={kind:'Nexus',team:'Blue',hp:5000,max_hp:5500,x:-5874,y:5765};
  const large={...minion(-3300,3250),kind:'Super'};
  const wave=[large,minion(-3200,3320),minion(-3240,3100)];
  const ally=hero('Ashe',6200,-3500);
  const act=play(bot,m,[home,ally,...wave],1200);
  assert.equal(bot.teamPlan.guard.role,'jungle');
  assert.equal(bot.teamPlan.guard.lane,1);
  assert.equal(bot.mode,'intercept');
  assert.equal(act.op,'RightClick');
  play(bot,m,[home,ally],1203);
  assert.ok(bot.teamPlan.guard);
  play(bot,m,[home,ally],1215);
  assert.equal(bot.teamPlan.guard,null);
});
test('emergency reinforcements are limited, selected once, and spare the finisher',()=>{
  const side=setup(),mid=side.create('mid','Ahri');
  const m=hero('Ahri',200,3200),sup=hero('Leona',1500,2900);
  m.can.recall=true;
  const home={kind:'Nexus',team:'Blue',hp:5400,max_hp:5500,x:-5874,y:5765};
  const theirBase={kind:'Nexus',team:'Red',hp:390,max_hp:5500,x:5818,y:-5810,attackable:true};
  const finisher=hero('Ashe',5400,-5230);
  const threats=['Vi','Darius','Lux'].map((name,i)=>hero(name,-5040+140*i,4850,'Red'));
  const others=[home,theirBase,finisher,sup,...threats];
  assert.equal(play(mid,m,others,1180).op,'Recall');
  const b=mid.teamPlan;
  assert.deepEqual(b.reinforcements,['mid','support']);
  const until=b.recallUntil;
  play(mid,m,others,1181);
  assert.equal(b.recallUntil,until);
  assert.notEqual(play(mid,m,others,1193).op,'Recall');
});
test('visible siege with an open inhibitor overrides objectives through a short vision gap',()=>{
  const m=hero('Ahri',-1500,-1500),jg=hero('Vi',2000,2600),sup=hero('Morgana',800,3100);
  const home={kind:'Nexus',team:'Blue',hp:5400,max_hp:5500,x:-5874,y:5765};
  const foes=['Ashe','Darius','Lux'].map((name,i)=>hero(name,-1200+140*i,1200,'Red'));
  const siege=[minion(-1400,1320),minion(-1330,1230),minion(-1410,1100),minion(-1610,1410)];
  const mid=setup().create('mid','Ahri');
  const base=[home,jg,sup];
  const towers=[0,1].map(i=>({kind:'Turret',lane:null,team:'Blue',x:-5500+i*200,y:5100+i*180,hp:800}));
  play(mid,m,[...base,...towers],700);
  assert.equal(mid.teamPlan.call.key,'dragon');
  // Both Nexus turrets are still intact as the push passes the river.
  play(mid,m,[...base,...towers,...foes,...siege],701);
  assert.equal(mid.teamPlan.call,null);
  assert.equal(mid.teamPlan.alarm.lane,1);
  assert.equal(mid.teamPlan.reinforcements.length,2);
  play(mid,m,base,706);
  assert.ok(mid.teamPlan.crisis);
  assert.equal(mid.teamPlan.call,null);
  play(mid,m,base,714);
  assert.equal(mid.teamPlan.alarm,null);
});
test('avoid a long roam for a retiring enemy or just before dragon',()=>{
  const p=setup().create('mid','Lux'),m=hero('Lux');
  const enemy=hero('Ezreal',4910,5000,'Red');
  const opt={point:enemy,champion:enemy.champion,targetRole:enemy.role};
  const b=p.teamPlan;
  b.enemies=[enemy];
  const c={m,b,now:235};
  assert.equal(p.roamWindow(c,opt),true);
  enemy.hp=140;
  assert.equal(p.roamWindow(c,opt),false);
  enemy.hp=860;c.now=270;
  assert.equal(p.roamWindow(c,opt),false);
  assert.equal(p.roamWindow(c,{...opt,river:true}),true);
});
test('an exposed Nexus takes priority over a shopping reset',()=>{
  const bot=setup().create('bot','Ashe'),m=hero('Ashe',5580,-5550);
  const nexus={kind:'Nexus',team:'Red',x:5818,y:-5810,lane:null,attackable:true,hp:580,max_hp:5500,range:0,radius:304};
  m.gold=2600;m.items=[1055,0,0,0,0,0];m.can.recall=true;
  const act=play(bot,m,[nexus,minion(5700,-5630,440,1,'Blue')],1220);
  assert.deepEqual(act,{op:'RightClick',point:[5818,-5810]});
  assert.equal(bot.mode,'siege');
});
test('worker with a human seat uses the same seed and decisions as the headless adapter',()=>{
  const vm=require('node:vm');
  const messages=[];
  const env={performance,TextDecoder,TextEncoder,setTimeout,clearTimeout,postMessage:m=>messages.push(m)};
  env.self=env;
  const worker=vm.createContext(env);
  vm.runInContext(RiftRuntime.worker,worker);
  const send=data=>worker.onmessage({data});
  send({op:'init',wasm,data:config});
  assert.equal(messages.pop().type,'ready');
  for(const seed of [7250,7249]){
    send({op:'start',seed,lineup:pairedRoster(seed).map(i=>{
      const description=vm.runInContext('game.description',worker);
      return description.champions.indexOf(description.roster[i]);
    }),seat:3,paused:true});
    const frame=messages.pop();
    assert.equal(frame.type,'frame');
    assert.equal(frame.controlled,1023^(1<<3));
    const reference=run({seed,seconds:10,mask:frame.controlled});
    vm.runInContext('game.run('+Math.ceil(10000/config.tick_ms)+')',worker);
    send({op:'hash'});
    assert.equal(messages.pop().hash,reference.hash);
  }
});
test('anti-engage responders act before an allied marksman is stunned',()=>{
  const sup=setup().create('support','Morgana'),adc=setup().create('bot','Ezreal');
  const m=hero('Morgana',4760,5360),e=hero('Ezreal',4950,5230);
  m.can.cast=[true,true,true,false];
  e.can.cast=[true,true,true,false];
  const threat=hero('Leona',5190,5080,'Red');
  assert.deepEqual(play(sup,m,[e,threat]),{op:'E',point:[e.x,e.y]});
  assert.equal(sup.mode,'pre-shield');
  const kite=play(adc,e,[m,threat]);
  assert.equal(kite.op,'E');
  assert.equal(adc.mode,'kite-blink');
  assert.ok(dist(threat,{x:kite.point[0],y:kite.point[1]})>550);
});
test('new bot builds reserve repeated recipe parts and respect a full bag',()=>{
  const adc=setup().create('bot','Ezreal'),m=hero('Ezreal');
  m.items=[1055,1001,1042,1042,0,0];
  const cost=id=>config.items.find(i=>i.id===id).cost;
  m.gold=cost(3006)-cost(1001)-2*cost(1042);
  assert.equal(adc.shop(m).item,3006);
  m.items[3]=0;
  assert.notEqual(adc.shop(m)?.item,3006);
  m.items=[1055,3006,3078,6672,3036,3072];
  assert.equal(adc.shop(m),null);
  const mid=setup().create('support','Morgana'),u=hero('Morgana');
  u.items=[1056,3158,0,0,0,0];u.gold=cost(3190);
  assert.equal(mid.shop(u).item,3190);
});
test('four tick schedule, deterministic simulation and playback',()=>{
  const a=run({seconds:90,seed:9,verify:true}),b=run({seconds:90,seed:9});
  assert.equal(a.hash,b.hash);
  assert.deepEqual(a.audit.admission,{});
  assert.ok(a.audit.submitted.every(n=>n>0));
});
