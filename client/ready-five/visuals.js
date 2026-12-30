// Visual state belongs to one view and advances on its display clock.
// All positions, projectiles, durations and status changes use public frames.
globalThis.RiftFiveEffects=class {
  constructor(view){
    this.view=view;
    this.packs=new Map();
    this.zones=new Map();
    this.radius=new Map();
    for(const {hero,key}of RiftFive.heroes){
      const i=RiftContent.champions.findIndex(h=>h.key===key);
      this.radius.set(hero,RiftContent.champions[i].radius);
      if(hero==='Blitzcrank'){
        const lightning=RiftContent.abilities[i].spells[4].effects.find(e=>e.key==='lightning');
        this.firstBolt=Math.ceil(lightning.first_pulse_ms/RiftContent.tick_ms);
        this.nextBolt=Math.ceil(lightning.interval_ms/RiftContent.tick_ms)
      }
      for(const [j,slot] of [...'QWER'].entries()){
        const name=hero+'.'+slot;
        if(['Nasus.E','Nasus.R','Amumu.W','Veigar.W','Veigar.E'].includes(name))
          this.zones.set(10+i*4+j,{hero,slot,def:RiftContent.abilities[i].spells[j+1]})
      }
    }
    this.reset()
  }
  async prepare(roster,script){
    const folder='assets/ready-five/effects/';
    await script('ready-five/casts.js');
    await Promise.all(RiftFive.heroes.map(async ({hero,key})=>{
      const count=roster.filter(row=>row.key===key).length;
      const prev=this.packs.get(hero);
      if(!count){
        if(prev){prev.b.dispose();this.packs.delete(hero)}
        return
      }
      const cap=Math.min(62000,8192*(count+1));
      if(prev){prev.b.room(cap,cap*4);return}
      const tag='roster-'+key;
      await script(folder+tag+'.js');
      const {meta,rgba}=await RiftParticles.decode(tag);
      this.packs.set(hero,RiftSkillBrush.Brush.create(this.view,meta,rgba,cap))
    }))
  }
  reset(){
    for(const g of this.packs.values())g.reset();
    this.last=null;
    this.units=new Map();
    this.actors=new Map();
    this.marks=new Map();
    this.pulses=[];
    this.fields=new Map();
    this.shots=[];this.pending=[];this.tick=0;this.lastAP=null
  }
  warm(){for(const g of this.packs.values())g.b.warm()}
  flush(){for(const g of this.packs.values())g.b.flush()}
  has(hero){return this.packs.has(hero)}
  hasField(z){return this.has(this.zones.get(z.kind)?.hero)}
  scale(u){return u.champion==='Nasus'?u.radius/this.radius.get('Nasus'):null}
  lift(key,t){
    const punch=this.marks.get(key)?.punch;
    if(!punch||t<=punch.start||t>=punch.until)return 0;
    const k=(t-punch.start)/(punch.until-punch.start);
    return 152*4*k*(1-k)
  }
  shielded(u){return this.has(u.champion)&&(u.champion==='Kassadin'&&u.effects.magic_shield>0||
    u.champion==='Blitzcrank'&&u.effects.shield>0)}
  draw(slice,history,drawn){
    if(!this.packs.size)return 0;
    for(const g of this.packs.values())g.reset();
    const f=slice.frame;
    if(this.last!==slice.a||f.events.length){
      this.last=slice.a;
      this.observe(f)
    }
    return RiftReadyCasts.draw(this,f,history,drawn)
  }
  observe(f){
    const tick=f.sampleTick,dt=RiftContent.tick_ms/1000,v=this.view,now=v.shown,prev=this.units;
    const id=x=>x==null?null:x.generation===1?x.slot:x.slot+':'+x.generation;
    const {at,dir}=RiftSkillBrush;
    const seen=new Map();
    const pulse=(hero,slot,start,p,life=.45,extra={})=>{
      if(this.pulses.length<96)this.pulses.push({hero,slot,start,p,life,...extra})
    };
    const mark=(key,name,data)=>{
      if(!now.get(key)?.hp)return;
      if(!this.marks.has(key))this.marks.set(key,{});
      this.marks.get(key)[name]=data
    };
    for(const [key,u]of now){
      if(!this.has(u.champion)||u.hp<=0)continue;
      const hero=u.champion,old=prev.get(key),a=this.actors.get(key)??{hero};
      const facing=u.cast_pose?.facing;
      const yaw=v.actors.get(key)?.lastHeading??0;
      const face=facing?dir(facing.x,facing.y):dir(Math.sin(yaw),Math.cos(yaw));
      if(u.cast_pose){
        const {slot,start,finish}=u.cast_pose;
        if(a[slot]?.start!==start)a[slot]={start,finish,face,from:at(u.pos,78)}
      }
      if(u.attack_buff)a.armed=u.attack_buff;
      if(!u.attack_buff&&!u.windup&&!old?.attack_buff)delete a.armed;
      if(hero==='Kassadin'&&u.effects.magic_shield>0&&!(old?.effects.magic_shield>0))a.shield=tick;
      if(hero==='Blitzcrank'&&u.effects.shield>0&&!(old?.effects.shield>0))a.shield=tick;
      if(hero==='Veigar'&&u.seat===f.seat){
        if(a.ap!=null&&f.me.ap>a.ap&&a.touched!=null&&tick-a.touched<=2)a.gained=tick;
        a.ap=f.me.ap
      }
      if(hero==='Amumu'&&old?.dash&&!u.dash)a.arrived=tick;
      a.face=face;seen.set(key,a)
    }
    this.actors=seen;
    const queue=this.pending;
    for(const ev of f.events){
      const key=id(ev.source),dst=id(ev.target),a=seen.get(key),u=now.get(key);
      if(!a||!u)continue;
      const slot=ev.kind?.Release;
      if(slot){
        const before=a[slot];
        const prior=before?.finish===ev.tick?before:{start:ev.tick,face:a.face,from:at(prev.get(key)?.pos??u.pos,78)};
        a[slot]={...prior,release:ev.tick,dst};
        if(a.hero==='Nasus'&&slot==='W'&&dst!=null)mark(dst,'wither',{start:ev.tick,owner:key});
        if(a.hero==='Kassadin'&&slot==='R')pulse(a.hero,'vanish',ev.tick,prior.from,.38)
      }
      if(ev.kind==='Basic')a.attacking=u.attack_buff??prev.get(key)?.attack_buff??a.armed;
      if(ev.kind==='BasicRelease'){
        a.attack={tick:ev.tick,slot:v.triggers.get(key)?.clip??a.attacking,target:dst};
        delete a.attacking;delete a.armed
      }
      if(ev.kind==='Hit')queue.push(ev)
    }
    this.pending=[];
    const handled=new Set();
    for(const ev of queue){
      if(ev.tick>=tick){this.pending.push(ev);continue}
      if((tick-ev.tick)*dt>.45)continue;
      const key=id(ev.source),to=id(ev.target),a=seen.get(key),u=now.get(key),dst=now.get(to),old=prev.get(to);
      if(!a||!u||!(dst||old))continue;
      const hero=a.hero,target=dst??old,point=at(target.pos,77),time=ev.tick;
      const tag=key+'/'+to+'/'+time;
      if(handled.has(tag))continue;
      handled.add(tag);
      const ba=a.attack?.tick===time&&a.attack.target===to;
      const contact=slot=>a[slot]?.release===time;
      const qHit=a.Q?.release!=null&&time>=a.Q.release&&(time-a.Q.release)*dt<1.2;
      const recent=slot=>this.shots.some(shot=>id(shot.owner)===key&&shot.kind?.Spell?.[1]===slot&&
        Math.hypot(shot.pos.x-target.pos.x,shot.pos.y-target.pos.y)<=(target.radius??70)+shot.radius+shot.speed*dt*(1+tick-this.tick));
      let which;
      if(hero==='Nasus'){
        if(ba){
          which=a.attack.slot==='Q'?'Q':'basic';
          const past=prev.get(key);
          if(past&&u.hp>past.hp+.01&&u.max_hp===past.max_hp)a.siphon=time
        }else if(f.areas.some(z=>this.zones.get(z.kind)?.hero==='Nasus'&&this.zones.get(z.kind).slot==='E'&&
          z.team===u.team&&Math.hypot(z.center.x-point.x,z.center.y-point.z)<=z.radius+target.radius))which='E'
      }else if(hero==='Amumu'){
        if(dst?.marked&&(ba||contact('R')||!old?.marked))mark(to,'curse',{start:time,owner:key});
        if(contact('R')){which='R';mark(to,'root',{start:time,until:target.effects.stunned})}
        else if(contact('E'))which='E';
        else if(qHit&&!ba&&!a.Q.hit&&(recent('Q')||u.dash)&&target.effects.stunned>time){
          a.Q.hit=time;a.Q.dst=to;which='Q'
        }else if(ba)which='basic';
        else if(f.areas.some(z=>z.team===u.team&&this.zones.get(z.kind)?.hero===hero))which='W'
      }else if(hero==='Kassadin'){
        if(ba&&a.attack.slot==='W')which='W';
        else if(contact('E'))which='E';
        else if(!ba&&qHit&&a.Q.dst===to&&!a.Q.hit&&!contact('R')&&(recent('Q')||time-a.Q.release<=2)){
          a.Q.hit=time;which='Q'
        }
      }else if(hero==='Blitzcrank'){
        // The mark can expire one simulation step before the OnMarkPulse
        // damage event. Keep its owner and due tick, never synthesize a Hit.
        const zap=this.marks.get(to)?.zap;
        if(ba&&dst?.marked&&zap?.owner!==key)
          mark(to,'zap',{owner:key,due:time+this.firstBolt});
        if(ba&&a.attack.slot==='E'){
          which='E';mark(to,'punch',{start:time,until:target.effects.stunned})
        }else if(contact('R'))which='R';
        else if(!ba&&qHit&&!a.Q.hit&&target.effects.stunned>time&&(recent('Q')||time-a.Q.release<=2)){
          a.Q.hit=time;a.Q.dst=to;which='Q'
        }else if(!ba&&zap?.owner===key&&Math.abs(time-zap.due)<=1){
          which='bolt';
          if(dst?.marked)zap.due=time+this.nextBolt;
          else delete this.marks.get(to).zap
        }
      }else if(hero==='Veigar'){
        if(target.champion){
          a.touched=time;
          if(key===id(f.me.id)&&f.me.ap>(this.lastAP??f.me.ap))a.gained=time
        }
        if(a.R?.dst===to&&!a.R.hit&&a.R.release!=null&&(recent('R')||time-a.R.release<=3)){
          a.R.hit=time;which='R'
        }else if(qHit&&(recent('Q')||time-a.Q.release<=2))which='Q'
      }
      if(which)pulse(hero,which,time,point,.46,{from:at(u.pos,76),target:to})
    }
    for(const [k,marks]of this.marks){
      const u=now.get(k);
      if(!u?.hp){this.marks.delete(k);continue}
      if(marks.wither&&tick>marks.wither.start&&u.effects.slowed<=tick)delete marks.wither;
      if(marks.curse&&!u.marked)delete marks.curse;
      if(marks.zap&&tick>marks.zap.due+2)delete marks.zap;
      for(const name of ['root','punch']){
        if(marks[name]&&(marks[name].until<=tick||u.effects.stunned<=tick))delete marks[name]
      }
      if(!Object.keys(marks).length)this.marks.delete(k)
    }
    const zones=new Map();
    for(const area of f.areas){
      if(!this.hasField(area))continue;
      const spec=this.zones.get(area.kind);
      const moving=spec.hero==='Amumu'||spec.hero==='Nasus'&&spec.slot==='R';
      const tag=[area.kind,area.team,area.until,moving?'':area.center.x,moving?'':area.center.y].join('/');
      const old=this.fields.get(tag);
      const ref=old??{spec,start:tick,burst:false};
      ref.area=area;zones.set(tag,ref)
    }
    for(const [key,record] of this.fields){
      if(zones.has(key)||record.spec.hero!=='Veigar'||record.spec.slot!=='W'||tick<record.area.until)continue;
      pulse('Veigar','fall',record.area.until-1,at(record.area.center,10),.62,{r:record.area.radius,ally:record.area.team===v.team})
    }
    this.fields=zones;
    this.shots=f.projectiles.slice();
    this.units=new Map(now);this.tick=tick;this.lastAP=f.me.ap
  }
};
