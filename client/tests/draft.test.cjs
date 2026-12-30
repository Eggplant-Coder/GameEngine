'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict');
require('../roster.js');
require('../../play/data.js');
const names=RiftContent.champions.map(c=>c.key);
const pools=[['ashe','ezreal'],['garen','darius','nasus'],['masteryi','vi','amumu'],
  ['ahri','lux','kassadin','veigar'],['leona','morgana','blitzcrank']];
function check(lineup,seat,pick){
  assert.equal(lineup.length,10);
  assert.equal(new Set(lineup).size,10);
  assert.equal(lineup[seat],pick);
  for(const [i,key] of lineup.entries()){
    assert.ok(pools[i%5].includes(key),i+' '+key);
  }
}
test('opening the lobby does not reserve the blue bot pick before the player chooses',()=>{
  const seen=Array.from({length:10},()=>new Set());
  for(let i=0;i<128;i++){
    const initial=RiftDraft.deal(i,0);
    check(initial,0,initial[0]);
    assert.deepEqual(initial,RiftDraft.deal(i,0));
    initial.forEach((k,s)=>seen[s].add(k));
  }
  for(let s=0;s<10;s++)assert.deepEqual(seen[s],new Set(pools[s%5]));
});
test('only the 30 legal seat and champion pairs are selectable',()=>{
  assert.equal(names.length,15);
  assert.deepEqual(RiftDraft.pools,pools);
  for(const seed of [0,1,27,7001,3510402581,0xffffffff]){
    for(let seat=0;seat<10;seat++)for(const key of names){
      if(!pools[seat%5].includes(key)){
        assert.throws(()=>RiftDraft.deal(seed,seat,key),/席位/);
        continue;
      }
      const picks=RiftDraft.deal(seed,seat,key);
      check(picks,seat,key);
      assert.deepEqual(RiftDraft.deal(seed,seat,key),picks);
    }
  }
});
test('taking the opposite pick swaps only those two seats',()=>{
  for(let s=0;s<10;s++){
    const old=RiftDraft.deal(1,s,pools[s%5][0]),other=(s+5)%10;
    const next=RiftDraft.deal(1,s,old[other],old);
    assert.equal(next[s],old[other]);
    assert.equal(next[other],old[s]);
    assert.ok(next.every((key,i)=>i===s||i===other||key===old[i]))
  }
});
test('switching seat or replacing a champion never leaves an off-role bot behind',()=>{
  let rows=RiftDraft.deal(7250,1,'nasus');
  for(let i=0;i<300;i++){
    const seat=i%10,pick=i%2?rows[seat]:pools[seat%5][i%pools[seat%5].length];
    const old=Object.freeze(rows);
    rows=RiftDraft.deal(7250,seat,pick,old);
    check(rows,seat,pick);
    assert.deepEqual(RiftDraft.deal(7250,seat,pick,rows),rows);
  }
  assert.throws(()=>RiftDraft.deal(0,10,'lux'));
  assert.throws(()=>RiftDraft.deal(0,0,'unknown'));
});
test('every preferred champion can be drafted on either side',()=>{
  for(let seat=0;seat<10;seat++){
    const seen=new Set();
    for(let i=0;i<100;i++){
      const player=(seat+1)%10;
      seen.add(RiftDraft.deal(i,player,pools[player%5][0])[seat]);
    }
    assert.deepEqual(seen,new Set(pools[seat%5]));
  }
});
