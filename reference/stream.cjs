// Local test bridge for the shipped WASM module's JSON request mailbox.
'use strict';
const fs=require('node:fs'),path=require('node:path'),readline=require('node:readline');
require('../client/core.js');
const w=new WasmRift(fs.readFileSync(path.resolve(__dirname,'../target/wasm32-unknown-unknown/release/sim_web.wasm')));
const io=readline.createInterface({input:process.stdin,crlfDelay:Infinity,terminal:false});
io.on('line',line=>{
  const answer=w.call(JSON.parse(line));
  process.stdout.write(JSON.stringify(answer)+'\n');
});
