// Visible-state observer for the roster. Read the same delayed frame as
// the rigs. No controller calls or unobserved targets are used here.
globalThis.RiftRosterEffects=(()=>{
  const dt=RiftContent.tick_ms/1000;
  const maxPulses=80;
  const {Brush,at,dir,pos}=RiftSkillBrush;
  const {flight}=RiftSpellEffects;
  const id=h=>h==null?undefined:h.generation===1?h.slot:h.slot+':'+h.generation;
  const key=z=>[z.kind,z.team,z.center.x,z.center.y,z.until].join('/');
  const heroes=['Ashe','Garen','MasterYi','Ahri','Leona','Ezreal','Darius','Vi','Lux','Morgana'];
  const passive=key=>RiftContent.abilities.find(h=>h.key===key)?.spells[0].effects[0].basic_effects[0];
  const perseverance=passive('garen')?.ModifyStat.values,siphon=passive('morgana')?.Heal.amount.damage_dealt;
  const valid=u=>u?.hp>0;
  // Fractional level-up health can round to the cap at the next hit.
  const healed=(prior,u)=>prior&&prior.max_hp===u.max_hp&&u.hp-prior.hp>.001;
  const marked=new Set(['Darius','Vi','Lux','Leona','Ezreal']);
  const spell=(h,k)=>RiftContent.abilities.find(v=>v.key===h.toLowerCase()).spells['QWER'.indexOf(k)+1];
  const heading=(a,u)=>u.cast_pose?.facing?dir(u.cast_pose.facing.x,u.cast_pose.facing.y):
    {dx:Math.sin(a?.lastHeading??0),dz:Math.cos(a?.lastHeading??0)};
  const kinds=RiftRosterShots.kinds;
  class Player{
    constructor(view){
      this.view=view;
      this.packs=new Map();this.pending=new Map();
      this.reset()
    }
    async prepare(roster,script){
      await Promise.all(heroes.map(async hero=>{
        const slug=hero.toLowerCase(),tag='roster-'+slug,n=roster.filter(r=>r.key===slug).length;
        const old=this.packs.get(hero);
        if(!n){
          if(old){old.b.dispose();this.packs.delete(hero)}
          return
        }
        const cap=Math.min(60000,(n+1)*(hero==='Morgana'||hero==='Vi'?5120:3072));
        if(old){old.b.room(cap,4*cap);return}
        if(!this.pending.has(hero)){
          const job=async()=>{
            await script('assets/effects/'+tag+'.js');
            const {meta,rgba}=await RiftParticles.decode(tag);
            this.packs.set(hero,Brush.create(this.view,meta,rgba,cap))
          };
          this.pending.set(hero,job().catch(e=>console.warn(hero+' 原皮粒子包載入失敗',e))
            .finally(()=>this.pending.delete(hero)))
        }
        await this.pending.get(hero)
      }))
    }
    reset(){
      for(const g of this.packs.values())g.reset();
      this.actors=new Map();this.marks=new Map();this.pulses=[];
      this.previous=new Map();this.pendingHits=[];this.oldShots=[];
      this.zones=new Map();this.sight=new Map();
      this.last=null;this.lastTick=-1
    }
    warm(){for(const g of this.packs.values())g.b.warm()}
    flush(){for(const g of this.packs.values())g.b.flush()}
    has(name){return this.packs.has(name)}
    hasShot(kind){return this.packs.has(kinds[kind]?.[0])}
    hasField(kind){return (kind==='Leona.R'||kind==='Morgana.W')&&this.has(kind.split('.')[0])}
    shielded(u){
      return !!(u.effects.magic_shield&&this.marks.get(id(u.id))?.barrier||
        u.champion==='Vi'&&this.has('Vi')&&u.effects.shield&&this.actors.get(id(u.id))?.shield!=null||
        u.champion==='Garen'&&this.has('Garen')&&u.effects.shield&&this.actors.get(id(u.id))?.W)
    }
    // Mesh height only. Preserve the ground contact, path, camera center
    // and pick volumes supplied by the regular view.
    lift(k,tick){
      const knock=this.marks.get(k)?.knock;
      if(!knock)return 0;
      const x=(tick-knock.start)/(knock.finish-knock.start);
      return x>0&&x<1?4*x*(1-x)*192:0
    }
    shot(p,kind,h,tick,history){
      const g=this.packs.get(kinds[kind][0]),record=history.info(p);
      const s=flight(p,record,tick,h+(kind==='Hawk'?-122:24));
      s.path=record?.path;
      if(kind==='Ahri.W'&&p.owner){
        // Three auto-targeted flames can share a single simulation path.
        // Split only their birth offsets. The confirmed hit stays on the
        // observed target, with no change to the simulated projectile.
        const group=this.view.frame.projectiles.filter(q=>id(q.owner)===id(p.owner)&&
          q.kind?.Spell?.join('.')===kind&&q.pos.x===p.pos.x&&q.pos.y===p.pos.y);
        const state=this.actors.get(id(p.owner))?.W;
        if(group.length>1&&state?.sent!=null){
          const t=Math.max(0,(tick-state.sent)*dt);
          const a=group.indexOf(p)*Math.PI*2/group.length+(state.sent-state.start)*dt*3.4;
          const weight=RiftParticles.clamp(1-t/.235);
          s.x+=Math.cos(a)*103*weight;s.z+=Math.sin(a)*103*weight;
          s.y+=weight*(20+28*Math.sin(a*2));
          s.power=1/group.length+(1-1/group.length)*weight
        }
      }
      const t=record?s.age:tick*dt;
      RiftRosterShots.flight(g,kind,s,t)
    }
    field(kind,z,tick){
      const g=this.packs.get(kind.split('.')[0]);
      RiftRosterShots.area(g,kind,z,z.team===this.view.team,(tick-(this.zones.get(key(z))??tick))*dt,(z.until-tick)*dt)
    }
    solar(z,k){RiftRosterShots.solar(this.packs.get('Leona'),at(z.center,15),z.radius,k)}
    visible(p,r=420){return this.view.effectVisible({x:p.x,y:p.z},p.y,r)}
    pulse(hero,slot,start,target,point,life=.45,extra={}){
      if(!this.has(hero)||!point||this.pulses.length>=maxPulses)return;
      this.pulses.push({hero,slot,start,target,point,life,...extra})
    }
    landGuillotine(e,caster,victim){
      const pack=this.packs.get('Darius');
      if(!pack||!victim||victim.team===caster.team)return;
      // A crowded fight may already have filled the budget with minor hits.
      // Keep the existing bound and give the landing priority over one of them.
      if(this.pulses.length>=maxPulses){
        const index=this.pulses.findIndex(p=>p.slot!=='R');
        if(index>=0)this.pulses.splice(index,1)
      }
      // A ground impact owns a copy of the visible position. Never attach
      // its lifetime to the victim, who may disappear on this same tick.
      this.pulse('Darius','R',e.tick,null,at(victim.pos,78),pack.fx.r_tar_03[2].life,
        {source:id(e.source),from:at(caster.pos,80)})
    }
    // A mark in the public view contains a count but no champion key. Link
    // only a compatible hit on the same target. Discard ambiguous matches.
    notice(f,history){
      const v=this.view,now=f.sampleTick,units=v.shown;
      const fresh=new Map();
      for(const [k,u]of units){
        if(!u.champion||!valid(u)||!this.has(u.champion))continue;
        const hero=u.champion,last=this.previous.get(k);
        const a=this.actors.get(k)??{hero,lastDamage:null};
        const face=heading(v.actors.get(k),u);
        const pose=u.cast_pose;
        if(pose&&(a[pose.slot]?.start!==pose.start||a[pose.slot]?.end==null)){
          // A release on the same tick as a delayed windup can arrive
          // before the first pose sample, notably on Darius Q.
          const prior=a[pose.slot]?.start===pose.start?a[pose.slot]:null;
          a[pose.slot]={...prior,start:pose.start,end:pose.finish,point:at(u.pos),face,released:prior?.released??null}
        }
        if(last&&u.hp<last.hp-.01){a.lastDamage=now;delete a.regen}
        if(hero==='Garen'&&a.lastDamage!=null&&healed(last,u)){
          // The public frame has no passive bit. Measure the regular pulse
          // during suppression, then look for the level-scaled increment.
          const gain=u.hp-last.hp,bonus=u.max_hp*perseverance[u.level-1]/1000;
          if((now-a.lastDamage)*dt<8){
            if(gain<bonus)a.normalPulse=gain
          }else if(gain>=(a.normalPulse??0)+bonus*.85&&gain<=(a.normalPulse??bonus)+bonus*1.15)
            a.regen=now
        }
        if(hero==='Vi'){
          if(!u.effects.shield)delete a.shield;
          else if(last&&u.effects.shield>last.effects.shield)a.shield=now
        }
        if(hero==='MasterYi'&&u.seat===f.seat){
          if(a.stack===3&&f.me.stacks===0&&(a.basic&&(now-a.basic.tick)*dt<.45||
              f.events.some(e=>id(e.source)===k&&e.kind==='BasicRelease')))a.double=now;
          a.stack=f.me.stacks
        }
        if(hero==='Ezreal'&&u.seat===f.seat)a.stack=f.me.stacks;
        if(hero==='Ahri'&&u.seat===f.seat){
          if(a.stack>=8&&f.me.stacks===0&&healed(last,u))
            this.pulse(hero,'P',now,k,at(u.pos,76),.78,{minor:true});
          a.stack=f.me.stacks
        }
        if(u.dash&&!last?.dash)a.dash={point:at(last?.pos??u.pos,79),tick:now};
        if(!u.dash&&last?.dash)a.arrival=now;
        fresh.set(k,a)
      }
      this.actors=fresh;
      const events=[];
      for(const e of f.events){
        const k=id(e.source),a=fresh.get(k),u=units.get(k),target=id(e.target);
        if(e.kind==='Hit'||e.kind==='Death'){this.pendingHits.push(e);continue}
        // Release is delivered once on the display clock. Hit is delayed
        // until the next sample and is also emitted for ordinary bleeds.
        if(e.kind?.Release==='R'&&target!=null){
          const caster=u??this.previous.get(k);
          if(caster?.champion==='Darius')this.landGuillotine(e,caster,units.get(target)??this.previous.get(target))
        }
        if(!a||!u)continue;
        const face=heading(v.actors.get(k),u);
        const slot=e.kind?.Release??e.kind?.Channel;
        if(slot){
          const old=a[slot],casting=old&&(old.end===e.tick||old.start===e.tick);
          const active=casting?old:{start:e.tick,point:at(u.pos),face};
          active.target=target;
          if(e.kind.Channel)active.channel=true;
          else{active.released=e.tick;active.origin=at(u.pos);active.channel=false}
          a[slot]=active;
          if(a.hero==='Morgana'&&slot==='E'&&target!=null){
            const mark=this.marks.get(target)??{};
            mark.barrier={start:e.tick,owner:k};this.marks.set(target,mark)
          }
          if(a.hero==='Ezreal'&&slot==='E'){
            const previous=this.previous.get(k);
            const origin=old?.point??at(previous?.pos??u.pos);
            this.pulse('Ezreal','shift',e.tick,null,posUp(origin),.36)
          }
          if(a.hero==='Garen'&&slot==='R'&&valid(units.get(target)))
            this.pulse('Garen','R',e.tick,target,at(units.get(target).pos),.6)
        }
        if(e.kind==='Basic'){
          a.armed=u.attack_buff??this.previous.get(k)?.attack_buff??(u.garen_q_active?'Q':undefined)
        }
        if(e.kind==='BasicRelease'){
          const active=v.triggers.get(k)?.clip??a.armed;
          a.basic={tick:e.tick,slot:active,target};a.armed=null
        }
      }
      for(const shot of f.projectiles){
        if(shot.kind?.Spell?.[0]==='Ahri'&&shot.kind.Spell[1]==='W'){
          const state=fresh.get(id(shot.owner));
          if(state?.W)state.W.sent??=now
        }
      }
      // Vi's dash and slam are separate. A cancelled dash, a dash into
      // fog, or an unrelated stun must not lift an unconfirmed victim.
      for(const [k,a]of fresh){
        if(a.hero!=='Vi'||a.arrival!==now||a.R?.released==null||a.dash?.tick<a.R.released||
           a.Q?.released>a.R.released||(now-a.R.released)*dt>2.6)continue;
        const dst=a.R.target,unit=units.get(dst),prev=this.previous.get(dst),vi=units.get(k);
        if(!valid(unit)||!valid(prev)||unit.effects.stunned<=now||
           unit.effects.stunned===prev.effects.stunned||unit.team===vi.team||
           Math.hypot(unit.pos.x-vi.pos.x,unit.pos.y-vi.pos.y)>vi.radius+unit.radius+65)continue;
        const mark=this.marks.get(dst)??{};
        const end=Math.min(unit.effects.stunned,now+spell('Vi','R').stats.delay[0]/dt);
        mark.knock={owner:k,start:now,finish:end};
        this.marks.set(dst,mark)
      }
      // Apprehend has no damage event. Confirm actual displacement toward
      // the caster plus both status changes before showing the pull.
      for(const [k,a]of fresh){
        if(a.hero!=='Darius'||a.E?.released==null||(now-a.E.released)*dt>.42)continue;
        const caster=units.get(k);
        for(const [target,other]of units){
          const prev=this.previous.get(target);
          if(!valid(prev)||!valid(other)||other.team===caster.team||!other.champion||
            other.effects.stunned<=now||other.effects.slowed<=now)continue;
          const distance=p=>Math.hypot(caster.pos.x-p.x,caster.pos.y-p.y);
          if(distance(prev.pos)-distance(other.pos)<16||distance(prev.pos)>spell('Darius','E').stats.radius[0]+other.radius)continue;
          const mark=this.marks.get(target)??{};
          if(!mark.pull)this.pulse('Darius','E',now,target,at(other.pos,80),.32);
          mark.pull={owner:k,until:other.effects.stunned};
          this.marks.set(target,mark)
        }
      }
      // Fractional DisplayTick can deliver a notification one sample before
      // the status/HP change. Match only once the post-hit frame is visible.
      const pending=[];
      for(const e of this.pendingHits){
        if(e.tick>=now)pending.push(e);
        else if((now-e.tick)*dt<=.5)events.push(e)
      }
      this.pendingHits=pending;
      const ambiguous=new Map();
      for(const e of events){
        if(e.kind!=='Hit'||!marked.has(fresh.get(id(e.source))?.hero))continue;
        const target=id(e.target),k=id(e.source);
        if(!ambiguous.has(target))ambiguous.set(target,k);
        else if(ambiguous.get(target)!==k)ambiguous.set(target,null)
      }
      const handled=new Set();
      for(const e of events){
        const k=id(e.source),target=id(e.target),u=units.get(k),a=fresh.get(k);
        if(!a||!u||target==null)continue;
        const hero=a.hero,enemy=units.get(target),prior=this.previous.get(target);
        const center=enemy?.pos??prior?.pos;
        if(!center)continue;
        if(e.kind==='Death'){
          // A confirmed kill may remove its victim in the same snapshot.
          // Keep the already visible contact point, never the hidden unit.
          if(hero==='Garen'&&a.R?.target===target&&a.R.released===e.tick&&valid(prior)){
            const sword=this.pulses.find(p=>p.hero===hero&&p.target===target&&p.slot==='R'&&p.start===e.tick);
            if(sword)sword.target=null;
            else this.pulse(hero,'R',e.tick,null,at(center),.6)
          }
          if(hero==='Ahri'&&prior?.champion&&healed(this.previous.get(k),u))
            this.pulse(hero,'P',e.tick,k,at(u.pos,84),1.02,{from:at(center,95)});
          if(hero==='Darius'&&a.R?.target===target&&a.R.released===e.tick&&
             u.seat===f.seat&&(f.me.recasts>0||f.me.ready[3]<=now))a.refresh=now;
          continue
        }
        const stamp=[k,target,e.tick].join('/');
        if(handled.has(stamp))continue;
        handled.add(stamp);
        const basic=a.basic?.tick===e.tick&&a.basic.target===target;
        const recent=slot=>a[slot]?.released!=null&&(e.tick-a[slot].released)*dt<.42&&a[slot].released<=e.tick;
        const point=at(center,78),change=enemy?.marked!==(prior?.marked??0);
        const mark=this.marks.get(target)??{};
        const actual=valid(enemy)&&ambiguous.get(target)===k&&enemy.marked>0;
        if(actual&&(change||mark.source===k)&&marked.has(hero)){
          const projectile=this.oldShots.find(p=>id(p.owner)===k&&p.kind?.Spell?.[1]==='W');
          if(hero!=='Ezreal'||projectile||recent('W')){
            mark.hero=hero;mark.source=k;mark.start=e.tick;mark.count=enemy.marked
          }
        }
        if(hero==='Darius'&&actual&&enemy.marked>=5&&change)a.fullBleed=now;
        if(hero==='Darius'&&a.Q?.end===e.tick&&healed(this.previous.get(k),u))a.Q.heal=true;
        let slot=null;
        if(hero==='Ashe'&&valid(enemy)&&enemy.effects.slowed>now){
          mark.frost={owner:k,start:e.tick,until:enemy.effects.slowed};
          slot=enemy.effects.stunned>now?'R':this.oldShots.some(p=>id(p.owner)===k&&p.kind==='Volley')?'W':'BA'
        }else if(hero==='Garen'){
          if(enemy?.effects.silenced>now&&basic)slot='Q';
          else if(u.spin)slot='E'
        }else if(hero==='MasterYi'){
          if(a.Q?.released!=null&&(now-a.Q.released)*dt<=1.14&&!basic)slot='Q';
          else if(a.double!=null&&(now-a.double)*dt<.30&&!basic)slot='P'
        }else if(hero==='Leona'){
          if(basic&&enemy?.effects.stunned>now)slot='Q';
          // Zenith Blade damages units along its path, then roots the
          // last champion when the blade reaches the end of that path.
          else if(!basic&&this.oldShots.some(p=>id(p.owner)===k&&p.kind?.Spell?.[1]==='E'&&
              Math.hypot(center.x-p.pos.x,center.y-p.pos.y)<=p.radius+(enemy?.radius??70)+p.speed*dt*(1+now-this.lastTick)))slot='E';
          else if(enemy?.effects.stunned>now||enemy?.effects.slowed>now)slot='R';
          else if(a.W?.released!=null&&Math.abs((now-a.W.released)*dt-3)<.35){slot='W';a.W.hit=e.tick}
        }else if(hero==='Vi'){
          if(basic&&prior?.marked===2&&!enemy?.marked){
            this.pulse(hero,'W',e.tick,target,point,.44);
            mark.shred=e.tick
          }
          if(basic&&a.basic.slot==='E')slot='E';
          else if(!basic&&a.R?.target===target&&a.R.released!=null&&a.R.hit==null&&(now-a.R.released)*dt<2.6){
            slot='R';a.R.hit=e.tick;delete mark.knock
          }
          else if(!basic&&recent('Q'))slot='Q'
        }else if(hero==='Darius'){
          if(basic&&a.basic.slot==='W')slot='W';
          else if(a.Q?.end===e.tick)slot='Q'
        }else if(hero==='Morgana'){
          if(valid(enemy)&&enemy.effects.rooted>now&&enemy.effects.rooted!==prior?.effects.rooted){
            mark.bind={start:e.tick,until:enemy.effects.rooted};slot='Q'
          }
          if(a.R?.released===e.tick&&valid(enemy)&&enemy.effects.slowed>now){
            mark.tether={start:e.tick,owner:k}
          }else if(mark.tether?.owner===k&&enemy?.effects.stunned>now){
            delete mark.tether;slot='R'
          }
          const caster=this.previous.get(k);
          const expected=caster?Math.min(e.value*siphon,u.max_hp-caster.hp):0;
          const normalShot=this.oldShots.some(p=>p.kind==='Attack'&&id(p.owner)===k&&id(p.target)===target&&
            Math.hypot(p.pos.x-center.x,p.pos.y-center.y)<(enemy?.radius??70)+p.speed*dt*(1+now-this.lastTick));
          if(!basic&&!normalShot&&expected>.001&&healed(caster,u)&&u.hp-caster.hp>=expected-.01)
            this.pulse(hero,'P',e.tick,k,at(u.pos,66),.63,{follow:66})
        }else if(hero==='Lux'){
          if(a.R?.released===e.tick)slot='R';
          else if(this.oldShots.some(p=>p.kind==='Attack'&&id(p.owner)===k&&id(p.target)===target&&
              Math.hypot(p.pos.x-center.x,p.pos.y-center.y)<(enemy?.radius??70)+p.speed*dt*(1+now-this.lastTick)))slot='BA'
        }
        else if(hero==='Ahri'||hero==='Ezreal'){
          const shots=this.oldShots.filter(p=>id(p.owner)===k&&p.kind?.Spell&&
            Math.hypot(center.x-p.pos.x,center.y-p.pos.y)<=p.radius+(enemy?.radius??70)+p.speed*dt*(1+now-this.lastTick));
          const matches=new Set(shots.map(p=>p.kind.Spell[1]));
          if(matches.size===1)slot=shots[0].kind.Spell[1];
          if(hero==='Ahri'&&slot!=='W'&&slot!=='R')slot=null
        }
        if(valid(enemy)&&Object.keys(mark).length)this.marks.set(target,mark);
        if(slot){
          const kill=!valid(enemy)&&valid(prior)&&events.some(event=>event.kind==='Death'&&
            event.tick===e.tick&&id(event.source)===k&&id(event.target)===target);
          this.pulse(hero,slot,e.tick,kill?null:target,point,.4,{source:k,from:at(u.pos,80)})
        }
      }
      for(const [k,mark]of this.marks){
        const u=units.get(k);
        if(!valid(u)){this.marks.delete(k);continue}
        if(mark.hero&&u.marked===0){
          if(mark.hero==='Leona'||mark.hero==='Lux'||mark.hero==='Ezreal'){
            if(events.some(e=>id(e.target)===k&&e.kind==='Hit'))
              this.pulse(mark.hero,'proc',now,k,at(u.pos,85),.34)
          }
          delete mark.hero
        }
        if(mark.barrier&&now>mark.barrier.start&&!u.effects.magic_shield)delete mark.barrier;
        if(mark.frost&&u.effects.slowed<=now)delete mark.frost;
        if(mark.bind&&u.effects.rooted!==mark.bind.until)delete mark.bind;
        if(mark.tether){
          const owner=units.get(mark.tether.owner);
          if(!valid(owner)||now>=u.effects.slowed||(now-mark.tether.start)*dt>3.2||
            Math.hypot(owner.pos.x-u.pos.x,owner.pos.y-u.pos.y)>spell('Morgana','R').stats.tether[0]+u.radius+owner.radius)delete mark.tether
        }
        if(mark.pull&&(!valid(units.get(mark.pull.owner))||now>=mark.pull.until))delete mark.pull;
        if(mark.knock&&(!valid(units.get(mark.knock.owner))||u.effects.stunned<=now||now>=mark.knock.finish))delete mark.knock;
        if(mark.shred!=null&&(now-mark.shred)*dt>1.1)delete mark.shred;
        if(!mark.hero&&!mark.tether&&!mark.frost&&!mark.bind&&!mark.barrier&&!mark.pull&&!mark.knock&&!mark.shred)this.marks.delete(k)
      }
      const zones=new Map(),sight=new Map();
      for(const z of f.areas){
        const kind=RiftEffects.areaSpell(z);
        if(this.hasField(kind))zones.set(key(z),this.zones.get(key(z))??now);
        if(z.kind!==0||z.team!==v.team)continue;
        const old=this.sight.get(key(z));
        const hawk=this.oldShots.find(p=>p.kind==='Hawk'&&p.team===z.team&&
          Math.hypot(p.pos.x-z.center.x,p.pos.y-z.center.y)<p.speed*dt*(now-this.lastTick+1));
        if(old)sight.set(key(z),old);
        else if(hawk&&(z.until-now)*dt>1.5)sight.set(key(z),{p:at(z.center,18),start:now,until:z.until})
      }
      this.sight=sight;this.zones=zones;this.previous=new Map(units);this.lastTick=now;
      this.oldShots=f.projectiles.slice()
    }
    begin(slice,history){
      const v=this.view,f=slice.frame,tick=f.tick;
      for(const g of this.packs.values())g.reset();
      if(this.last!==slice.a||f.events.length){this.last=slice.a;this.notice(f,history)}
      for(const [k,a] of this.actors){
        const u=v.shown.get(k),actor=v.actors.get(k);
        if(!valid(u)||!actor||actor.seen!==v.frameNo)continue;
        const lift=this.lift(k,tick),p={...at(u.pos,lift),...heading(actor,u)};
        if(lift)actor.root.position.y=p.y;
        const g=this.packs.get(a.hero);
        if(g)RiftRosterBody.actor(g,a,p,actor,u,f,v)
      }
      for(const [k,m]of this.marks){
        const u=v.shown.get(k);if(!valid(u))continue;
        const p=at(u.pos);
        if(!this.visible(p,720))continue;
        RiftRosterBody.status(this.packs,m,p,u,f,v)
      }
      for(let i=this.pulses.length-1;i>=0;i--){
        const p=this.pulses[i],progress=(tick-p.start)*dt/p.life;
        if(progress>=1||p.target!=null&&!v.shown.has(p.target)){
          this.pulses.splice(i,1);continue
        }
        if(p.follow!=null)p.point=at(v.shown.get(p.target).pos,p.follow);
        if(progress<0||!this.visible(p.point))continue;
        RiftRosterBody.impact(this.packs.get(p.hero),p,progress)
      }
      const ashe=this.packs.get('Ashe');
      if(ashe)for(const obj of this.sight.values()){
        if(!this.visible(obj.p,800))continue;
        const age=(tick-obj.start)*dt;
        ashe.floor('e_tar_linger',0,obj.p,1040,.56,.38,age*.14);
        ashe.flecks('e_tar_linger',3,obj.p,age,385,17,.99,142);
        if(age<.48){
          ashe.burst('e_tar_explode',[0,2,3,4],pos(obj.p,125),age/.48,330);
          ashe.light('e_tar_explode',2,pos(obj.p,117),584,1.83*(1-age/.48),.28)
        }
      }
    }
  }
  const posUp=p=>pos(p,75);
  return {Player,spell,dt}
})();
