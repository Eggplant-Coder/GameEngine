// Render a constant-speed physical path with out-of-phase message arrival.
// Compositor timestamps may precede the JavaScript handler for a queued frame.
const assert=require('node:assert/strict');
const step=1000/60;
const clock=Array.from({length:601},(_,k)=>k*step+[.45,1.25,.4,7,2,13,1,2,10.8,3,2,4][k%12]);
const frame=k=>({tick:k,units:[{id:{slot:1,generation:1},hp:100,pos:{x:k,y:-k}}]});
function probe(Motion){
 const b=new Motion();let n=0;
 const pos=[];
 for(let i=0;i<600;i++){
    const t=step*i+2;
    while(n<clock.length&&clock[n]<=t+6){b.add(frame(n),clock[n]);n++}
    const result=b.time(t);
    pos.push(b.position(frame(n-1).units[0],result).x);
 }
 const moved=pos.map((v,i)=>i>0?v-pos[i-1]:0).slice(25);
 return {minimum:Math.min(...moved),maximum:Math.max(...moved),error:Math.sqrt(moved.reduce((s,v)=>s+(v-1)**2,0)/moved.length),lag:599-pos.at(-1)};
}
class Before{
 add(f,t){this.old=this.latest;this.latest=f;this.ingress=t}
 time(t){return Math.min(1,(t-this.ingress)/step)}
 position(u,a){const old=this.old?.units[0];return {x:old?old.pos.x+(u.pos.x-old.pos.x)*a:u.pos.x}}
}
console.log('before',probe(Before));
require('../client/interpolate.js');
const q=probe(globalThis.RiftMotion);
console.log('after',q);
assert(q.error<.08&&q.minimum>.75&&q.maximum<1.25&&q.lag<2.1);
const m=new RiftMotion();
m.add(frame(8),100);m.add(frame(9),116);
const warp=frame(10);warp.units[0].pos={x:550,y:110};m.add(warp,134);
assert.equal(m.position(warp.units[0],m.time(134)).x,550);
m.add(frame(2),200);assert.equal(m.position(frame(2).units[0],m.time(205)).x,2);
console.log('blink and reset correct');
