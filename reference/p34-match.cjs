// Two deterministic 5v5 matchups, then swap teams. Single, serial Worlds.
// Uses the bundled policy and WASM. Audit every tape with the published native host.
'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path');
const {execFileSync}=require('node:child_process');
require('../play/runtime.js');
require('../play/data.js');
require('../play/controller.js');
require('../client/roster.js');
require('../client/core.js');
require('../client/player-input.js');
const root=path.resolve(__dirname,'..');
const wasm=Buffer.from(RiftRuntime.wasm,'base64');
const exe=path.join(root,'play',process.platform==='win32'?'sim-host.exe':'sim-host');
const lineups=[
  ['Ashe','Nasus','Amumu','Kassadin','Leona','Ezreal','Garen','Vi','Veigar','Blitzcrank'],
  ['Ezreal','Darius','MasterYi','Lux','Morgana','Ashe','Nasus','Amumu','Ahri','Blitzcrank']
];
function game(seed,roster){
  const w=new WasmRift(wasm);
  const stats=roster.map((name,i)=>{
    assert.ok(RiftDraft.pools[i%5].includes(name.toLowerCase()));
    return {name,casts:{},released:{},failed:{},longestWalk:0,at:0,orders:0};
  });
  const prev=[];
  const count=(obj,key)=>obj[key]=(obj[key]??0)+1;
  const sides=['Blue','Red'].map(team=>{
    const side=RiftBots.create(RiftContent,team,1023,seed);
    const update=side.update.bind(side);
    side.update=frame=>{
      const inputs=update(frame);
      for(const {seat,kind} of inputs){
        if(kind.Cast)count(stats[seat].casts,kind.Cast.slot);
        stats[seat].orders++;
      }
      for(const [seat,p] of side.players){
        const a=frame.actors[seat],row=stats[seat];
        if(a.order.Move&&a.actions.locomotion&&a.recall_until<=w.tick&&!a.casting&&
           Math.hypot(a.order.Move.x-a.pos.x,a.order.Move.y-a.pos.y)>85){
          const anchor=prev[seat];
          if(!anchor||Math.hypot(anchor.x-a.pos.x,anchor.y-a.pos.y)>55)prev[seat]={...a.pos,t:w.tick};
          else if(w.tick-anchor.t>row.longestWalk){
            row.longestWalk=w.tick-anchor.t;row.at=anchor.t;row.mode=p.mode;
          }
        }else prev[seat]=null;
      }
      return inputs;
    };
    return side;
  });
  w.start(seed,sides,{roster,record:true});
  while(!w.terminal){
    w.run(90);
    for(const seat of [0,5]){
      const f=w.delta(seat);
      assert.equal(f.dropped,0);
      for(const e of f.events){
        const i=e.source?.slot;
        if(!(i>=seat&&i<seat+5))continue;
        const row=stats[i];
        if(e.kind.Release)count(row.released,e.kind.Release);
        if(e.kind.Rejected)count(row.failed,e.kind.Rejected);
      }
    }
  }
  assert.ok(w.winner,'match timed out');
  assert.deepEqual(w.rejected,{});
  for(const [i,s] of stats.entries()){
    const a=w.observe(i,Number.MAX_SAFE_INTEGER).me;
    Object.assign(s,{level:a.level,kda:[a.kills,a.deaths,a.assists],cs:a.cs,stacks:a.stacks,items:a.items,rank:a.rank});
    assert.ok(s.orders>0&&a.level>=2&&Object.keys(s.casts).length>0,s.name);
    // A legal receipt is not proof of timely execution. Catch the repeated
    // same-position cast failure even if the world could still finish.
    assert.equal(s.failed.InvalidPoint??0,0,seed+' '+s.name+' invalid aim');
  }
  const tape=w.tape();
  const dir=fs.mkdtempSync(path.join(root,'tmp','match-'));
  const file=path.join(dir,'game.rift');
  try{
    fs.writeFileSync(file,JSON.stringify(tape));
    const native=JSON.parse(execFileSync(exe,['audit','1',file],{windowsHide:true})).results[0];
    assert.equal(native.verified,true);
    assert.equal(native.tick,w.tick);
    assert.equal(native.hash,tape.hash);
    assert.equal(native.commands,tape.commands.length);
  }finally{
    if(fs.existsSync(file))fs.unlinkSync(file);
    fs.rmdirSync(dir);
  }
  return {seed,tick:w.tick,winner:w.winner,commands:tape.commands.length,hash:tape.hash,stats};
}
const results=[];
fs.mkdirSync(path.join(root,'tmp'),{recursive:true});
for(const [i,line] of lineups.entries()){
  for(const order of [line,[...line.slice(5),...line.slice(0,5)]]){
    const r=game([3510402581,7250][i],order);
    console.log(JSON.stringify(r));
    results.push(r);
  }
}
assert.equal(new Set(results.flatMap(r=>r.stats.map(s=>s.name))).size,RiftContent.champions.length);
for(const name of ['Nasus','Amumu','Kassadin','Blitzcrank','Veigar']){
  const games=results.flatMap(r=>r.stats.filter(s=>s.name===name));
  for(const slot of 'QWER'){
    // A toggle is a state transition and need not emit Release.
    assert.ok(games.some(s=>s.casts[slot]),name+' never used '+slot);
  }
  if(name==='Nasus'||name==='Veigar')assert.ok(games.every(s=>s.stacks>0),name+' did not stack');
}
