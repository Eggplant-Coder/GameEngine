// Keep the display timeline on the simulation clock, not the newest
// postMessage timestamp. Only currently visible objects can be rendered.
globalThis.RiftMotion=class {
  constructor(tickMs){
    if(!(tickMs>0))throw Error('Missing simulation clock');
    this.samples=[];this.speed=1;this.step=tickMs;this.buffer=1.25}
  reset(){this.samples.length=0;this.last=-1}
  add(frame,now){
    const {samples,step}=this,t=frame.tick;
    const prev=samples.at(-1);
    if(prev&&(t<=prev.tick||(t-prev.tick)*step>500||now-prev.time>410))this.reset();
    const measurement=now-t*step/this.speed;
    if(!samples.length){this.epoch=measurement;this.last=t}
    else this.epoch=Math.min(this.epoch+.016,measurement);
    const byId=new Map();
    for(const u of frame.units)byId.set(u.id.slot,u);
    samples.push({time:now,tick:t,byId});
    if(samples.length>5)samples.shift()
  }
  time(now){
    const end=this.samples.at(-1);
    if(!end)return null;
    const ideal=(now-this.epoch)*this.speed/this.step-this.buffer;
    this.last=Math.max(this.last,this.samples[0].tick,Math.min(end.tick,ideal));
    let idx=this.samples.length-1;
    while(idx>1&&this.samples[idx-1].tick>this.last)idx--;
    const a=this.samples[Math.max(0,idx-1)],b=this.samples[idx];
    const amount=Math.max(0,Math.min(1,(this.last-a.tick)/Math.max(1,b.tick-a.tick)));
    return {a,b,amount,latest:end.tick,back:Math.max(0,end.tick-this.last)}
  }
  position(u,slice){
    if(!slice||u.hp<=0)return u.pos;
    const a=slice.a.byId.get(u.id.slot),b=slice.b.byId.get(u.id.slot);
    if(!a||!b||!a.hp||!b.hp||a.id.generation!==u.id.generation||b.id.generation!==u.id.generation||
       (u.pos.x-a.pos.x)**2+(u.pos.y-a.pos.y)**2>=300**2)return u.pos;
    return {x:a.pos.x+(b.pos.x-a.pos.x)*slice.amount,y:a.pos.y+(b.pos.y-a.pos.y)*slice.amount}
  }
};
