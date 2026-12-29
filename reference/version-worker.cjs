// Execute the shipped Worker source and WASM. Advance its clock manually so the
// replay does not depend on the machine's frame rate or depend on a visible UI.
'use strict';
const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
require('../play/runtime.js');
const tape=JSON.parse(fs.readFileSync(process.argv[2]));
const events=[];
let now=0,scheduled;
const context=vm.createContext({
  TextEncoder, TextDecoder, WebAssembly,
  self:{postMessage:e=>events.push(e)},performance:{timeOrigin:0,now:()=>now},
  setTimeout:fn=>{scheduled=fn;return 1},clearTimeout:()=>{scheduled=null}
});
vm.runInContext(RiftRuntime.worker,context);
function send(data){context.self.onmessage({data})}
send({op:'init',wasm:Buffer.from(RiftRuntime.wasm,'base64'),data:{tick_ms:33}});
assert.equal(events[0]?.type,'ready',events[0]?.error);
function play(recording){
  events.length=0;
  send({op:'start',seat:0,tape:recording});
  for(let i=0;scheduled&&i<=recording.until+1;i++){
    const update=scheduled;scheduled=null;
    now+=500;update();
  }
  return events.find(e=>e.type==='end');
}
const end=play(tape);
assert.equal(end?.verified,true,events.at(-1)?.error);
assert.equal(end.tick,tape.until);
assert.equal(end.digest,tape.hash);
for(const changes of [{version:2},{r:0},{rules_fingerprint:[]},{digest_version:0},{hash:null}]){
  assert.equal(play({...tape,...changes}),undefined);
  assert.equal(events[0].type,'fault');
}
assert.equal(play({...tape,hash:'0'.repeat(64)}).verified,false);
assert.equal(events.at(-1).type,'fault');
console.log('Packaged Worker verified replay and rejected incompatible or divergent inputs');
