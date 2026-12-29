// Match python/tools phase boundaries on the same submitted tape.
// Both teams are read separately, without policy or rendering code.
'use strict';
const path=require('node:path'),fs=require('node:fs'),assert=require('node:assert/strict');
require('../client/core.js');
const load=p=>fs.readFileSync(path.join(__dirname,'..',p));
const wasm=load('target/wasm32-unknown-unknown/release/sim_web.wasm');
const camps=JSON.parse(load('content/geometry.json')).camps.filter(k=>['baron','dragon'].includes(k.id)).map(c=>c.members[0].pos);
const bosses=JSON.parse(load('protocol/schema.json')).monsters.slice(12);
const tape=JSON.parse(fs.readFileSync(process.argv[2]));
const checks=new Map((tape.checks||[]).map(x=>[x.tick,x.hash]));
function percentile(table,field){
  const ordered=table.map(r=>r[field]).sort((a,b)=>a-b);
  const pct=(p)=>{
     const f=(ordered.length-1)*p,i=Math.floor(f);
     return ordered[i]+(f-i)*(ordered[Math.ceil(f)]-ordered[i])
  };
  return {p50:pct(.5),p95:pct(.95),p99:pct(.99),max:pct(1)}
}
function profile(){
 const w=new WasmRift(wasm);
 const ticks=s=>Math.ceil(s*1000/w.description.tick_ms);
 const boundaries=[...checks.keys()];
 w.startReplay(tape);
 const samples=[],after=[0,0];
 let cursor=0,verified=0,checksum=0;
 const near=(pos,c,r)=> (pos.x-c.x)**2+(pos.y-c.y)**2<=r*r;
 while(w.tick<tape.until){
   const t=w.tick;
   const start=performance.now();
   let until=Math.min(tape.until,t+4,boundaries[verified]??tape.until);
   if(t<tape.until-ticks(60))until=Math.min(until,tape.until-ticks(60));
   while(cursor<tape.commands.length&&tape.commands[cursor].submitted===t){
     const c=tape.commands[cursor++];
     w.seq[c.seat]=c.seq-1;
     assert.equal(w.submit(c.seat,c.kind,c.tick),null);
   }
   if(cursor<tape.commands.length)until=Math.min(until,tape.commands[cursor].submitted);
   const step=performance.now();
   w.run(until-t);
   const encode=performance.now();
   const views=['Blue','Red'].map((team,i)=>w.check({op:'team',route:w.route,team,mask:1023,after:after[i]}));
   for(const frame of views){
     for(const q of frame.actors) if(q)checksum+=q.hp;
     for(const u of frame.shared.units)checksum+=u.pos.x;
   }
   const end=performance.now();
   assert.equal(w.tick,until);assert(w.tick>t);
   if(checks.has(until)){assert.equal(w.replayDigest(),checks.get(until));verified++}
   for(const [i,frame]of views.entries()){
     assert(frame.shared.first_event<=after[i]+1);after[i]=frame.shared.next_event-1;
   }
   const contest=camps.some(c=>views.every(frame=>frame.actors.some(a=>a&&a.hp>0&&near(a.pos,c,1600)))&&
        views.some(frame=>frame.shared.units.some(u=>u.monster&&bosses.includes(u.monster)&&u.hp<u.max_hp&&u.hp>0&&near(u.pos,c,1400))));
   samples.push({t,n:until-t,events:views[0].shared.events.length+views[1].shared.events.length,
        total:end-start,step:encode-step,encode:end-encode,contest})
 }
 while(cursor<tape.commands.length&&tape.commands[cursor].submitted===w.tick){
   const c=tape.commands[cursor++];w.seq[c.seat]=c.seq-1;assert.equal(w.submit(c.seat,c.kind,c.tick),null)
 }
 assert.equal(verified,checks.size);assert.equal(w.replayDigest(),tape.hash);
 assert.equal(cursor,tape.commands.length);assert(Number.isFinite(checksum));
 function stage(select){
    const tab=samples.filter(select);
    if(!tab.length)return null;
    const sum=k=>tab.reduce((a,b)=>a+b[k],0);
    return {requests:tab.length,ticks:sum('n'),ticks_s:sum('n')*1000/sum('total'),exchange_s:sum('total')/1000,
        team_event_rows:sum('events'),first_tick:tab[0].t,last_tick:tab.at(-1).t+tab.at(-1).n,
        batch_ms:percentile(tab,'total'),step_ms:percentile(tab,'step'),view_ms:percentile(tab,'encode')}
 }
 const firstContest=samples.find(s=>s.contest);
 const encounterStart=firstContest?Math.max(0,Math.min(w.tick-ticks(60),firstContest.t-ticks(30))):-1;
 const encounter=firstContest?stage(p=>p.t>=encounterStart&&p.t<encounterStart+ticks(60)):null;
 return {seed:tape.seed,pid:process.pid,rules:Buffer.from(tape.rules_fingerprint).toString('hex'),winner:tape.winner,
     tick:w.tick,hash:tape.hash,commands:cursor,verified,read_checksum:checksum,lost:0,
     opening:stage(p=>p.t<ticks(180)),middle:stage(p=>p.t>=ticks(900)&&p.t<ticks(1200)),
     contested:stage(p=>p.contest),encounter,finish:stage(p=>p.t>=w.tick-ticks(60)),whole:stage(()=>true)};
}
console.log(JSON.stringify(profile()))
