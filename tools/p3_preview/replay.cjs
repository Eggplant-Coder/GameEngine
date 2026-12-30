// Re-execute the native tape in the browser engine without controllers.
const assert = require('node:assert/strict');
const fs = require('node:fs');
require('../../client/core.js');
if(process.env.MATCH_OUTPUT)require('../../play/runtime.js');
const sim = new WasmRift(process.env.MATCH_OUTPUT ? Buffer.from(RiftRuntime.wasm,'base64') :
  fs.readFileSync('target/wasm32-unknown-unknown/debug/sim_web.wasm'));
const [{config,orders,hash,...header},winner,checkpoints] = JSON.parse(fs.readFileSync('preview.json','utf8'));
const tape={...header,...config,commands:orders,hash:Buffer.from(hash).toString('hex')};
assert.throws(()=>sim.startReplay({...tape,r:tape.r+1}));
sim.startReplay(tape);
function step(tick){
  assert.equal(sim.run(tick-sim.tick),tick);
  if(checkpoints[0]?.[0]===tick) {
    const [,digest]=checkpoints.shift();
    assert.equal(sim.replayDigest(),Buffer.from(digest).toString('hex'),'first differing checkpoint '+tick);
  }
}
for(const c of orders){
  step(c.submitted);
  assert.equal(sim.submit(c.seat,c.kind,c.tick),null);
  assert.equal(sim.seq[c.seat],c.seq);
}
step(tape.until);
assert.equal(checkpoints.length,0);
assert.equal(sim.winner,winner);
assert.equal(sim.replayDigest(),tape.hash);
console.log('Verified native/WASM',sim.winner,sim.tick,tape.hash);
