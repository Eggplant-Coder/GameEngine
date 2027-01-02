// One display clock per view. Inputs and command receipts use the latest
// authoritative frame. Rendering consumes only the delayed, read-only slice.
globalThis.RiftMotion=class {
  static playBuffer=1.1;
  static replayBuffer(speed){return Math.max(1,speed*1.25)}
  constructor(tickMs){
    if(!(tickMs>0))throw Error('Missing simulation clock');
    this.speed=1;this.step=tickMs;this.buffer=RiftMotion.playBuffer;
    this.samples=[];this.pending=[];this.reset()
  }
  reset(){
    this.samples.length=this.pending.length=0;
    this.last=-1;this.cursor=0;this.skipped=0;this.frozen=false;this.rebased=true;
    this.previousSample=null;
    this.jitterMs=0;
    this.attackSamples=new WeakMap();
  }
  setSpeed(speed,now,buffer=this.buffer){
    if(!(speed>0)||buffer<0)return;
    this.speed=speed;this.buffer=buffer;
    this.jitterMs=0;
    if(this.last>=0)this.epoch=now-(this.last+buffer)*this.step/speed;
  }
  add(frame,now,initial=false){
    const {samples,step}=this,t=frame.tick;
    let prev=samples.at(-1);
    const changed=prev&&(prev.frame.seat!==frame.seat||
      prev.frame.route?.match_id!==frame.route?.match_id||
      prev.frame.route?.generation!==frame.route?.generation||t<prev.tick);
    const lost=!prev||initial||changed?0:
      Math.max(frame.dropped||0,(frame.first_event??0)-this.cursor-1);
    if(initial||changed||lost||prev&&((t-prev.tick)*step>500||!this.frozen&&now-prev.time>410)){
      this.reset();this.skipped=lost;prev=null
    }
    const measurement=now-t*step/this.speed;
    if(!prev){this.epoch=measurement;this.last=t}
    else if(t!==prev.tick&&!this.frozen){
      this.epoch=Math.min(this.epoch+.016,measurement);
      if(this.speed===1&&this.buffer===RiftMotion.playBuffer){
        // The base buffer already covers a tick plus a fraction of delivery jitter.
        // Smooth any additional margin so a late packet cannot move the clock abruptly.
        const excess=measurement-this.epoch-(this.buffer-1)*step;
        this.jitterMs=Math.max(0,Math.min(step/2,this.jitterMs+step*.025,
          Math.max(this.jitterMs-.016,excess)));
      }
    }

    const byId=new Map(),since=new Map();
    for(const u of frame.units){
      const slot=u.id.slot,old=prev?.byId.get(slot);
      byId.set(slot,u);
      since.set(slot,old?.id.generation===u.id.generation&&old.hp>0?prev.since.get(slot):t);
    }
    const sample={frame,time:now,tick:t,byId,since};
    if(prev?.tick===t)samples.pop();
    samples.push(sample);
    // Normally five frames span 16 watch ticks. Keep the bracketing pair
    // even for denser streams and high-speed replays, with a finite horizon.
    while(samples.length>5&&samples[1].tick<=t-this.buffer)samples.shift();

    // A subscription starts with a snapshot, never with historical cues.
    const events=frame.events||[];
    if(prev&&events.length){
      const ids=new Set();
      for(const e of events){
        if(e.id<=this.cursor||ids.has(e.id))continue;
        ids.add(e.id);
        if(e.kind==='Basic')this.attackSamples.set(e,sample);
        if(e.kind==='Death'&&e.target){
          // A kill removes enemies from the next packet just like fog.
          // Mark only the contiguous, already visible lifetime in retained
          // samples. Until Death there is still a living actor to draw.
          const {slot,generation}=e.target;
          for(let i=samples.length-2;i>=0;i--){
            const prior=samples[i],u=prior.byId.get(slot);
            if(!u?.hp||u.id.generation!==generation)break;
            (prior.deaths??=new Map()).set(slot,e.tick);
          }
        }
        this.pending.push(e)
      }
      this.pending.sort((a,b)=>a.tick-b.tick||a.id-b.id)
    }
    for(const e of events)this.cursor=Math.max(this.cursor,e.id);
    this.cursor=Math.max(this.cursor,(frame.next_event??1)-1);
    if(this.pending.length>1024){
      this.skipped+=this.pending.length;
      this.pending.length=0;samples.splice(0,samples.length-1);
      this.last=t;this.epoch=measurement;this.rebased=true
    }
    if(this.last<samples[0].tick){
      // The renderer stalled longer than our history. Don't play an old
      // burst of attacks in a new location.
      this.pending=this.pending.filter(e=>e.tick>=samples[0].tick);
      this.rebased=true
    }
  }
  time(now,{paused=false,ended=false}={}){
    const end=this.samples.at(-1);
    if(!end)return null;
    if(this.frozen&&!paused){
      this.jitterMs=0;
      // The local worker republishes tick zero when it starts its clock.
      // Anchor to that sample, not the loading screen or the next paint.
      // An ordinary resume already has buffered time to preserve.
      const first=this.samples[0];
      const opening=this.last===0&&first.tick===0&&first!==this.previousSample;
      this.epoch=opening?first.time:now-(this.last+this.buffer)*this.step/this.speed;
    }
    this.frozen=paused;
    const previous=this.last,ideal=(now-this.epoch-this.jitterMs)*this.speed/this.step-this.buffer;
    // The native watch stream may have no separate end notification.
    const terminal=ended||end.frame.winner||end.frame.truncated;
    const tick=terminal?end.tick:paused?previous:
      Math.max(previous,this.samples[0].tick,Math.min(end.tick,ideal));
    this.last=tick;
    let idx=this.samples.length-1;
    while(idx>0&&this.samples[idx].tick>tick)idx--;
    const a=this.samples[idx],b=this.samples[idx+1]??a;
    const amount=Math.max(0,Math.min(1,(tick-a.tick)/Math.max(1,b.tick-a.tick)));
    const slice={a,b,amount,latest:end.tick,back:end.tick-tick,reset:this.rebased,
      changed:this.previousSample!==a,delta:this.rebased?0:(tick-previous)*this.step/1000};
    this.rebased=false;this.previousSample=a;

    let count=0;
    while(count<this.pending.length&&this.pending[count].tick<=tick)count++;
    const events=count?this.pending.splice(0,count):[];
    const raw=a.frame,team=raw.seat<5?'Blue':'Red';
    const units=[];
    for(const u of raw.units){
      // Loss of sight is immediate. Regaining it must not resurrect a hidden
      // unit's old pose, even when it reappears before the buffer drains.
      const death=a.deaths?.get(u.id.slot);
      if(death!=null&&tick>=death){
        units.push({...u,hp:0,spin:false,cast_pose:null});
        continue
      }
      if(death==null&&u.team!==team&&(!end.byId.has(u.id.slot)||end.since.get(u.id.slot)>a.tick))continue;
      const pos=this.position(u,slice);
      units.push(pos===u.pos?u:{...u,pos})
    }
    // The free camera may subsequently pan away from this position.
    const me=raw.me?{...raw.me,pos:{...this.position(raw.me,slice)}}:null;
    if(me&&a.deaths?.get(me.id.slot)<=tick)me.hp=0;
    slice.frame={...raw,tick,sampleTick:a.tick,me,units,events,dropped:this.skipped,
      projectiles:this.missiles(slice)};
    this.skipped=0;
    return slice
  }
  position(u,slice){
    if(!slice||!slice.amount||u.hp<=0)return u.pos;
    const a=slice.a.byId.get(u.id.slot),b=slice.b.byId.get(u.id.slot);
    if(!a||!b||!a.hp||!b.hp||a.id.generation!==u.id.generation||b.id.generation!==u.id.generation||
       (u.pos.x-a.pos.x)**2+(u.pos.y-a.pos.y)**2>=300**2||
       (b.pos.x-a.pos.x)**2+(b.pos.y-a.pos.y)**2>=300**2||
       a.pos.x===b.pos.x&&a.pos.y===b.pos.y)return u.pos;
    return {x:a.pos.x+(b.pos.x-a.pos.x)*slice.amount,y:a.pos.y+(b.pos.y-a.pos.y)*slice.amount}
  }
  // The wire has no projectile handle. Never pair an ambiguous fan/flurry,
  // a replacement with discontinuous travel, or a missile of unknown origin.
  shotKey(p){
    const id=h=>h?h.slot+':'+h.generation:'-';
    return id(p.owner)+'/'+id(p.target)+'/'+(p.kind?.Spell?.join('.')??p.kind)
  }
  shots(sample){
    if(!sample.shots){
      sample.shots=new Map();
      for(const shot of sample.frame.projectiles){
        if(!shot.owner)continue;
        const k=this.shotKey(shot);
        sample.shots.set(k,sample.shots.has(k)?null:shot);
      }
    }
    return sample.shots
  }
  missiles({a,b,amount}){
    const list=a.frame.projectiles??[];
    if(!amount||!list.length||!b.frame.projectiles?.length)return list;
    const from=this.shots(a),to=this.shots(b);
    return list.map(p=>{
      if(!p.owner)return p;
      const key=this.shotKey(p),q=to.get(key);
      if(!q||!from.get(key)||q.team!==p.team)return p;
      const dx=q.pos.x-p.pos.x,dy=q.pos.y-p.pos.y;
      const travel=Math.max(p.speed,q.speed)*(b.tick-a.tick)*this.step/1000;
      if(dx*p.dir.x+dy*p.dir.y<0||Math.hypot(dx,dy)>travel+1)return p;
      return {...p,pos:{x:p.pos.x+dx*amount,y:p.pos.y+dy*amount}}
    })
  }
};
