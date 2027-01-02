// Runs against the existing public Client module; no access to future player inputs.
const fs=require('node:fs');
require('../interpolate.js');
require('../core.js');
require('../../play/runtime.js');
const w=new WasmRift(Buffer.from(RiftRuntime.wasm,'base64'));
const dt=1000/60;
const {samples,frames,step}=JSON.parse(fs.readFileSync(0,'utf8'));
const snapshots=samples.map(([at,tick,x,y,ms,dx,dy,goal,seq])=>{
  const me={id:{slot:0,generation:1},pos:{x,y},hp:1,team:'Blue'};
  return {at,tick,x,y,ms,dx,dy,goal,seq,f:{tick,seat:0,units:[me],me}};
});

// Isolate the static route out of base by issuing just its confirmed destination
// in an independent copy of the shipped simulator. No later orders or other bots.
// This is a waypoint benchmark fixture, not a path API in the actual game.
const depart=snapshots.find(r=>r.seq===1);
w.start(7001,null,{map:'Rift'});
w.run(depart.tick-1);
w.submit(0,{Move:depart.goal});
const path=[];
for(let t=depart.tick;t<=155;t++){
  w.run(1);path[t]=w.delta(0).me.pos;
}
for(const a of snapshots){
  if(a.seq===1&&Math.hypot(a.x-path[a.tick].x,a.y-path[a.tick].y)>.001)
    throw Error('Static route does not match');
}

// For later legs, only proceed on the straight line to a confirmed target
// if the observed movement actually aligns with it. No turn on local click.
function along(a,extra,mode){
  if(mode==='snapshot'||!a.goal||!a.seq||extra<=0)return [a.x,a.y];
  const ahead=Math.min(extra,2);
  if(mode==='route'&&a.seq===1){
    const t=a.tick+ahead,lo=Math.floor(t),p=path[lo],q=path[lo+1];
    return [p.x+(q.x-p.x)*(t-lo),p.y+(q.y-p.y)*(t-lo)];
  }
  const x=a.goal.x-a.x,y=a.goal.y-a.y,d=Math.hypot(x,y),v=Math.hypot(a.dx,a.dy);
  if(!v||!d)return [a.x,a.y];
  if((a.dx*x+a.dy*y)/(d*v)<.999999){
    if(mode==='route')throw Error('Unexpected bend in controlled straight leg');
    return [a.x,a.y];
  }
  const k=Math.min(1,ahead*v/d);
  return [a.x+x*k,a.y+y*k];
}

function play(buffer,mode,cap=0){
  const m=new RiftMotion(step);m.buffer=buffer;
  m.add(snapshots[0].f,snapshots[0].at,true);
  m.time(snapshots[0].at,{paused:true});
  const rows=[];
  for(let i=0,j=1;;i++){
    const now=frames[0][0]+i*dt;
    if(now>frames.at(-1)[0])break;
    while(j<snapshots.length&&snapshots[j].at<=now){
      const p=snapshots[j++]; m.add(p.f,p.at);
    }
    const a=snapshots[j-1],slice=m.time(now);
    const ahead=(now-m.epoch)/step-buffer-a.tick;
    const {x,y}=slice.frame.me.pos;
    const shown=ahead>0?along(a,ahead,mode):[x,y];
    // Optional test of smoothing AFTER a confirmed turn. Track the remaining
    // gap to the uncapped path, not to a future sample.
    let remaining=0;
    if(cap&&rows.length){
      const prev=rows.at(-1),dx=shown[0]-prev[1],dy=shown[1]-prev[2];
      const distance=Math.hypot(dx,dy),limit=cap*a.ms/60;
      if(distance>limit){
        shown[0]=prev[1]+dx*limit/distance;
        shown[1]=prev[2]+dy*limit/distance;
        remaining=distance-limit;
      }
    }
    rows.push([now,...shown,a.seq,remaining]);
  }
  return rows;
}
const modes={'current-1.1':[1.1,'snapshot'],'snapshot-0':[0,'snapshot'],'straight-0':[0,'straight'],
  'route-0':[0,'route'],'route-0.25':[.25,'route'],'route-0.5':[.5,'route'],'route-0.75':[.75,'route'],'route-0.9':[.9,'route'],'route-1':[1,'route'],
  'route-0-cap':[0,'route',1.2],'route-0.75-cap':[.75,'route',1.2]};
process.stdout.write(JSON.stringify(Object.fromEntries(Object.entries(modes).map(([name,args])=>[name,play(...args)]))));
