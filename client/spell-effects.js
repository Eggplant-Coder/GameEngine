// Bind the skin0 visuals to the displayed Client frame. Spell effects never
// issue orders or advance a second simulation. Camera time may stand still.
globalThis.RiftSpellEffects=(()=>{
  const {Batch,decode,clamp,mix}=RiftParticles;
  const dt=RiftContent.tick_ms/1000;
  const key=id=>id==null?undefined:id.generation===1?id.slot:id.slot+':'+id.generation;
  const zoneId=z=>[z.kind,z.team,z.center.x,z.center.y,z.until].join('/');
  const height=(x,z)=>Ridge.grid.heightAt({x,y:z});
  const alive=u=>u?.hp>0;

  // Resample the actual path at particle birth time. An interpolated tip is
  // allowed only up to the displayed instant. Keep the observed turn point.
  function flight(p,track,tick,h){
    const path=track?.path??[],start=track?.start??tick,phase=track?.phase??start;
    const tip={x:p.pos.x,z:p.pos.y,y:h,dx:p.dir.x,dz:p.dir.y,tick};
    const age=(tick-phase)*dt,elapsed=(tick-start)*dt;
    const back=!!track?.inbound;
    function at(seconds){
      const target=tick-seconds/dt;
      let b=tip;
      for(let i=path.length-1;i>=0;i--){
        const a=path[i];
        if(a.tick<=target){
          const f=clamp((target-a.tick)/(b.tick-a.tick||1));
          return {x:mix(a.x,b.x,f),z:mix(a.z,b.z,f),dx:a.dx,dz:a.dz}
        }
        b=a
      }
      return b
    }
    return {...tip,age,elapsed,back,at,speed:p.speed,radius:p.radius,
      seed:(start*317+(p.owner?.slot??0)*67)|0}
  }

  function nearby(t,u,radius,through){
    const path=t.path,end=path.at(-1),prev=path.at(-2)??end;
    const x=u.pos.x-prev.x,z=u.pos.y-prev.z;
    const dx=end.x-prev.x,dz=end.z-prev.z;
    const a=clamp((x*dx+z*dz)/(dx*dx+dz*dz||1));
    if(Math.hypot(x-dx*a,z-dz*a)<=radius)return true;
    if(!(through>end.tick))return false;
    // Contact can remove the missile between two spectator samples. Bound
    // association to its last heading and the time *up to* the observed hit.
    // This extra segment is never appended to the displayed path.
    const reach=(through-end.tick)*dt*t.shot.speed;
    const f=Math.min(reach,Math.max(0,(x-dx)*end.dx+(z-dz)*end.dz));
    return Math.hypot(x-dx-f*end.dx,z-dz-f*end.dz)<=radius
  }

  class Player{
    constructor(view){
      this.view=view;this.packs=new Map();this.pending=new Map();
      this.reset()
    }
    get(name){return this.packs.get(name)}
    has(kind){return RiftEffects.isNativeShot(kind)&&this.packs.has(kind.split('.')[0])}
    async prepare(roster,script){
      const wanted=new Set(roster.map(v=>v.key));
      for(const [name,pack] of this.packs){
        if(!wanted.has(name.toLowerCase())){
          pack.batch.dispose();this.packs.delete(name)
        }
      }
      const tasks=[];
      for(const name of ['Ahri','Lux']){
        const hero=name.toLowerCase();
        if(!wanted.has(hero))continue;
        // Reserve ribbons and meshes before entering combat. A single Lux
        // can also shield multiple allies or root two separate targets.
        const count=roster.filter(h=>h.key===hero).length;
        const capacity=2048*count+(hero==='lux'?6144:2048);
        if(this.packs.has(name)){
          this.packs.get(name).batch.room(capacity,capacity*4);
          continue
        }
        if(!this.pending.has(name)){
          const job=async()=>{
            await Promise.all([script(hero+'-effects.js'),script('assets/effects/'+hero+'-spells.js')]);
            const {meta,rgba}=await decode(hero);
            const adapter=globalThis['Rift'+name+'Effects'];
            if(!adapter)throw Error('No particle bindings for '+name);
            const batch=new Batch(this.view,meta,rgba,capacity);
            this.packs.set(name,new adapter(batch))
          };
          this.pending.set(name,job().catch(error=>{
            console.warn(name+' 原皮特效載入失敗，保留基礎提示',error)
          }).finally(()=>this.pending.delete(name)))
        }
        tasks.push(this.pending.get(name))
      }
      await Promise.all(tasks)
    }
    reset(){
      this.last=null;
      this.casts=new Map();this.shields=new Map();this.controls=new Map();
      this.hits=[];this.pendingHits=[];this.priorUnits=new Map();this.areas=new Map();
      for(const p of this.packs.values())p.batch.reset()
    }
    warm(){for(const p of this.packs.values())p.batch.warm()}
    flush(){for(const p of this.packs.values())p.batch.flush()}
    shielded(u){return this.shields.has(key(u.id))&&this.packs.has('Lux')}
    shot(p,kind,h,tick,history){
      const [hero,slot]=kind.split('.'),pack=this.packs.get(hero);
      if(!pack)return false;
      const track=history.info(p);
      const state=flight(p,track,tick,h);
      pack.batch.foreground=true;
      pack.shot(slot,state);
      pack.batch.foreground=false;
      return true
    }
    field(z,tick){
      const p=this.packs.get('Lux');if(!p)return false;
      const start=this.areas.get(zoneId(z))?.start??tick;
      p.batch.foreground=true;
      p.zone(z,z.team===this.view.team,height(z.center.x,z.center.y),
        Math.max(0,(tick-start)*dt),(z.until-tick)*dt);
      p.batch.foreground=false;
      return true
    }
    burst(z,age){
      const p=this.packs.get('Lux');if(!p)return false;
      p.batch.foreground=true;
      p.nova(z,height(z.center.x,z.center.y),age);
      p.batch.foreground=false;return true
    }
    // A Hit doesn't contain a slot. Require the observed source plus a
    // spatially consistent flight, and corroborate control with an actual
    // change to the target's status. An ambiguous hit stays generic.
    observe(f,history){
      const v=this.view,tick=f.sampleTick,tracks=new Map(history.active);
      for(const [k,t]of history.prior)if(!tracks.has(k))tracks.set(k,t);
      const areas=new Map();
      for(const z of f.areas){
        if(RiftEffects.areaSpell(z)!=='Lux.E')continue;
        const id=zoneId(z);
        if(areas.has(id)){areas.set(id,{start:tick,z,source:null});continue}
        let record=this.areas.get(id);
        if(!record){
          // Zones lack an owner on the wire. Only a single, just-finished
          // visible E arriving at the centre can identify its caster.
          const arrivals=[];
          for(const [trackId,t] of history.prior){
            if(!t||t.spell!=='Lux.E'||t.shot.team!==z.team||history.active.has(trackId))continue;
            const end=t.path.at(-1),limit=t.shot.speed*dt*(tick-end.tick)+2;
            if(Math.hypot(end.x-z.center.x,end.z-z.center.y)<=limit)arrivals.push(t.shot.owner)
          }
          record={start:tick,z,source:arrivals.length===1?key(arrivals[0]):null}
        }
        areas.set(id,record)
      }
      for(const [id,u]of v.shown){
        if(!alive(u))continue;
        const prev=this.priorUnits.get(id);
        const cast=u.cast_pose;
        if(cast&&((u.champion==='Ahri'&&['Q','E'].includes(cast.slot))||
                  (u.champion==='Lux'&&cast.slot==='Q'))){
          const last=this.casts.get(id);
          if(!last||last.finish!==cast.finish)
            this.casts.set(id,{slot:cast.slot,finish:cast.finish,start:cast.start??tick,dir:cast.facing})
        }
        if(!prev||u.effects.shield<=prev.effects.shield||!this.packs.has('Lux'))continue;
        for(const t of tracks.values()){
          if(!t||t.spell!=='Lux.W'||u.team!==t.shot.team)continue;
          const margin=t.shot.radius+u.radius+t.shot.speed*dt;
          if(nearby(t,u,margin,tick)){
            this.shields.set(id,{start:tick,stacked:this.shields.has(id)});break
          }
        }
      }
      for(const e of f.events){
        if(e.kind!=='Hit'||!e.source||!e.target)continue;
        const id=key(e.target),source=key(e.source),u=v.shown.get(id),caster=v.shown.get(source);
        if(!alive(u)||!caster||caster.team===u.team)continue;
        const prev=this.priorUnits.get(id);
        const matches=[];
        for(const t of tracks.values()){
          if(!t||source!==key(t.shot.owner)||!this.has(t.spell))continue;
          if(t.spell==='Lux.W'||t.spell==='Lux.E')continue;
          const margin=t.shot.radius+u.radius+t.shot.speed*dt;
          if(!nearby(t,u,margin,Math.min(e.tick+1,tick)))continue;
          if(t.spell==='Lux.Q'&&!(u.effects.rooted>tick&&u.effects.rooted>(prev?.effects.rooted??0)))continue;
          if(t.spell==='Ahri.E'&&!(u.effects.stunned>tick&&u.effects.stunned>(prev?.effects.stunned??0)))continue;
          matches.push(t)
        }
        if(caster.champion==='Lux'&&this.packs.has('Lux')){
          for(const [zone,prior]of this.areas){
            if(areas.has(zone)||prior.source!==source)continue;
            const z=prior.z;
            if(z.team!==v.team||Math.hypot(z.center.x-u.pos.x,z.center.y-u.pos.y)>z.radius+u.radius)continue;
            matches.push({spell:'Lux.E',inbound:false})
          }
        }
        if(matches.length!==1)continue;
        const t=matches[0],start=e.tick;
        if(t.spell==='Lux.Q'||t.spell==='Ahri.E'){
          const field=t.spell==='Lux.Q'?'rooted':'stunned';
          this.controls.set(id,{kind:t.spell,start,until:u.effects[field],field})
        }
        if((t.spell==='Ahri.Q'||t.spell==='Ahri.E'||t.spell==='Lux.E')&&this.hits.length<24)
          this.hits.push({id,kind:t.spell,back:t.inbound,start})
      }
      this.areas=areas;this.priorUnits=new Map(v.shown)
    }
    begin(slice,history){
      for(const p of this.packs.values())p.batch.reset();
      const f=slice.frame,tick=f.tick,v=this.view;
      if(this.last!==slice.a||f.events.length){
        this.last=slice.a;
        // An event stamped N is emitted during the step from N to N+1.
        // Interpolation can deliver that event while the displayed status
        // is still the pre-hit sample. Retain only the notification until
        // the matching state is visible. Never inspect slice.b early.
        const events=[];
        for(const e of f.events)if(e.kind==='Hit')this.pendingHits.push(e);
        const pending=[];
        for(const e of this.pendingHits){
          if(e.tick>=f.sampleTick)pending.push(e);
          else if((f.sampleTick-e.tick)*dt<=.5)events.push(e)
        }
        this.pendingHits=pending;
        this.observe({...f,events},history)
      }
      const visible=u=>v.effectVisible(u.pos,height(u.pos.x,u.pos.y)+105,300);
      for(const [id,cast] of this.casts){
        const u=v.shown.get(id),age=(tick-cast.start)*dt;
        if(!alive(u)||age>1.6){this.casts.delete(id);continue}
        if(!visible(u))continue;
        const pack=this.packs.get(u.champion);
        if(pack)pack.cast(cast,u,v.actors.get(id),height(u.pos.x,u.pos.y),age,(tick-cast.finish)*dt)
      }
      for(const [id,shield] of this.shields){
        const u=v.shown.get(id);
        if(!alive(u)||!u.effects.shield){this.shields.delete(id);continue}
        if(visible(u))this.packs.get('Lux')?.shield(u,height(u.pos.x,u.pos.y),(tick-shield.start)*dt,shield.stacked)
      }
      for(const [id,s] of this.controls){
        const u=v.shown.get(id);
        if(!alive(u)||tick>=s.until||u.effects[s.field]!==s.until){this.controls.delete(id);continue}
        const age=(tick-s.start)*dt,left=(s.until-tick)*dt;
        if(visible(u))this.packs.get(s.kind.split('.')[0])?.control(u,height(u.pos.x,u.pos.y),age,left)
      }
      for(let i=this.hits.length-1;i>=0;i--){
        const hit=this.hits[i],u=v.shown.get(hit.id),age=(tick-hit.start)*dt;
        if(!alive(u)||age>.55){this.hits.splice(i,1);continue}
        if(visible(u))this.packs.get(hit.kind.split('.')[0])?.hit(hit,u,height(u.pos.x,u.pos.y),age)
      }
    }
  }
  return {Player,flight,nearby}
})();
