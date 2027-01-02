// Render a constant-speed physical path with out-of-phase message arrival.
// Compositor timestamps may precede the JavaScript handler for a queued frame.
const assert=require('node:assert/strict');
const step=33;
const clock=Array.from({length:601},(_,k)=>k*step+[.45,1.25,.4,7,2,13,1,2,10.8,3,2,4][k%12]);
const frame=k=>({tick:k,units:[{id:{slot:1,generation:1},hp:100,pos:{x:k,y:-k}}]});
function probe(Motion,fps){
 const b=new Motion(step);let n=0;
 const pos=[];
 const frames=fps*12, stride=1000/fps/step;
 for(let i=0;i<frames;i++){
    const t=1000*i/fps+2;
    while(n<clock.length&&clock[n]<=t+6){b.add(frame(n),clock[n]);n++}
    const result=b.time(t);
    pos.push(result.frame ? result.frame.units[0].pos.x : b.position(frame(n-1).units[0],result).x);
 }
 const moved=pos.map((v,i)=>i>0?(v-pos[i-1])/stride:0).slice(25);
 return {minimum:Math.min(...moved),maximum:Math.max(...moved),error:Math.sqrt(moved.reduce((s,v)=>s+(v-1)**2,0)/moved.length),lag:(frames-1)*stride-pos.at(-1)};
}
class Before{
 add(f,t){this.old=this.latest;this.latest=f;this.ingress=t}
 time(t){return Math.min(1,(t-this.ingress)/step)}
 position(u,a){const old=this.old?.units[0];return {x:old?old.pos.x+(u.pos.x-old.pos.x)*a:u.pos.x}}
}
console.log('ingress-based interpolation',probe(Before,60));
require('../client/interpolate.js');
for (const fps of [60, 144]) {
  const q=probe(RiftMotion,fps);
  console.log(fps,'FPS',q);
  assert(q.error<.08&&q.minimum>.75&&q.maximum<1.25&&q.lag<2.1);
}
const m=new RiftMotion(step);
m.add(frame(8),100);m.add(frame(9),133);
const warp=frame(10);warp.units[0].pos={x:550,y:110};m.add(warp,166);
assert.equal(m.position(warp.units[0],m.time(166)).x,550);
m.add(frame(2),200);assert.equal(m.position(frame(2).units[0],m.time(205)).x,2);
console.log('blink and reset correct');
