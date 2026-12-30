'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict');
const fs=require('node:fs'),vm=require('node:vm');
require('../play/runtime.js');
require('../play/data.js');
require('../client/roster.js');
require('../client/core.js');
require('../client/player-input.js');
const bots=require('../rule_based_ai/controller');
const run=require('./v2-parity.cjs'),gold=require('./v2-golden.json');
const wasm=Buffer.from(RiftRuntime.wasm,'base64');
const create=(team,mask,seed)=>bots.create(RiftContent,team,mask,seed);
const roleNames=['bot','top','jungle','mid','support'];
test('role belongs to the seat, strategy to the champion and board to one team in one match',()=>{
  const sim=new WasmRift(wasm);
  sim.start(1,null);
  const side=create('Blue',31,0),other=create('Blue',31,0),red=create('Red',992,0);
  const f=sim.team('Blue');
  // Deliberately put two copies of the same champion in different roles.
  f.shared.units.find(u=>u.seat===4&&u.champion).champion='Ahri';
  // Skip shopping / skill points so the controller evaluates its team board.
  const enemy=sim.team('Red');
  for(const frame of [f,enemy])for(const actor of frame.actors.filter(Boolean)){
    actor.actions.shop=false;
    actor.actions.learn.fill(false);
  }
  side.update(f);other.update(f);red.update(enemy);
  const mid=side.players.get(3),sup=side.players.get(4);
  assert.equal(sup.role,'support');
  assert.equal(sup.lane,2);
  assert.equal(mid.lane,1);
  assert.equal(mid.strategy,bots.strategies.Ahri);
  assert.equal(mid.strategy,sup.strategy);
  assert.equal(mid.teamPlan,sup.teamPlan);
  assert.equal(mid.teamPlan.seed,0);
  assert.notEqual(mid.teamPlan,other.players.get(3).teamPlan);
  assert.notEqual(mid.teamPlan,red.players.get(8).teamPlan);
  for(const team of [side,red])for(const [seat,p] of team.players){
    assert.equal(p.role,roleNames[seat%5]);
    assert.equal(p.teamPlan.byRole[p.role].role,p.role);
    assert.ok(!('seat' in p.teamPlan.byRole[p.role]));
  }
  side.mask^=1<<4;
  assert.ok(!side.update(f).some(a=>a.seat===4));
  assert.ok(!side.players.has(4));
  assert.throws(()=>bots.factory(RiftContent,'Blue',1)('top','missing'),/missing/);
});
test('each active champion can play each seat with the seat-specific starter',()=>{
  const sim=new WasmRift(wasm);sim.start(42,null);
  for(const champion of sim.description.champions){
    const side=create('Blue',31,42),frame=sim.team('Blue');
    for(const u of frame.shared.units)if(u.champion)u.champion=champion;
    side.update(frame);
    for(const p of side.players.values()){
      assert.equal(p.strategy,bots.strategies[champion]);
      const first=p.shop({items:Array(6).fill(0),gold:500,treats:0,champion});
      assert.equal(first.item===1103,p.role==='jungle',champion+' '+p.role);
    }
  }
});
test('real swapped roster keeps lane, jungle starter and strategy independent',()=>{
  const sim=new WasmRift(wasm);
  const roster=sim.description.roster.slice();
  [roster[3],roster[4]]=['Leona','Ahri'];
  [roster[6],roster[7]]=['Vi','Darius'];
  const sides=['Blue','Red'].map(t=>create(t,1023,13));
  sim.start(13,sides,{record:true,roster});
  sim.run(3650);
  assert.deepEqual(sim.rejected,{});
  for(const [seat,role,lane] of [[3,'mid',1],[4,'support',2],[6,'top',0],[7,'jungle',1]]){
    const player=sides[seat<5?0:1].players.get(seat);
    assert.equal(player.role,role);
    assert.equal(player.lane,lane);
    assert.equal(player.strategy,bots.strategies[roster[seat]]);
    assert.ok(sim.submitted[seat]>1);
    assert.equal(sim.observe(seat,Number.MAX_SAFE_INTEGER).me.items.includes(1103),role==='jungle');
  }
});
for(const expected of gold.results){
  // Frozen trajectories apply only to the game rules used to record them.
  const skip=require('../play/version.json').rules_fingerprint!==gold.rules?'different rules':
    expected.winner && process.env.V2_FULL_MATCH!=='1'?'V2_FULL_MATCH=1 for full match':false;
  test('original V2 input, observations and replay at seed '+expected.seed,{skip},()=>{
    const got=run(new WasmRift(wasm),expected.seed,expected.mask,expected.limit,create);
    assert.deepEqual(got,expected);
  });
}
test('standalone Worker uses V2, transfers control and bypasses bots during practice and replay',()=>{
  const posts=[],ctx=vm.createContext({performance,TextEncoder,TextDecoder,setTimeout,clearTimeout,
    postMessage:m=>posts.push(m)});
  ctx.self=ctx;
  const evaluate=s=>vm.runInContext(s,ctx);
  evaluate(RiftRuntime.worker);
  const send=data=>{ctx.onmessage({data});const m=posts.at(-1);assert.notEqual(m.type,'fault',m.stack);return m};
  send({op:'init',data:RiftContent,wasm});
  const options={op:'start',seed:0,seat:1,paused:true};
  send(options);
  evaluate('game.run(4);publish()');
  assert.equal(evaluate('game.control[0].players.get(2).teamPlan.seed'),0);
  assert.equal(evaluate('game.control[0].players.has(1)'),false);
  assert.equal(posts.at(-1).plan.direction,evaluate('game.control[0].players.get(2).direction'));
  assert.equal(send({op:'seat',seat:7,take:true}).plan,null);
  evaluate('game.run(4);publish()');
  assert.equal(evaluate('game.control[1].players.has(7)'),false);
  assert.equal(evaluate('game.control[0].players.has(1)'),true);
  assert.equal(posts.at(-1).plan,null);
  const tape=evaluate('game.tape()');
  for(const mode of [{tape},{practice:true},{scenario:'Teamfight'}]){
    assert.equal(send({...options,...mode}).plan,null);
    assert.equal(evaluate('game.control'),null);
    const before=posts.length;
    send({op:'speed',value:4});
    assert.equal(evaluate('speed'),mode.tape?4:1);
    assert.equal(posts.length,before,'speed changes must not emit a tape download');
  }
});

test('native foreground routes V2 inputs, drops stale replies and only shows the viewed team',()=>{
  const sent=[],frames=[];
  let worker,source;
  const vmMain=vm.createContext({
    location:{hash:'#'+'0'.repeat(48)},RiftRuntime,playerConfig:()=>RiftContent,
    Blob:class {constructor(parts){source=parts.join('')}},
    URL:{createObjectURL:()=>'',revokeObjectURL:()=>{}},
    WebSocket:class {readyState=1;send(msg){sent.push(JSON.parse(msg))}},
    Worker:class {
      constructor(){
        worker=this;
        this.ctx=vm.createContext({TextEncoder,TextDecoder,postMessage:data=>this.onmessage({data})});
        this.ctx.self=this.ctx;
        vm.runInContext(source,this.ctx);
      }
      postMessage(data){this.ctx.onmessage({data})}
    },
  });
  vm.runInContext(fs.readFileSync(require.resolve('../client/live.js'),'utf8'),vmMain);
  const ws=vmMain.connectRift({event:m=>frames.push(m),error:e=>{throw e},
    query:new URLSearchParams({live:'play',port:9011,seat:3,seed:0})});
  ws.onopen();
  assert.deepEqual(sent.shift(),{op:'start',seat:3,mask:1015,period:4});
  const sim=new WasmRift(wasm);
  sim.start(0,null);
  const receive=m=>ws.onmessage({data:JSON.stringify(m)});
  const picture=(seat,generation)=>receive({type:'frame',frame:{seat},generation});
  function control(seat,generation){
    const mask=1023^(1<<seat);
    receive({type:'control',mask,generation,groups:['Blue','Red'].map(t=>sim.team(t,mask))});
  }
  picture(3,1);control(3,1);picture(3,1);
  const orders=sent.shift();
  assert.deepEqual(Object.keys(orders).sort(),['generation','inputs','op']);
  assert.equal(orders.inputs.length,9);
  assert.ok(orders.inputs.every(i=>i.seat!==3));
  assert.equal(vm.runInContext('adapters[0].players.get(2).teamPlan.seed',worker.ctx),0);
  assert.equal(frames.at(-1).plan.direction,vm.runInContext('adapters[0].players.get(2).direction',worker.ctx));
  picture(7,2);
  assert.equal(frames.at(-1).plan,null);
  worker.onmessage({data:{generation:1,view:3,inputs:orders.inputs,plan:{key:'dragon'}}});
  control(3,1);
  assert.equal(sent.length,0);
  control(7,2);picture(7,2);
  assert.equal(frames.at(-1).plan,null);
  assert.equal(sent.length,1);
  assert.ok(sent[0].inputs.every(i=>i.seat!==7));
});
