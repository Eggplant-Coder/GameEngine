// Run with node --test client/tests/*.test.cjs. No browser or rebuild required.
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {readFileSync}=require('node:fs');
const {join}=require('node:path');
require('../interpolate.js');
require('../core.js');

const step=33, route={match_id:1,generation:1};
const id=(slot,generation=1)=>({slot,generation});
const hero=(slot,x=0)=>({id:id(slot),seat:slot,kind:'Hero',hp:100,team:slot<5?'Blue':'Red',pos:{x,y:0}});
const shot=x=>({kind:'Attack',pos:{x,y:0},dir:{x:1,y:0},speed:1000,owner:id(0),target:id(5),radius:20,team:'Blue'});
const event=(i,tick,kind='BasicRelease')=>({id:i,tick,kind,source:id(0),target:id(5),value:0});
function frame(tick,extra={}){
  const me=hero(0,tick);
  return {tick,route,seat:0,me,units:[me,hero(5)],events:[],projectiles:[],areas:[],...extra};
}
function watch(){
  const m=new RiftMotion(step);
  m.buffer=8;
  return m;
}
const at=(m,t,opt)=>m.time(t*step,opt).frame;
const events=f=>f.events.map(e=>e.id);

test('opening unpause keeps a full interpolation buffer from the second tick zero',()=>{
  for(const fps of [60,144,240]){
    const m=new RiftMotion(step),start=1000;
    m.add(frame(0),0,true);
    m.time(10,{paused:true});
    m.time(start-1,{paused:true});
    // The worker republishes tick zero when its clock starts. The next
    // browser paint can fall anywhere between two simulation ticks.
    m.add(frame(0),start);
    let received=0;
    for(let i=0;i<fps*2;i++){
      const elapsed=3+i*1000/fps;
      while((received+1)*step<=elapsed){
        received++;
        m.add(frame(received),start+received*step)
      }
      const f=m.time(start+elapsed).frame;
      const expected=Math.max(0,elapsed/step-1.1);
      assert.ok(Math.abs(f.me.pos.x-expected)<1e-8,`${fps} FPS, paint ${i}`);
      assert.equal(f.units[0].pos.x,f.me.pos.x);
    }
  }
});

test('late first paint uses the unpause timestamp and keeps queued events',()=>{
  const m=new RiftMotion(step);
  m.add(frame(0),0,true);
  at(m,1,{paused:true});
  m.add(frame(0),10*step);
  m.add(frame(1,{events:[event(1,1)]}),11*step);
  m.add(frame(2),12*step);
  const first=at(m,12);
  assert.ok(Math.abs(first.tick-.9)<1e-8);
  assert.deepEqual(events(first),[]);
  assert.deepEqual(events(at(m,12.09)),[]);
  assert.deepEqual(events(at(m,12.11)),[1]);
  assert.deepEqual(events(at(m,12.5)),[]);
});

test('play keeps fractional time, discrete HP and camera position at 60/144 FPS',()=>{
  for(const fps of [60,144]){
    const m=new RiftMotion(step);
    assert.equal(m.buffer,1.1);
    for(let t=94;t<=100;t++){
      const f=frame(t);
      f.me.hp=t===100?50:100;
      m.add(f,t*step);
    }
    const a=at(m,100);
    assert.equal(a.tick,98.9);
    assert.equal(a.me.pos.x,98.9);
    assert.equal(a.units[0].pos.x,98.9);
    assert.equal(a.me.hp,100);
    const b=m.time(100*step+1000/fps).frame;
    assert.ok(Math.abs(b.tick-98.9-1000/fps/step)<1e-6);
    assert.equal(b.me.pos.x,b.tick);
    assert.equal(b.me.hp,100);
    assert.equal(at(m,104).me.hp,50);
  }
});

test('actual WASM, 4-tick watch: defer a release, retain the arrow, then hit exactly once',()=>{
  const src=readFileSync(join(__dirname,'../../play/runtime.js'),'utf8');
  const wasm=JSON.parse(src.slice(src.indexOf('=')+1).trim().replace(/;$/,'')).wasm;
  const w=new WasmRift(Buffer.from(wasm,'base64'));
  const roster=w.description.roster.slice();
  roster[0]='Ashe';roster[5]='Ezreal';
  w.start(7001,null,{map:'Fixture',roster});
  w.submit(0,{Move:{x:-225,y:-440}});
  w.submit(5,{Move:{x:225,y:-440}});
  w.run(228);
  const other=w.delta(0).units.find(u=>u.seat===5);
  assert.ok(other);
  w.submit(0,{Attack:other.id});
  const m=watch(),due=[],shown=[];
  for(let t=232;t<=256;t+=4){
    w.run(4);
    const f=w.delta(0);
    const before=JSON.stringify(f);
    m.add(f,t*step);
    const d=at(m,t);
    shown.push(d.tick);
    for(const e of d.events)due.push([d.tick,e.kind,e.tick]);
    if(t===240){
      assert.equal(f.events.find(e=>e.kind==='BasicRelease').tick,239);
      assert.equal(d.projectiles.length,0);
      assert.ok(!due.some(row=>row[1]==='BasicRelease'));
    }
    if(t===248){
      assert.equal(f.events.find(e=>e.kind==='Hit').tick,245);
      assert.equal(f.projectiles.length,0);
      assert.equal(d.projectiles.length,1);
      assert.equal(d.units.find(u=>u.seat===5).hp,other.hp);
      assert.ok(!due.some(row=>row[1]==='Hit'));
    }
    if(t===252){
      assert.equal(events(at(m,252.999)).length,0);
      const hit=at(m,253);
      assert.equal(hit.tick,245);
      assert.equal(hit.events.filter(e=>e.kind==='Hit').length,1);
      assert.deepEqual(events(at(m,253)),[]);
    }
    assert.equal(JSON.stringify(f),before);
  }
  assert.deepEqual(shown,[232,232,232,236,240,244,248]);
  assert.equal(due.filter(x=>x[1]==='BasicRelease').length,1);
});

test('watch sample holds areas/status until their own tick, even with one missing delivery',()=>{
  const m=watch();
  m.add(frame(12),12*step);
  m.add(frame(16,{areas:[{radius:310}],kills:[1,0]}),16*step);
  m.add(frame(24,{areas:[],kills:[2,0]}),24*step);
  assert.equal(at(m,24).areas.length,1);
  const d=at(m,28);
  assert.equal(d.me.pos.x,20);
  assert.equal(d.kills[0],1);
  assert.equal(at(m,32).areas.length,0);
});

test('order by tick and event ID, consume once across overlapping batches and duplicate samples',()=>{
  const m=watch(),a=event(11,12),b=event(12,12),c=event(13,15);
  m.add(frame(10,{first_event:1,next_event:11}),10*step);
  const batch=frame(16,{events:[c,b,a],first_event:1,next_event:14});
  m.add(batch,16*step);
  m.add(batch,16*step+2);
  assert.deepEqual(events(at(m,19)),[]);
  assert.deepEqual(events(at(m,20)),[11,12]);
  m.add(frame(20,{events:[b,c],first_event:1,next_event:14}),20*step);
  assert.deepEqual(events(at(m,23)),[13]);
  assert.deepEqual(events(at(m,24)),[]);
  assert.deepEqual(batch.events,[c,b,a]);
});

test('pause, resume and rate changes preserve pending work and never reverse time',()=>{
  const m=watch();
  for(const t of [8,12,16,20])m.add(frame(t,{events:t===20?[event(3,18)]:[]}),t*step);
  const before=at(m,20);
  m.add(frame(20),20*step);
  assert.equal(at(m,20,{paused:true}).tick,before.tick);
  assert.equal(at(m,100,{paused:true}).tick,before.tick);
  assert.deepEqual(events(at(m,100)),[]);
  assert.equal(at(m,101).tick,before.tick+1);
  m.setSpeed(2,101*step);
  assert.equal(at(m,101).tick,before.tick+1);
  assert.equal(at(m,102).tick,before.tick+3);
  assert.deepEqual(events(at(m,104)),[3]);
  assert.deepEqual(events(at(m,105)),[]);
});

test('terminal drains remaining events and state even while paused',()=>{
  const m=watch();
  m.add(frame(7),7*step);
  m.add(frame(11,{events:[event(1,10,'Death')],winner:'Blue'}),11*step);
  const final=at(m,11,{paused:true,ended:true});
  assert.equal(final.tick,11);
  assert.equal(final.winner,'Blue');
  assert.deepEqual(events(final),[1]);
  assert.deepEqual(events(at(m,12,{paused:true,ended:true})),[]);
});

test('new generation, seat change, initial sync, backwards seek and event loss reset stale work',()=>{
  for(const change of [{route:{...route,generation:2}},{seat:5},{tick:1},{first_event:9,next_event:11},{dropped:2},{initial:true}]){
    const m=watch();
    m.add(frame(10,{next_event:1}),10*step);
    m.add(frame(14,{events:[event(1,13)],next_event:2}),14*step);
    const fresh=frame(16,{...change,events:[event(10,12)]});
    m.add(fresh,16*step,change.initial);
    const s=m.time(16*step);
    assert.equal(s.frame.tick,fresh.tick);
    assert.equal(s.reset,true);
    assert.deepEqual(events(s.frame),[]);
    assert.deepEqual(events(at(m,100)),[]);
  }
});

test('no future movement across a blink, replacement or lost vision, including reacquisition',()=>{
  const m=watch();
  m.add(frame(10),10*step);
  m.add(frame(14,{units:[hero(0,14),hero(5,550)]}),14*step);
  assert.equal(at(m,20).units[1].pos.x,0);
  m.add(frame(18,{units:[hero(0,18)]}),18*step);
  assert.equal(at(m,20).units.length,1);
  m.add(frame(22),22*step);
  assert.equal(at(m,22).units.length,1);
  assert.equal(at(m,30).units.length,2);
  const next=hero(5,30);next.id=id(5,2);
  m.add(frame(26,{units:[hero(0,26),next]}),26*step);
  assert.equal(at(m,30).units.length,1);
  assert.equal(at(m,34).units[1].id.generation,2);
});

test('only unambiguous continuing shots interpolate, never prepend a future shot',()=>{
  const m=watch();
  m.add(frame(10,{projectiles:[shot(0)]}),10*step);
  m.add(frame(14,{projectiles:[shot(132)]}),14*step);
  assert.equal(at(m,20).projectiles[0].pos.x,66);
  m.add(frame(18,{projectiles:[shot(264),shot(20)]}),18*step);
  assert.deepEqual(at(m,24).projectiles.map(p=>p.pos.x),[132]);
  m.add(frame(22,{projectiles:[]}),22*step);
  assert.equal(at(m,28).projectiles.length,2);
  assert.equal(at(m,30).projectiles.length,0);
});

test('storage stays bounded without renders; stalls rebase without stale cues',()=>{
  const m=watch();
  for(let i=0;i<600;i++)m.add(frame(i,{events:[event(i+1,i)]}),i*step);
  assert.ok(m.samples.length<=10);
  assert.ok(m.pending.length<=10);
  m.add(frame(700,{events:[event(650,630)],next_event:701}),800*step);
  const s=m.time(800*step);
  assert.ok(s.reset);
  assert.equal(s.frame.tick,700);
  assert.deepEqual(events(s.frame),[]);
});

test('a visible Death in the next watch packet is not lost vision or a future death',()=>{
  for(const seat of [0,5]){
    const m=watch(),me=hero(seat),change={seat,me};
    const death=event(1,15,'Death');
    m.add(frame(10,change),10*step);
    const corpse={...hero(5),hp:0};
    m.add(frame(18,{seat,me:seat===0?me:corpse,
      units:seat===0?[me]:[hero(0),corpse],events:[death]}),18*step);
    assert.ok(at(m,22.99).units.find(u=>u.seat===5)?.hp>0,'hidden before Death');
    const end=at(m,23);
    assert.deepEqual(events(end),[1]);
    if(seat===5)assert.equal(end.me.hp,0);
    assert.ok(!end.units.find(u=>u.seat===5)?.hp,'alive on Death');
    assert.ok(!at(m,24).units.find(u=>u.seat===5)?.hp,'resurrected before next sample');
    at(m,26);
    m.add(frame(30,change),30*step);
    assert.ok(at(m,38).units.find(u=>u.seat===5)?.hp>0,'failed to reappear after respawn');
  }
});

test('long pauses do not consume history or replay a delayed batch on a duplicate frame',()=>{
  const m=watch();
  for(const t of [4,8,12])m.add(frame(t),t*step);
  at(m,12);
  const queued=frame(16,{events:[event(1,14)]});
  m.add(queued,16*step);
  at(m,17,{paused:true});
  m.add(queued,500*step);
  const resumed=at(m,500);
  assert.equal(resumed.tick,4);
  assert.deepEqual(events(at(m,510)),[1]);
  assert.deepEqual(events(at(m,510)),[]);
});

test('display frames do not alias writable camera coordinates or move the source',()=>{
  const m=watch(),f=frame(50);
  m.add(f,50*step);
  const direct=at(m,50);
  direct.me.pos.x+=99;
  assert.equal(f.me.pos.x,50);
  assert.equal(at(m,50).units[0].pos.x,50);
});
