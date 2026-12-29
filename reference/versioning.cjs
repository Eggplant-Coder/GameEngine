'use strict';
const fs=require('node:fs'),assert=require('node:assert/strict');
require('../client/core.js');
const wasm=fs.readFileSync('target/wasm32-unknown-unknown/release/sim_web.wasm');
const game=new WasmRift(wasm);
game.start(183,null,{record:true});
assert.equal(game.submit(0,{Buy:1036},1),null);
assert.equal(game.submit(0,{AttackMove:{x:0,y:0}},1),null);
game.run(1801);
assert.equal(game.submit(0,'Stop',1803),null);
const tape=game.tape();
assert.equal(tape.version,3);
assert.equal(tape.digest_version,2);
assert.throws(()=>game.validateTape(JSON.parse(fs.readFileSync('releases/R001.A001.B0001/sample.rift'))));
assert.equal(tape.rules_fingerprint.length,32);
assert.notEqual(tape.hash,game.hash());
assert.deepEqual(tape.commands.map(c=>c.submitted),[0,0,1801]);
game.validateTape({...tape,b:800,a:900});
for(const bad of [{version:2},{r:0},{rules_fingerprint:Array(32).fill(0)},{digest_version:9},{hash:null},
                  {commands:[{...tape.commands[0],submitted:1802}]},{roster:null},{map:null}]){
  assert.throws(()=>game.validateTape({...tape,...bad}));
}
if(process.argv[2])fs.writeFileSync(process.argv[2],JSON.stringify(tape));
console.log('WASM replay',tape.hash);
