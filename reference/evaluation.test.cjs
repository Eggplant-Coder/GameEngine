'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict');
const {hero,enemy,minion,turn,create,world,config}=require('./bot-fixtures.cjs');
const {dist}=require('../rule_based_ai/shared');
const spot=a=>({x:a.point[0],y:a.point[1]});
const evaluation=()=>require('../rule_based_ai/evaluation');
function redHero(name,role,x,y,level,hp=100){
  const m=hero(name,role,x,y,level,hp,'Red');m.attackable=false;return m;
}
function blue(...args){const h=hero(...args);h.attackable=true;return h}
test('3510402581 tick 34152: full-health defender does not re-enter alone against three enemies',()=>{
  const m=redHero('Garen','top',4689,-5919,8);
  Object.assign(m,{hp:1509,max_hp:1566,ms:405,empowered:true});
  const enemies=[blue('Ashe','bot',4316,-5909,10,33),blue('Ahri','mid',4335,-5842,10,39),
    blue('Morgana','support',4175,-5778,8,85)];
  const bot=create(m),ez=redHero('Ezreal','bot',6083,-6694,10);
  const action=turn(bot,m,[...enemies,ez],34152);
  assert.equal(action.op,'Move');
  assert.ok(dist(spot(action),enemies[0])>dist(m,enemies[0]));
  assert.equal(bot.evaluation.canEngage,false);
  assert.equal(bot.evaluation.allies,0);
  assert.ok(bot.evaluation.reasons.includes('OUTNUMBERED'));
});
test('33964: a defend mission cannot force a bad chase even if the victim is low',()=>{
  const m=redHero('Garen','top',5358,-6261,8),bot=create(m);
  const victims=[blue('Ashe','bot',4449,-5793,10,26),blue('Ahri','mid',4489,-5732,10)];
  bot.setMission=()=>({type:'defend',point:victims[0]});
  const a=turn(bot,m,victims,33964);
  assert.ok(a.op==='Stop'||a.op==='Hold'||a.op==='Move'&&dist(spot(a),victims[0])>dist(m,victims[0]),JSON.stringify(a));
  assert.equal(bot.evaluation.canEngage,false);
});
test('based on 3510402581 from tick 31732: Vi avoids R against two defenders and late backup',()=>{
  const m=redHero('Vi','jungle',3263,-5167,9),bot=create(m);
  const foes=[blue('Darius','top',3960,-5167,11,29),blue('Morgana','support',4080,-5130,8,65),
    blue('Ahri','mid',4100,-5210,10,47)];
  m.can.cast=[true,false,true,true];bot.setMission=()=>({type:'defend',point:foes[0]});
  const a=turn(bot,m,[...foes,redHero('Lux','mid',1790,-4970,11)],31732);
  assert.ok(!['R','Q','RightClick'].includes(a.op),JSON.stringify(a));
  assert.equal(bot.evaluation.canEngage,false);
});
test('3510402581 tick 38440: Leona drops the existing minion chase when four heroes arrive',()=>{
  const m=redHero('Leona','support',922,-6175,9),bot=create(m);
  const wave=minion(398,-6214,360,'Blue',0);wave.attackable=true;m.attackTarget=wave;
  const foes=[blue('MasterYi','jungle',407,-6175,12),blue('Darius','top',225,-6175,11),
    blue('Ahri','mid',-119,-6175,10,89),blue('Ashe','bot',-362,-6175,11)];
  const a=turn(bot,m,[...foes,wave],38440);
  assert.equal(a.op,'Move');
  assert.ok(dist(spot(a),foes[0])>dist(m,foes[0]));
});
test('3510402581 tick 39584: escort clears tower aggro radius instead of idling with Q/W/R ready',()=>{
  const m=hero('Morgana','support',5145,-5950,9),bot=create(m);
  const tower={kind:'Turret',team:'Red',x:5627,y:-5187,range:750,radius:88.4,hp:2977,max_hp:3500,attackable:true,lane:0};
  const others=[tower,hero('Ashe','bot',5070,-5880,12,66),enemy('Leona','support',5310,-5863,9),
    enemy('Vi','jungle',5500,-5632,10,84),...[-90,-10,70,150].map(x=>minion(5650+x,-5300,310,'Blue',0))];
  m.can.cast=[true,true,false,true];
  const act=turn(bot,m,others,39584);
  assert.equal(act.op,'Move');
  assert.ok(dist(spot(act),tower)>tower.range+tower.radius+m.radius);
});
test('safe reaction does not require permission to dive, and passive escort leaves last hits to ADC',()=>{
  const m=hero('Morgana','support',-200,200),bot=create(m),adc=hero('Ashe','bot',-130,150,9,45);
  const threat=enemy('Leona','support',90,60,11);
  m.can.cast=[true,false,false,false];
  assert.equal(turn(bot,m,[adc,threat]).op,'Q');
  m.can.cast.fill(false);
  assert.equal(turn(bot,m,[adc,threat],3812).op,'RightClick');
  assert.notEqual(turn(bot,m,[adc,minion(20,90,3)],3820).op,'RightClick');
});
test('visible level and stats cross the JS boundary, private commands, IDs and cooldowns do not',()=>{
  const w=world();w.start(12,null,{practice:true});
  for(const [seat,x] of [[0,0],[5,250]])w.check({op:'practice',route:w.route,seat,action:{Teleport:{x,y:0}}});
  w.check({op:'practice',route:w.route,seat:5,action:'LevelUp'});
  let seen;
  const adapter=new PlayerSeats(config,'Blue',1,()=>({decide:obs=>{seen=obs;return {op:'Hold'}}}));
  adapter.update(w.team('Blue',1));
  const u=seen.units.find(v=>v.champion==='Ezreal');
  assert.equal(u.level,2);
  assert.ok(u.attackSpeed>0&&u.mr>0&&u.ms>0);
  assert.equal(u.items.length,6);
  for(const k of ['seat','id','generation','rank','ready','can','target','order','cast_pose'])assert.ok(!(k in u),k);
  w.check({op:'practice',route:w.route,seat:5,action:{Teleport:{x:4900,y:-5200}}});
  adapter.update(w.team('Blue',1));
  assert.ok(!seen.units.some(v=>v.champion==='Ezreal'));
});
test('P3.4 3510402581 ticks 33200/33204: retreat clears both inhibitor towers without reversing',()=>{
  const towers=[[-3774,3729],[-2377,2613]].map(([x,y])=>({
    x,y,kind:'Turret',range:750,radius:88.4,hp:3500,max_hp:3500,team:'Blue',attackable:true
  }));
  for(const [x,y] of [[-2776,3427],[-2826,3436]]){
    const m=redHero('Garen','top',x,y,10,10),bot=create(m);
    m.can.recall=true;bot.recover=true;
    const action=turn(bot,m,towers,33200);
    assert.equal(action.op,'Move');
    const goal=spot(action);
    for(const t of towers){
      assert.ok(dist(goal,t)>dist(m,t)+200,'a safe goal must clear both towers');
      assert.ok((goal.x-x)*(x-t.x)+(goal.y-y)*(y-t.y)>0,'first step must not approach either tower');
    }
    Object.assign(m,goal);
    assert.equal(turn(bot,m,towers,33248).op,'Recall');
  }
});
test('7250: a distant threat at the edge of sight must not keep reversing a safe escort',()=>{
  const m=hero('Blitzcrank','support',3689,5888,1),bot=create(m,7250);
  const adc=hero('Ashe','bot',3867,6077,1);
  const ez=enemy('Ezreal','bot',5116,5118,1);
  const morg=enemy('Morgana','support',5110,4962,1);
  // Both enemies can be seen by the carry. Only Ezreal is inside our
  // 1650-unit local search. Walking to the screen still leaves >1200.
  const a=turn(bot,m,[adc,ez,morg],2560);
  assert.equal(a.op,'Move');
  assert.ok(dist(spot(a),adc)<400,JSON.stringify(a));
  assert.ok(dist(spot(a),ez)>1200);
  Object.assign(m,{x:3647,y:5899});
  const b=turn(bot,m,[adc,ez,morg],2564);
  assert.equal(b.op,'Move');
  assert.ok(dist(spot(a),spot(b))<75);
});
test('3510402581: a support does not keep walking through a stationary allied carry',()=>{
  const m=redHero('Blitzcrank','support',4541,-4446,8),bot=create(m);
  const carry=redHero('Ezreal','bot',4468,-4402,10);
  m.moveGoal={x:4335,y:-4326};
  const a=turn(bot,m,[carry],38604);
  assert.ok(a.op==='Stop'||a.op==='Move'&&
    (spot(a).x-m.x)*(carry.x-m.x)+(spot(a).y-m.y)*(carry.y-m.y)<=0,JSON.stringify(a));
});
test('7250 tick 33224: coincident heroes do not keep retrying a zero-length direction',()=>{
  const m=hero('Lux','mid',-4433.99,-4076.99,9,40),bot=create(m,7250);
  const other=enemy('Amumu','jungle',m.x,m.y,10);
  const c={m,now:1096,enemy:other,units:[m,other],threat:0,hp:.4};
  m.can.cast=[true,true,true,false];
  bot.lastDamage=c.now;
  for(const a of [bot.disengage(c),bot.protect(c),bot.spell(c,'Q',{x:m.x,y:m.y})]){
    assert.ok(dist(spot(a),m)>1,JSON.stringify(a));
  }
  assert.deepEqual(spot(bot.spell(c,'E',m)),{x:m.x,y:m.y},'ground recast must not move');
});
test('arrival weight and risk use the proposed contact location',()=>{
  const {supportWeight,power}=evaluation();
  const h=hero('Garen','top',0,0,8),p={x:500,y:0};
  assert.ok(power({...h,level:11})>power(h));
  assert.ok(power({...h,shield:360})>power(h));
  assert.ok(supportWeight(h,p)>supportWeight(h,{x:1100,y:0}));
  assert.equal(supportWeight(h,{x:2300,y:0}),0);
  assert.equal(supportWeight({...h,stunned:true},p),0);
  assert.ok(supportWeight({...h,moving:{x:-7,y:0}},p)<supportWeight(h,p));
});
test('hysteresis retains a safe commitment, disengages immediately when outnumbered',()=>{
  const {evaluate}=evaluation();
  const m=hero('Garen','top',0,0,9),e=enemy('Darius','top',260,0,9);
  const b={friends:[m],enemies:[e],risky:()=>false};
  const context={m,enemy:e,b,now:10};
  const first=evaluate(context);
  assert.ok(!first.canEngage);
  b.friends.push(hero('Lux','mid',0,0,10));
  const strong=evaluate(context);
  assert.ok(strong.canEngage);
  b.friends.pop();context.now+=.132;
  assert.ok(evaluate(context,strong).canEngage);
  b.enemies.push(enemy('Ashe','bot',390,0,12),enemy('Vi','jungle',350,50,11));
  const lost=evaluate(context,strong);
  assert.equal(lost.canEngage,false);
  assert.ok(lost.shouldRetreat);
});
