'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict');
const {hero,enemy,minion,turn,create,world,config,bots}=require('./bot-fixtures.cjs');
require('../client/roster');
const {dist}=require('../rule_based_ai/shared');
const aim=a=>({x:a.point[0],y:a.point[1]});

test('every live champion has a working build, skill order and matching player strategy',()=>{
  const w=world();
  assert.deepEqual(Object.keys(bots.strategies).sort(),w.description.champions.slice().sort());
  for(const [role,keys] of RiftDraft.pools.entries()){
    for(const key of keys){
      const name=w.description.champions.find(s=>s.toLowerCase()===key);
      const bot=bots.factory(config,'Blue',77)(PlayerSeats.roles[role],name);
      assert.equal(bot.strategy.learn.split('').sort().join(''),'EQW');
      assert.equal(bot.strategy.focus?.split('').sort().join('')??'EQW','EQW');
      assert.equal(new Set(bot.strategy.build).size,6);
      for(const id of bot.strategy.build)assert.ok(config.items.some(it=>it.id===id));
      const starter=bot.shop({champion:name,items:[0,0,0,0,0,0],gold:500,treats:0});
      assert.equal(starter.item===1103,PlayerSeats.roles[role]==='jungle');
    }
  }
});

test('Nasus reserves Q for a last hit, prefers the siege creep, then actually attacks',()=>{
  const m=hero('Nasus','top',0,0),bot=create(m);
  m.can.cast[0]=true;
  m.stacks=305;
  const wave=[minion(165,-40,44,'Red',0),minion(220,25,340,'Red',0,'Siege')];
  const prep=turn(bot,m,wave);
  assert.equal(prep.op,'Q');
  m.attackBuff='Q';m.can.cast[0]=false;
  assert.deepEqual(turn(bot,m,wave,3804),{op:'RightClick',point:[220,25]});
  m.attackBuff=null;m.can.cast[0]=true;m.stacks=0;
  assert.notEqual(turn(bot,m,[minion(160,0,400,'Red',0)],3808).op,'Q');
});
test('Nasus slows an approaching diver while backing away and uses R in melee',()=>{
  const m=hero('Nasus','top',0,0,10,60),bot=create(m);
  m.can.cast[3]=true;
  const tank=enemy('Darius','top',170,0,9);
  assert.equal(turn(bot,m,[tank,hero('Lux','mid',25,10)]).op,'R');
  m.can.cast=[false,true,false,false];m.hp=m.max_hp*.16;
  assert.equal(turn(bot,m,[tank],3812).op,'W');
});
test('Amumu toggles W from the observed zone, covers multiple heroes with R, never hooks through a minion',()=>{
  const m=hero('Amumu','jungle',0,0),bot=create(m),victim=enemy('Ashe','bot',200,0);
  m.can.cast[1]=true;
  assert.equal(turn(bot,m,[victim]).op,'W');
  m.aura=true;
  assert.notEqual(turn(bot,m,[victim],3804).op,'W');
  assert.equal(turn(bot,m,[],3840).op,'W');
  m.aura=false;m.can.cast=[false,false,false,true];
  assert.equal(turn(bot,m,[victim,enemy('Morgana','support',300,-50),hero('Ahri','mid',0,80)],3852).op,'R');
  m.can.cast=[true,false,false,false];victim.x=740;
  const team=[victim,hero('Lux','mid',470,0),hero('Ashe','bot',500,50)];
  assert.notEqual(turn(bot,m,[...team,minion(340,0)],3864).op,'Q');
  assert.equal(turn(bot,m,team,3872).op,'Q');
});
test('Kassadin keeps the next R cost available, uses the last mana to escape',()=>{
  const m=hero('Kassadin','mid',0,0),bot=create(m),target=enemy('Ahri','mid',485,0,8,65);
  const group=[target,hero('Garen','top',360,-100),hero('Ashe','bot',210,-20)];
  m.can.cast[3]=true;m.mana=320;m.stacks=3;
  assert.notEqual(turn(bot,m,group).op,'R');
  m.mana=900;m.stacks=1;
  const blink=turn(bot,m,group,3808);
  assert.equal(blink.op,'R');
  assert.ok(dist(m,aim(blink))<=500);
  m.hp=m.max_hp*.19;m.stacks=3;m.mana=320;
  const retreat=turn(bot,m,[target],3820);
  assert.equal(retreat.op,'R');
  assert.ok(dist(aim(retreat),target)>dist(m,target));
});
test('Blitzcrank checks first contact, refuses solo pulls, and uses E before the attack',()=>{
  const m=hero('Blitzcrank','support',0,0),bot=create(m),u=enemy('Ezreal','bot',870,0);
  m.can.cast[0]=true;
  assert.notEqual(turn(bot,m,[u]).op,'Q');
  const adc=hero('Ashe','bot',280,40);
  assert.notEqual(turn(bot,m,[adc,u,minion(480,20)],3812).op,'Q');
  assert.equal(turn(bot,m,[adc,u],3824).op,'Q');
  u.x=140;m.can.cast=[false,false,true,false];
  assert.equal(turn(bot,m,[adc,u],3836).op,'E');
  m.attackBuff='E';m.can.cast[2]=false;
  assert.equal(turn(bot,m,[adc,u],3840).op,'RightClick');
});
test('Veigar leads Q through a pair of low minions, centers W on CC, places E on the edge and finishes with R',()=>{
  const m=hero('Veigar','mid',0,0),bot=create(m);
  m.can.cast[0]=true;
  const q=turn(bot,m,[minion(230,10,30),minion(530,0,50),minion(300,400,35)]);
  assert.equal(q.op,'Q');assert.ok(Math.abs(q.point[1])<20);
  const target=enemy('Darius','top',540,0);
  m.can.cast=[false,false,true,false];
  const e=turn(bot,m,[target],3812);
  assert.equal(e.op,'E');
  const d=dist(aim(e),target);
  assert.ok(d>290&&d<411);
  target.immobile=true;m.can.cast=[false,true,false,false];
  assert.equal(turn(bot,m,[target],3824).op,'W');
  m.can.cast=[false,false,false,true];target.hp=100;
  assert.equal(turn(bot,m,[target],3836).op,'R');
});
test('three enemies veto unsafe dashes, including when the primary target is almost dead',()=>{
  for(const [name,role] of [['Amumu','jungle'],['Kassadin','mid'],['Vi','jungle'],['Leona','support'],['MasterYi','jungle']]){
    const m=hero(name,role,0,0,8);m.can.cast=[true,false,true,true];
    const enemies=[enemy('Ezreal','bot',490,0,10,14),enemy('Darius','top',580,50,11),enemy('Lux','mid',640,50,11)];
    const b=create(m);
    const a=turn(b,m,enemies);
    assert.equal(b.evaluation.canEngage,false);
    if(['E','Q','R'].includes(a.op))assert.ok(dist(aim(a),enemies[0])>=dist(m,enemies[0]),name);
    assert.notEqual(a.op,'RightClick',name);
  }
});
