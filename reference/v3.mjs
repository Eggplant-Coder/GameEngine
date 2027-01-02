// A single real input tape. Compare each native response with the module
// actually embedded in the offline browser build, including hashes and events.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
const play = new URL('../play/', import.meta.url);
const file = name => readFileSync(new URL(name, play), 'utf8');
const runtime = JSON.parse(file('runtime.js').split('=').slice(1).join('=').trim().slice(0,-1));
const sim = new WebAssembly.Instance(new WebAssembly.Module(Buffer.from(runtime.wasm, 'base64'))).exports;
const requests=[], results=[];
function call(message) {
    const json=JSON.stringify(message), data = new TextEncoder().encode(json);
    const offset = sim.ls_input(data.length);
    assert.ok(offset);
    new Uint8Array(sim.memory.buffer,offset,data.length).set(data);
    const size=sim.ls_call();
    assert.ok(size);
    const response=JSON.parse(new TextDecoder().decode(new Uint8Array(sim.memory.buffer,sim.ls_output(),size)));
    assert.ok(!response.error, JSON.stringify({message,response}));
    requests.push(json);
    results.push(response);
    return response;
}
const info=call({op:'describe'});
assert.equal(info.tick_ms,33);
assert.equal(Buffer.from(info.rules).toString('hex'), JSON.parse(file('version.json')).rules);
const roster=info.roster.slice();
roster[0]='Lux';
roster[1]='Lux';
roster[3]='Ahri';
roster[8]='Lux';
const {route}=call({op:'create',map:'Fixture',seed:7001,roster});
const submit=(seat,tick,seq,kind)=>call({op:'submit',route,seat,tick,seq,kind});
call({op:'trace',route});
for (const [seat,slot,x,y] of [[0,'E',-300,-200],[1,'W',-300,50],[3,'W',-150,-20],[8,'Q',260,-70]]) {
    submit(seat,0,1,{Learn:slot});
    submit(seat,1,2,{Move:{x,y}});
}
let tick=0;
const step=ticks=>{
    tick+=ticks;
    assert.equal(call({op:'step',route,ticks}).tick,tick);
    call({op:'hash',route});
};
step(235);
const cast=(seat,seq,slot,x,y)=>submit(seat,tick,seq,{Cast:{slot,point:{x,y},target:null}});
cast(0,3,'E',260,-70);
cast(1,3,'W',-300,-450);
cast(3,3,'W',260,-70);
cast(8,3,'Q',-500,-250);
step(10);
cast(0,4,'E',260,-70);
for (const n of [1,4,4,4,4,9,32,151]) step(n);
const observed=call({op:'observe',route,seat:0,after:0});
const hits=observed.events.filter(e=>e.kind==='Hit');
assert.ok(hits.some(e=>e.source?.slot===0&&e.target?.slot===8),'no ground explosion');
assert.ok(hits.some(e=>e.source?.slot===3&&e.target?.slot===8),'no homing hit');
assert.ok(hits.some(e=>e.source?.slot===8),'no enemy projectile');
const trace=call({op:'trace',route});
assert.equal(trace.ticks,tick);
assert.ok(trace.contacts>=5);
// The two sustained phases use different terminal events. Exercise the
// published roster through real input, in a separate match on the same host.
{
    const {route: phases} = call({op:'create',map:'Fixture',seed:11014});
    const send = (seat,tick,seq,kind) => call({op:'submit',route:phases,seat,tick,seq,kind});
    const use = slot => ({Cast:{slot,point:{x:100,y:500},target:null}});
    for (const [seat,slot] of [[1,'W'],[6,'Q']]) {
        send(seat,0,1,{Learn:slot});
        send(seat,1,2,use(slot));
    }
    call({op:'step',route:phases,ticks:39});
    send(6,39,3,use('Q'));
    call({op:'step',route:phases,ticks:86});
    const timeline = (seat,slot) => call({op:'observe',route:phases,seat,after:0}).events
        .filter(e => e.source?.slot===seat)
        .flatMap(e => ['Channel','ChannelComplete','Release']
            .filter(k => e.kind?.[k]===slot).map(k => [e.tick,k]));
    assert.deepEqual(timeline(1,'W'),[[1,'Channel'],[123,'ChannelComplete']]);
    assert.deepEqual(timeline(6,'Q'),[[1,'Channel'],[39,'Release']]);
}
const native=spawnSync(fileURLToPath(new URL('sim-host.exe',play)),['json'],{
    windowsHide:true,input:requests.join('\n')+'\n',encoding:'utf8',maxBuffer:8*1024*1024,
});
if(native.error) throw native.error;
assert.equal(native.status,0,native.stderr);
const rows=native.stdout.trim().split(/\r?\n/).map(s=>JSON.parse(s));
assert.equal(rows.length,results.length);
for(let i=0;i<rows.length;i++) assert.deepEqual(rows[i],results[i],requests[i]);
console.log('V3 native and packaged WASM agree', {ticks:tick,requests:rows.length,contacts:trace.contacts,trace:trace.sha256});
