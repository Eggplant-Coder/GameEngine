// Replay only the admitted input tape using the same WebAssembly binary as the player.
// Every tick contributes all resolved contacts and the two team-local event streams.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
require('../client/core.js');
const bin=fs.readFileSync(path.resolve(__dirname,'../target/wasm32-unknown-unknown/release/sim_web.wasm'));
const w=new WasmRift(bin);
const tape=JSON.parse(fs.readFileSync(process.argv[2]));
w.startReplay(tape);
const proof=()=>w.check({op:'trace',route:w.route});
assert.equal(proof().ticks,0);
let cursor=0;
const trace_checks=[];
for(const check of tape.checks||[]){
  while(cursor<tape.commands.length && tape.commands[cursor].submitted<check.tick){
    const c=tape.commands[cursor++];
    w.run(c.submitted-w.tick);assert.equal(w.tick,c.submitted);
    w.seq[c.seat]=c.seq-1;
    assert.equal(w.submit(c.seat,c.kind,c.tick),null);
  }
  w.run(check.tick-w.tick);
  assert.equal(w.tick,check.tick);
  assert.equal(w.replayDigest(),check.hash,'State differs at tick '+check.tick);
  trace_checks.push(proof());
}
for(;cursor<tape.commands.length;cursor++){
  const c=tape.commands[cursor];w.run(c.submitted-w.tick);
  w.seq[c.seat]=c.seq-1;assert.equal(w.submit(c.seat,c.kind,c.tick),null);
}
w.run(tape.until-w.tick);
assert.equal(tape.until,w.tick);
assert.equal(w.replayDigest(),tape.hash);
if('winner' in tape)assert.equal(tape.winner,w.winner);
assert.equal(cursor,tape.commands.length);
console.log(JSON.stringify({seed:tape.seed,tick_trace:proof(),trace_checks}));
