// World presentation consumes visible display samples only. No engine
// command, hidden objective timer or inferred hit is used by this layer.
globalThis.RiftWorld=(()=>{
  const step=RiftContent.tick_ms/1000;
  const key=id=>id==null?undefined:id.generation===1?id.slot:id.slot+':'+id.generation;
  const clamp=x=>Math.max(0,Math.min(1,x));
  const elapsed=(tick,start)=>Math.max(0,tick-start)*step;
  const crab=u=>u?.monster==='Scuttle'||u?.monster==='FirstScuttle';
  const herald=u=>u?.monster==='Herald'||u?.pet==='Mercenary';
  const dragon=u=>['Cloud','Mountain','Ocean','Infernal','Chemtech','Hextech','Elder'].includes(u?.monster);
  const horde=u=>u?.monster==='Grub'||u?.pet==='Voidmite';
  const wild=u=>crab(u)||herald(u)||dragon(u)||horde(u);
  const grubSwings=['attack','alternate','third','fourth'];
  const side=u=>u.team==='Blue'?'blue':'red';
  const born=new Map(RiftContent.jungle.monsters.map(m=>[m.kind,Math.ceil(m.initial/step)]));
  const group=u=>crab(u)?'crab':herald(u)?'herald':'dragon';
  const moving=u=>u.moving.x**2+u.moving.y**2>.05;

  class Tracker{
    constructor(){this.clear()}
    clear(){
      this.aims=new Map();this.mobs=new Map();this.collapses=new Map();
      this.bursts=[];this.cues=[];this.lastTick=null
    }
    sound(name,pos,tick,level,personal=false){
      this.cues.push({name,pos,tick,level,personal})
    }
    pulse(name,u,t,life,extra){
      if(this.bursts.length<64)this.bursts.push({name,p:u.pos,t,life,...extra})
    }
    update(f,shown,before,reset=false){
      if(reset)this.clear();
      this.cues.length=0;
      const tick=f.tick,sample=f.sampleTick??tick,prior=this.lastTick;
      this.lastTick=sample;
      const mine=key(f.me?.id);
      const now=new Map();
      for(const [id,u] of shown){
        if(!u.hp||!wild(u))continue;
        const state=this.mobs.get(id)??{kind:u.monster,phase:0};
        if(!this.mobs.has(id)&&prior!=null&&!u.pet){
          const spawn=born.get(u.monster);
          // Initial appearance is known only around the public first spawn.
          // Coming into vision later never starts a spawn or plays a cue.
          if(spawn>0&&prior<=spawn&&sample>=spawn&&sample<=spawn+5&&!u.target&&!moving(u)&&u.hp===u.max_hp){
            state.spawn=sample;
            if(!horde(u)){
              this.sound(group(u)+'-spawn',u.pos,sample,.11);
              this.pulse(group(u)+'-spawn',u,sample,1.02)
            }
          }
        }
        if(moving(u)||u.target||u.hp<u.max_hp)delete state.spawn;
        if(crab(u)&&moving(u)&&state.alert!=null&&elapsed(tick,state.alert)<10){
          if(state.flee==null||elapsed(tick,state.flee)>.5)
            this.sound('crab-flee',u.pos,sample,.095);
          state.flee=sample
        }
        now.set(id,state)
      }
      this.mobs=now;
      this.bursts=this.bursts.filter(b=>elapsed(tick,b.t)<b.life);
      for(const [site,b]of this.collapses){
        const fort=shown.get(b.id);
        if(elapsed(tick,b.start)>11.37||fort?.hp>0&&sample>b.start+1)this.collapses.delete(site)
      }
      for(const [id,a]of this.aims){
        const tower=shown.get(id),target=shown.get(a.target);
        if(!tower?.hp||!target?.hp||tick>a.until){
          this.aims.delete(id);continue
        }
        // A missile already in flight survives leaving range. End only
        // the beam/alert session so a subsequent acquisition warns again.
        if(Math.hypot(tower.pos.x-target.pos.x,tower.pos.y-target.pos.y)>
            tower.range+tower.radius+target.radius)a.departed=true
      }
      if(reset)return;
      for(const e of f.events){
        const id=key(e.source),dst=key(e.target),u=shown.get(id);
        // Only a confirmed death may need the last visible position.
        const victim=shown.get(dst)??(e.kind==='Death'?before.get(dst):null);
        const age=elapsed(tick,e.tick);
        if(e.kind==='Death'){
          if(victim?.kind==='Turret'&&before.get(dst)?.hp>0&&age<.7&&!this.collapses.has(victim.site)){
            const name=side(victim);
            this.collapses.set(victim.site,{id:dst,side:name,start:e.tick,p:victim.pos});
            this.sound('tower-'+name+'-fall',victim.pos,e.tick,.22)
          }else if(wild(victim)&&before.get(dst)?.hp>0&&age<.55){
            if(!horde(victim)){
              const family=group(victim);
              this.sound(family+'-death',victim.pos,e.tick,.2);
              this.pulse(family+'-death',victim,e.tick,crab(victim)?1.36:3.5)
            }
            this.mobs.delete(dst)
          }
          this.aims.delete(dst);
          continue
        }
        if(age>.5)continue;
        if(e.kind==='Basic'&&u?.kind==='Turret'){
          const old=this.aims.get(id);
          if(!u.hp||!victim?.hp||victim.kind!=='Hero'||!shown.has(dst)){
            this.aims.delete(id);continue
          }
          const same=old?.target===dst&&!old.departed&&old.until>=e.tick;
          const period=Math.ceil(1/(Math.max(.1,u.attack_speed)*step));
          const shot={target:dst,side:side(u),start:e.tick,until:e.tick+period+4,
            tier:same?Math.min(4,old.tier+1):1,site:u.site,personal:dst===mine,hit:false};
          this.aims.set(id,shot);
          if(!same&&shot.personal)this.sound('tower-alert',victim.pos,e.tick,.46,true);
          this.sound('tower-charge',u.pos,e.tick,.15);
          continue
        }
        if(e.kind==='Basic'&&wild(u)&&!crab(u)&&this.mobs.has(id)&&victim){
          const state=this.mobs.get(id);
          state.phase++;
          state.attack={start:e.tick,target:dst,phase:state.phase};
          delete state.spawn;
          state.alert=e.tick;
          if(!horde(u))this.sound(herald(u)?'herald-attack':u.monster.toLowerCase()+'-attack',u.pos,e.tick,.13);
          continue
        }
        // A real attack may remove only shield. The health delta is not
        // required for the attacker's impact, only for the victim's flinch.
        if(e.kind!=='Hit'||!victim)continue;
        const mob=this.mobs.get(dst);
        if(mob&&e.value>0){
          mob.alert=e.tick;
          delete mob.spawn;
          if(crab(victim)){
            this.pulse('crab-hit',victim,e.tick,.42)
          }
        }
        if(u?.kind==='Turret'&&victim.kind==='Hero'){
          const shot=this.aims.get(id);
          if(shot?.target===dst)shot.hit=true;
          this.pulse('tower-hit',victim,e.tick,.46,{side:side(u)});
          this.sound('tower-hit',victim.pos,e.tick,.18)
        }
        if(wild(u)&&!crab(u)){
          const state=this.mobs.get(id);
          if(state?.attack?.target===dst)state.attack.hit=e.tick;
          if(!horde(u))this.pulse(herald(u)?'slam':'breath',victim,e.tick,.47,{source:id,kind:u.monster});
          if(herald(u))this.sound('herald-hit',victim.pos,e.tick,.14)
        }
      }
      // Towers have no BasicRelease in the public protocol. Observe the
      // first matching missile, never convert a windup into a predicted shot.
      for(const p of f.projectiles){
        if(p.kind!=='Attack')continue;
        const id=key(p.owner),a=this.aims.get(id);
        if(!a||a.launch!=null||a.hit||a.target!==key(p.target))continue;
        a.launch=tick;
        this.sound('tower-launch',shown.get(id).pos,tick,.18)
      }
      for(const [id,a] of this.aims){
        const u=shown.get(id),v=shown.get(a.target);
        if(!u?.hp||!v?.hp){this.aims.delete(id);continue}
        if(u.windup>a.start&&key(u.target)===a.target)a.windup=u.windup;
        if(a.launch==null&&!a.hit&&sample>a.start+1&&!u.windup)this.aims.delete(id)
      }
      for(const [id,state]of this.mobs){
        const u=shown.get(id),a=state.attack;
        if(!a)continue;
        if(u.windup>a.start&&key(u.target)===a.target)a.windup=u.windup;
        if(!a.hit&&!u.windup&&sample>a.start+1&&(!a.windup||sample<a.windup))delete state.attack
      }
    }
    // Bind the authored windup to the published deadline. The real hit is
    // authoritative even when a buffered stream skips the windup snapshot.
    pose(u,id,actor,tick,anim,trigger){
      const state=this.mobs.get(id);
      if(!state)return {anim,trigger};
      if(crab(u)){
        if(u.effects.stunned>tick||u.effects.rooted>tick)return {anim:'stun'};
        if(moving(u))return {anim:state.alert!=null&&elapsed(tick,state.alert)<10?'flee':'walk'}
      }
      const a=state.attack;
      if(a&&!crab(u)){
        const smash=herald(u);
        const clip=horde(u)?grubSwings[(u.id.slot+a.phase-1)%(u.pet?2:4)]:
          smash&&a.phase%2===0?'alternate':'attack';
        const contact=horde(u)?.36:smash?.52:.82;
        const end=a.hit??a.windup;
        const time=end!=null&&tick>=end?contact+elapsed(tick,end):
          contact*clamp((tick-a.start)/Math.max(1,(end??a.start+11)-a.start));
        if(time<actor.clips[clip].duration&&(!moving(u)||!a.hit)){
          a.anim=clip;a.worldTime=time;
          return {anim,trigger:a}
        }
        delete state.attack
      }
      if(state.spawn!=null&&actor.clips.spawn){
        const age=elapsed(tick,state.spawn),length=actor.clips.spawn.duration;
        // The opening dragon cinematic starts high above the pit. The
        // creature is already targetable, so show only its landing.
        const time=dragon(u)?Math.max(0,length-5.9)+age*2:herald(u)?1.12+age*1.32:age;
        if(time<length){
          const pose=state.appear??={anim:'spawn'};
          pose.worldTime=time;
          return {anim,trigger:pose}
        }
        delete state.spawn
      }
      if(dragon(u)&&state.alert!=null&&elapsed(tick,state.alert)<5)anim='walk';
      if((herald(u)||u.monster==='Grub')&&state.alert!=null&&elapsed(tick,state.alert)<4&&!moving(u))anim='alert';
      return {anim}
    }
  }

  function script(name){
    return new Promise((resolve,reject)=>{
      const tag=document.createElement('script');
      tag.src='./client/assets/objectives/'+name+'.js';
      tag.onload=()=>{tag.remove();resolve()};
      tag.onerror=()=>{tag.remove();reject(Error(tag.src))};
      document.head.append(tag)
    })
  }
  let pending;
  async function load(){
    if(!pending)pending=(async()=>{
      await Promise.all(['manifest','collapse','world-effects'].map(script));
      for(const rig of Object.values(RiftBreakTracks)){
        const bytes=Uint8Array.from(atob(rig.data),c=>c.charCodeAt(0));
        const stream=new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'));
        rig.values=new Float32Array(await new Response(stream).arrayBuffer());
        if(rig.values.length!==rig.frames*rig.joints.length*12)throw Error('Incomplete Break3 pose data')
      }
      RiftModels.useWorldRigs(RiftWildRigs)
    })().catch(err=>{pending=null;throw err});
    await pending
  }

  class Player extends Tracker{
    constructor(view){
      super();this.view=view;
      this.pieces=new Map();
      this.muzzles=view.fortModels.map(fort=>fort.userData.muzzle?
        new THREE.Vector3().fromArray(fort.userData.muzzle).applyMatrix4(fort.matrixWorld):null)
    }
    async prepare(){
      if(this.brush||!globalThis.RiftSkillBrush)return;
      const {meta,rgba}=await RiftParticles.decode('roster-world');
      this.brush=RiftSkillBrush.Brush.create(this.view,meta,rgba,32768);
      this.brush.b.warm()
    }
    clear(){
      super.clear();
      if(this.pieces){
        for(const group of this.pieces.values())group.removeFromParent();
        this.pieces.clear()
      }
      if(this.brush){this.brush.reset();this.brush.b.flush()}
    }
    // Each piece uses the original vertex and index buffers of this map.
    // Break3 matrices are local to the actual site, including the Z mirror.
    fracture(site,b,age){
      const rig=RiftBreakTracks[b.side];
      const frame=Math.min(rig.frames-1,age*rig.rate),index=Math.floor(frame),f=frame-index;
      let group=this.pieces.get(site);
      if(!group){
        const src=RiftScene.pieces(b.side);
        if(!src)return;
        group=new THREE.Group();group.name='Break3 '+site;
        group.matrixAutoUpdate=false;
        group.matrix.copy(this.view.fortModels[site].matrixWorld);
        for(const joint of rig.joints){
          const part=src.get(joint).clone();
          part.matrixAutoUpdate=false;
          group.add(part)
        }
        this.view.scene.add(group);
        this.pieces.set(site,group)
      }
      const stride=rig.joints.length*12,v=rig.values;
      for(let j=0;j<group.children.length;j++){
        const p=group.children[j],a=stride*index+j*12,b=Math.min(index+1,rig.frames-1)*stride+j*12;
        const m=p.matrix.elements;
        for(let n=0;n<12;n++)m[(n%4)*4+(n>>2)]=v[a+n]+(v[b+n]-v[a+n])*f;
        if(age>10.36)m[13]-=clamp(age-10.36)*1.65;
        p.matrixWorldNeedsUpdate=true
      }
    }
    // Use the center of the real projectile for progress. Offset its visible
    // muzzle at launch, fading the offset to zero as it reaches the victim.
    projectile(p,owner,shot){
      const {at,dir}=RiftSkillBrush;
      const g=this.brush,dst=this.view.shown.get(key(p.target)),m=this.muzzles[owner.site];
      const flown=Math.hypot(owner.pos.x-p.pos.x,owner.pos.y-p.pos.y);
      const left=dst?Math.hypot(dst.pos.x-p.pos.x,dst.pos.y-p.pos.y):Math.max(0,owner.range-flown);
      const k=flown/Math.max(1,flown+left);
      const end=dst?at(dst.pos,92):at(p.pos,92);
      const point={x:p.pos.x+(m.x-owner.pos.x)*(1-k),y:m.y+(end.y-m.y)*k,
        z:p.pos.y+(m.z-owner.pos.y)*(1-k),...dir(end.x-m.x,end.z-m.z)};
      const name=shot.side+'_shot'+shot.tier;
      const path=Math.min(.63,flown/Math.max(1,p.speed));
      const back=1-Math.min(.53,180/Math.max(180,flown));
      const tail={x:m.x+(point.x-m.x)*back,y:m.y+(point.y-m.y)*back,z:m.z+(point.z-m.z)*back};
      const entries=g.fx[name];
      for(let i=0;i<entries.length;i++){
        const label=entries[i].name;
        if(/^trail/.test(label)&&flown>7)g.beam(name,i,point,tail,i%2?91:47,2.44,.24);
        else if(label.startsWith('misGeo'))g.model(name,i,point,RiftSkillBrush.forward(point,.84),1.27,.31);
        else if(label.startsWith('bigBright'))g.light(name,i,point,Math.max(60,entries[i].size[0]*1.28),1.15,.32,path*5);
        else if(label.startsWith('spark'))g.flecks(name,i,point,path,33,6,.96,39)
      }
    }
    tower(g,id,a,t){
      const v=this.view,u=v.shown.get(id),dst=v.shown.get(a.target),m=this.muzzles[a.site];
      if(!m||!dst?.hp||!u?.hp||a.departed)return;
      if(!v.effectVisible(u.pos,m.y,1040))return;
      const {at,pos}=RiftSkillBrush;
      const tip=at(dst.pos,94),dt=elapsed(t,a.start);
      // Repeated shots upgrade the authored charge layers. The HUD warning
      // sounds only once per acquisition, independent of the camera.
      const name=a.side+'_aim'+a.tier,wind=a.launch==null&&!a.hit;
      const ramp=clamp((t-a.start)/Math.max(1,(a.windup??a.start+6)-a.start));
      const bright=wind?.68+.82*ramp:clamp(1-elapsed(t,a.launch??a.start)/.32);
      const intensity=bright+.31;
      const sight=a.side+'_sight';
      g.beam(sight,0,m,tip,wind?11:7,wind?1:.58,.34);
      if(wind)g.beam(sight,1,m,tip,31,.32,.37);
      for(const [i,p]of g.fx[name].entries()){
        if(p.name.startsWith('PoolGlow'))g.light(name,i,m,287,intensity*.72,.4,t*.035);
        if(p.name.startsWith('flash')){
          g.light(name,i,m,214+82*ramp,1.43*intensity,.35);
          g.light(name,i,tip,101,.61+bright*.5,.36)
        }
        if(p.name==='littleray')for(let j=0;j<4;j++)
          g.quad(name,i,m,43,272,j*Math.PI/4+t*.014,intensity*.8,.4)
      }
      if(wind)g.floor(name,1,pos(tip,-83),237,.53,.25)
    }
    blast(g,b,age){
      const n=b.side+'_explode',dust=b.side+'_break',base=RiftSkillBrush.at(b.p,24);
      const core=RiftSkillBrush.pos(base,223),blue=b.side==='blue';
      // The two skins share the same sequence, with a slightly different
      // ordering of the debris and smoke emitters.
      const pop=age-g.fx[n][4].delay;
      if(pop<0){
        g.light(n,1,core,486,.68+age,.46,age*.39);
        g.light(n,2,core,582,age*.72,.39);
        for(let i=0;i<7;i++)g.quad(n,0,core,48,527,i*.87+age*.64,age,.29)
      }else if(pop<.69){
        const k=pop/.69;
        g.floor(n,4,base,385+803*k,1.32*(1-k),.36);
        g.light(n,3,core,803,1.26*(1-k),.37);
        g.light(n,5,core,490,1.46*(1-k),.32);
        g.light(n,6,core,537,1.5*(1-k*k),.42,k)
      }
      if(age>.69&&age<4.82){
        const k=clamp((age-.69)/4.13);
        g.quad(dust,0,base,566+330*k,332,0,1.21*Math.sin(k*Math.PI),k);
        for(let j=0;j<9;j++){
          const phase=clamp((age-.7-.18*j)/2.35);
          if(!phase||phase===1)continue;
          const theta=j*2.34,d=(.57+phase)*197;
          const q={x:base.x+Math.cos(theta)*d,y:base.y+92*phase,z:base.z+Math.sin(theta)*d};
          g.light(n,blue?7:8,q,177+193*phase,1.64*Math.sin(phase*Math.PI),phase,theta)
        }
      }
      if(pop>=0&&pop<1.8){
        const k=pop/1.8;
        for(let j=0;j<16;j++){
          const theta=j*2.47,d=(150+RiftParticles.noise(j)*303)*k;
          const q={x:core.x+Math.sin(theta)*d,y:core.y+625*k-971*k*k,z:core.z+Math.cos(theta)*d};
          const s=.054+.14*RiftParticles.noise(j+6);
          g.model(n,blue?9:10,q,RiftParticles.yaw(theta+k*17,s,s,s),1-k,.35)
        }
        g.flecks(n,blue?10:11,base,pop,285,35,1-k,348)
      }
    }

    river(g,u,state,actor,t){
      const {at,pos,bone,move}=RiftSkillBrush,{yaw}=RiftParticles;
      const base={...at(u.pos,7),dx:Math.sin(actor.lastHeading),dz:Math.cos(actor.lastHeading)};
      if(crab(u)&&moving(u)){
        const k=(t*step*2.4)%1;
        for(const hand of [-1,1]){
          const p=move(base,-22-38*k,0,hand*29);
          const size=.4+.39*k;
          g.model('crab_wake',0,p,yaw(hand*k,size,1,size),1.83*(1-k),.33);
          g.model('crab_wake',1,p,yaw(hand*k,1.07,.66,1.07),1.41*(1-k),.41)
        }
        if(state.alert!=null&&elapsed(t,state.alert)<9){
          for(const side of [-1,1])
            g.beam('crab_dash',side>0?1:0,move(base,0,7,side*22),move(base,-142,3,side*61),53,1.16);
          g.flecks('crab_dash',3,base,t*step,65,7,.86,42)
        }
      }else if(herald(u)){
        const p=bone(actor,base,'C_Buffbone_Glb_Head_Loc|Head',254);
        g.light('herald_eye',1,p,105,.59,.33,t*.022);
        g.light('herald_eye',3,p,72,.92,.41)
      }
    }
    effect(g,b,k){
      const {yaw}=RiftParticles,{at,pos}=RiftSkillBrush;
      const spot=at(b.p,12);
      if(b.name==='tower-hit'){
        g.b.foreground=true;
        g.burst(b.side+'_hit',[0,1,2,3,4,5],pos(spot,77),k,122,.94);
        g.b.foreground=false
      }else if(b.name.startsWith('crab-')){
        const birth=b.name==='crab-spawn',n=birth?'crab_spawn':'crab_splash';
        const s=.42+k*.96;
        g.model(n,birth?2:1,spot,yaw(0,s,.51,s),1.22*(1-k),.37);
        g.flecks(n,0,spot,k,85,11,1.32*(1-k),77);
        if(birth)g.floor(n,1,spot,228,1-k,k)
      }else if(b.name==='slam'){
        g.burst('herald_slam',[0,1,3,4,5,6,7,8,10],spot,k,170,1.14);
        g.model('herald_slam',2,spot,yaw(0,2.6,1,2.6),1-k,.26)
      }else if(b.name==='herald-death'){
        g.floor('herald_death',0,spot,562,1-k,.39);
        g.flecks('herald_burst',0,spot,k*3,173,27,1-k,303)
      }
    }
    draw(f,drawn){
      const t=f.tick,v=this.view,g=this.brush;
      for(const [site,root]of this.pieces)if(!this.collapses.has(site)){
        root.removeFromParent();this.pieces.delete(site)
      }
      for(const [site,b] of this.collapses){
        const age=elapsed(t,b.start);
        if(age>=1&&!b.shattered){
          b.shattered=true;
          if(age<1.19)this.sound('tower-shatter',b.p,t,.21)
        }
        this.fracture(site,b,age)
      }
      if(!g)return;
      g.reset();
      for(const b of this.collapses.values()){
        if(v.effectVisible(b.p,240,928))this.blast(g,b,elapsed(t,b.start))
      }
      for(const [id,state]of this.mobs){
        const actor=v.actors.get(id);
        if(actor?.root.visible&&actor.seen===v.frameNo)this.river(g,v.shown.get(id),state,actor,t)
      }
      // Only a visible shrine area can create the river sigil. Its authored
      // mesh is smaller than the fog-of-war sight radius.
      for(const z of f.areas){
        if(z.kind!==1||z.until<=t||!v.effectVisible(z.center,15,z.radius))continue;
        const tag='shrine_'+(z.team===v.team?'ally':'enemy'),p=RiftSkillBrush.at(z.center,11);
        const s=t*step,fade=clamp((z.until-t)*step);
        g.model(tag,0,p,RiftParticles.yaw(s*.54,1,1,1),1.44*fade,.31,{mult:true,u:s*.13});
        g.model(tag,1,p,RiftParticles.yaw(-s*.29,1,1,1),1.38*fade,.39,{mult:true,u:-s*.17});
        g.model(tag,2,p,RiftParticles.yaw(0,1,1,1),2.08*fade,.44);
        g.model(tag,4,p,RiftParticles.yaw(s*1.8,1.5,1,1.5),1.24*fade,.39);
        g.flecks(tag,3,p,s,229,20,1.61*fade,65)
      }
      g.b.foreground=true;
      for(const [id,a] of this.aims)this.tower(g,id,a,t);
      for(const p of f.projectiles){
        const id=key(p.owner),a=this.aims.get(id);
        if(p.kind!=='Attack'||!a||key(p.target)!==a.target||!this.muzzles[a.site])continue;
        if(v.effectVisible(p.pos,180,671))this.projectile(p,v.shown.get(id),a);
        drawn?.add(p)
      }
      g.b.foreground=false;
      for(const b of this.bursts)if(v.effectVisible(b.p,121,529))this.effect(g,b,elapsed(t,b.t)/b.life);
      g.b.flush()
    }
    overlay(f){
      const v=this.view,c=v.ctx;
      for(const a of this.aims.values()){
        const u=v.shown.get(a.target);
        if(!u||!a.personal||a.departed)continue;
        const flash=.6+.4*Math.cos(elapsed(f.tick,a.start)*13);
        const width=88+5*flash;
        const ink='rgba(255,74,45,'+(.49+.46*flash)+')';
        v.ring(u.pos,width,ink,1.9,'rgba(253,52,18,.09)');
        const p=v.actorPoint(u.pos.x,u.pos.y,5);
        if(p.z< -1||p.z>1)continue;
        const size=Math.abs(v.actorPoint(u.pos.x+width,u.pos.y,5).x-p.x);
        c.save();c.translate(p.x,p.y);c.scale(size,size*.76);c.fillStyle=ink;
        for(let i=0;i<4;i++){
          c.rotate(Math.PI/2);
          c.beginPath();c.moveTo(.84,0);c.lineTo(1.24,-.115);c.lineTo(1.24,.115);c.fill()
        }
        c.restore()
      }
      for(const b of this.bursts){
        if(b.name!=='breath')continue;
        const actor=v.actors.get(b.source);
        if(!actor?.root.visible||actor.seen!==v.frameNo)continue;
        const k=elapsed(f.tick,b.t)/b.life,joint=actor.root.getObjectByName('Jaw');
        if(!joint||k>=.8)continue;
        const tip=joint.getWorldPosition(v.handPoint);
        const a=v.project(tip.x,tip.z,tip.y),end=v.actorPoint(b.p.x,b.p.y,76);
        if(a.z>1||end.z>1)continue;
        // The simulator resolves dragon basic attacks on contact. Keep this
        // short burst tied to the jaw and actual recorded impact position.
        const ink=({Infernal:'#ff6319',Ocean:'#21d6c4',Mountain:'#e9a24c',Cloud:'#aaeaff',
          Chemtech:'#9bef48',Hextech:'#52adff',Elder:'#9bbcff'})[b.kind];
        const size=Math.max(.5,v.h/1080);
        c.save();c.globalCompositeOperation='lighter';c.globalAlpha=clamp(1-k/.8);
        c.translate(end.x,end.y);c.rotate(Math.atan2(a.y-end.y,a.x-end.x));
        const dx=Math.hypot(a.x-end.x,a.y-end.y)*(1-k);
        for(let i=0;i<2;i++){
          const w=(i?6:23)*size;
          const paint=c.createLinearGradient(0,0,Math.max(1,dx),0);
          paint.addColorStop(0,i?'#fff5ea':ink+'ba');paint.addColorStop(.42,i?'#fffbea87':ink+'8f');
          paint.addColorStop(1,ink+'00');
          c.fillStyle=paint;c.beginPath();c.moveTo(dx,0);c.lineTo(0,w);c.lineTo(0,-w);c.fill()
        }
        const r=(38+61*k)*size,pool=c.createRadialGradient(0,0,0,0,0,r);
        pool.addColorStop(0,'#fff7c9');pool.addColorStop(.34,ink+'bb');pool.addColorStop(1,ink+'00');
        c.fillStyle=pool;c.fillRect(-r,-r,r*2,r*2);c.restore()
      }
    }
  }
  return {Tracker,Player,load,wild,crab,dragon,herald}
})();
