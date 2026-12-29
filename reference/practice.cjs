// Offline worker integration. Run after packaging with node reference/practice.cjs.
'use strict';
const assert=require('node:assert/strict'),vm=require('node:vm');
require('../play/data.js');
require('../play/runtime.js');
let next,now=0;
const messages=[];
const ctx=vm.createContext({
  TextEncoder,TextDecoder,WebAssembly,
  setTimeout:f=>{next=f;return 1},clearTimeout:()=>{next=null},
  performance:{now:()=>now,timeOrigin:0},self:{postMessage:m=>messages.push(m)}
});
vm.runInContext(RiftRuntime.worker,ctx);
function send(op,params={}){
  ctx.self.onmessage({data:{op,...params}});
  assert.notEqual(messages.at(-1)?.type,'fault',messages.at(-1)?.error);
}
const last=type=>messages.findLast(m=>m.type===type);
const frame=()=>last('frame').frame;
const tick=()=>{now+=132;next();};
send('init',{data:RiftContent,wasm:Buffer.from(RiftRuntime.wasm,'base64')});
send('start',{practice:true,seat:2,seed:7250});
assert.equal(last('frame').practice,true);
assert.equal(last('frame').controlled,0);
const gold=frame().me.gold;
send('practice',{seat:2,action:'Gold'});
assert.equal(frame().me.gold,gold+1000);
send('practice',{seat:2,action:'LevelUp'});
assert.equal(frame().me.level,2);
send('action',{kind:{Learn:'Q'}});
tick();
assert.equal(frame().me.rank[0],1);
send('practice',{seat:2,action:{Teleport:{x:0,y:0}}});
assert.ok(Math.hypot(frame().me.pos.x,frame().me.pos.y)<150);
send('practice',{seat:2,action:{Teleport:{x:99999,y:0}}});
assert.equal(last('practice').error,'InvalidPoint');
send('seat',{seat:6,take:true});
send('practice',{seat:2,action:'Gold'});
assert.equal(frame().me.gold,gold);
send('practice',{seat:6,action:'LevelUp'});
assert.equal(frame().me.level,2);
send('tape');assert.equal(last('tape'),undefined);
send('start',{seed:7250,seat:2,mask:0});
assert.equal(last('frame').practice,false);
send('practice',{seat:2,action:'Gold'});
tick();
assert.equal(frame().me.gold,gold);
send('tape');
const tape=last('tape').tape;
assert.ok(tape.hash);
send('start',{tape,practice:true,seat:2});
send('practice',{seat:2,action:'Gold'});
tick();
assert.equal(last('end').verified,true);
assert.equal(last('frame').practice,false);
console.log('Practice tools, seat isolation, rejected commands, normal match and replay verified');
