// Light Binding, Prismatic Barrier and Lucent Singularity, base skin.
// Trail offsets use the visible flight in world coordinates. Target effects
// are invoked separately by the status/impact observer.
globalThis.RiftLuxEffects=(()=>{
  const {clamp,mix,sample,color,size,tint,noise,TAU,RAD,yaw}=RiftParticles;
  const white=[1,1,1,1];
  const phase=(p,s)=>p.life>0?clamp(s/p.life):0;
  const light=(b,p,x,y,z,d,c,angle=0,opts)=>b.quad(p,x,y,z,d,d,angle,c,opts);
  const wrap=x=>x-Math.floor(x);
  // The authored lookup texture carries the spectral variation, including
  // the near-white centre that is revealed by several overlapping layers.
  function spectrum(b,p,x,power=1,saturation=.8){
    const c=b.ramp(p.lookup||p.mult,x);
    return [mix(1,c[0],saturation),mix(1,c[1],saturation),mix(1,c[2],saturation),power]
  }
  function rays(b,p,x,y,z,t,power,seed){
    const count=Math.min(12,Math.ceil(p.rate*p.life));
    for(let i=0;i<count;i++){
      const u=wrap(t/p.life+i/count),k=noise(i*13+seed),angle=TAU*k+t*.5;
      const d=p.size[1]*(.49+.46*noise(seed+i+7)),r=d*.413;
      b.quad(p,x-Math.sin(angle)*r,y+Math.cos(angle)*r*.56,z-Math.cos(angle)*r*.83,
        p.size[0]*.66,d,angle,color(p,u,power*Math.sin(Math.PI*u)))
    }
  }
  function ribbon(b,s,p,h,drift,gain,spread,reverse=false){
    const span=Math.min(s.age,p.life);
    if(span<=.005)return;
    const steps=Math.min(36,Math.max(4,Math.ceil(span*p.rate))),pts=[];
    const cap=p.tiling[0]||500;
    let dist=0,last;
    for(let i=0;i<=steps;i++){
      const k=i/steps,dt=k*span,a=s.at(dt),u=dt/p.life;
      if(last)dist+=Math.hypot(a.x-last.x,a.z-last.z);
      last=a;
      const uv=dist/cap;
      const rot=uv*4.8-s.age*3.2;
      const side=drift*Math.sin(uv*4.15)*Math.cos(rot);
      const lift=drift*Math.sin(uv*4.8)*Math.sin(rot);
      const fade=clamp(1-dist/(cap*1.28))*clamp(1-k*k);
      const c=color(p,Math.max(u,.055),gain*fade);
      const fine=p.name==='Trail_small';
      pts.push({x:a.x-side*a.dz,z:a.z+side*a.dx,y:h+lift,
        w:Math.max(.1,p.size[0]*sample(p,'scale',Math.max(u,.06))[0]*spread),
        u:clamp(uv),c,ramp:fine?.89-uv*.53+.049*Math.sin(s.age*6):
          p.name==='Trail'?(reverse?.84:1.21)-uv*.88:(reverse?.36:1.13)-uv*.85+s.age*.10})
    }
    if(dist>2)b.strip(p,pts,{mult:true,scatter:p.name==='Trail'?.32:.07})
  }
  function scattering(b,track,p,h,dtMax,seed,spec,brightness,spread){
    const r=p.rate,age=Math.min(track.age,dtMax);
    const first=Math.max(0,Math.ceil((track.age-age)*r)),last=Math.floor(track.age*r);
    for(let j=first;j<=last;j++){
      const k=j*19+seed,d=track.age-j/r,u=d/dtMax,pos=track.at(d);
      const angle=noise(k)*TAU,radius=spread*(.32+.73*noise(k+1))*(1-u*.25);
      const side=Math.cos(angle)*radius;
      const c=spectrum(b,spec,.08+.79*noise(k+2),brightness*(1-u)*(.52+.48*noise(k+3)),.86);
      const size=p.size[0]*(.48+.75*noise(k+4))*(1-.42*u);
      light(b,p,pos.x-side*pos.dz,h+radius*Math.sin(angle),pos.z+side*pos.dx,size,c,angle)
    }
  }

  class Lux{
    constructor(batch){this.batch=batch;this.data=batch.systems}
    shot(slot,s){
      if(slot==='Q')this.binding(s);
      else if(slot==='W')this.wand(s);
      else this.singularity(s)
    }
    binding(s){
      const b=this.batch,a=this.data.Q_mis,x=s.x,y=s.y+49,z=s.z,t=s.age;
      const dir=Math.atan2(-s.dz*.83,s.dx);
      const tail=1-.76*clamp((phase(a.Core3,t)-.69)/.26);
      const fog=a.Temp_GroundGlow3;
      b.quad(fog,x-s.dx*117,y-78,z-s.dz*117,fog.size[0]*2.35,fog.size[1]*2.35,
        Math.atan2(-s.dz,s.dx),color(fog,phase(fog,t),2.5),{ground:true});
      const body=a.Temp_GroundGlow2;
      b.quad(body,x-s.dx*128,y,z-s.dz*128,body.size[0]*2.37,body.size[1]*2,dir,
        color(body,phase(body,t),1.2),{mult:true,u:.36,su:.69,sv:-.18});
      ribbon(b,s,a.Trail_dark,y,-21,.69,1.13);
      ribbon(b,s,a.Trail5,y,-34,1.9,1.12);
      ribbon(b,s,a.Trail_small,y+17,79,2.36*tail,.85);
      ribbon(b,s,a.Trail_small1,y+15,77,1.45*tail,.69);
      scattering(b,s,a.hoop2,y,.45,s.seed,a.Left,1.40,64);
      scattering(b,s,a.Sparks_,y,.29,s.seed+37,a.Left1,1.46,48);
      // A second dim track stays on the ground below the bright head.
      const p=a.Left;
      for(let i=0;i<Math.min(38,Math.floor(s.age*p.rate*.55));i++){
        const dt=i/(p.rate*.55),q=s.at(dt),k=i+s.seed;
        const fade=Math.max(0,1-dt/.35);
        light(b,p,q.x,y-161,q.z+57+12*Math.sin(18*dt),p.size[0]*(.55+noise(k)*.40),
          spectrum(b,p,.39+.27*noise(k+1),fade*1.15*tail))
      }
      const core=a.Core3,sz=size(core,Math.min(.81,phase(core,t)));
      b.quad(core,x,y,z,sz[0]*1.51,sz[1]*1.61,dir,color(core,.45,1.38));
      const beam=a.END_Beam_ROTATING;
      for(let j=0;j<6;j++){
        const r=t*beam.spin[0]*RAD+j*TAU/6,shimmer=.86+.12*Math.sin(11*t+j);
        const c=spectrum(b,beam,.14+.68*noise(j+4),.58*shimmer,.73);
        b.quad(beam,x,y,z,beam.size[0]*1.65,beam.size[1]*.96,r,c)
      }
      rays(b,a.rays,x,y,z,t,1.25,s.seed);
      const aura=a.END_Ground_Core;
      light(b,aura,x,y,z,aura.size[0]*1.51,color(aura,.39,1.9),.14,
        {mult:true,u:.4-.19*t,su:.9,sv:.11});
      // Short orbits around the light, distinct from the ground motes.
      const orbit=a.Left1;
      for(let i=0;i<Math.round(orbit.rate*orbit.life);i++){
        const k=wrap(t/orbit.life+i*.381966),theta=TAU*(i*.713+t*.77);
        const r=orbit.size[0]*(.46+k*.88);
        const off=orbit.position[0]*.41*Math.sin(theta),up=r*Math.cos(theta);
        const c=spectrum(b,orbit,.12+.76*noise(i+6),1.42*Math.sin(Math.PI*k),.72);
        light(b,orbit,x+s.dz*off-s.dx*k*32,y+up,z-s.dx*off-s.dz*k*32,
          orbit.size[0]*(.49+.84*noise(i+31)),c)
      }
      light(b,core,x,y,z,127,color(core,.3,2.8*tail));
      const motes=a.Left1;
      light(b,motes,x,y,z,motes.size[0]*1.64,white);
      b.quad(beam,x-s.dx*12,y,z-s.dz*12,beam.size[0]*1.1,135,dir+Math.PI/2,white)
    }
    // The SKN is the invisible staff controller. Its SKL joint transforms,
    // emitter scale and native rotation supply both attachment points.
    ends(s,a,seconds){
      const p=a.ball3,bones=this.batch.meshes[p.mesh].joints,point=s.at(seconds);
      const rot=RAD*(p.angle[1]+p.spin[1]*(s.age-seconds));
      return p.bones.map(bone=>{
        const [x,y,z]=bones[bone],r=p.size[0]*(x*Math.cos(rot)+z*Math.sin(rot));
        return {x:point.x-point.dz*r,y:s.y+48+(x*Math.sin(rot)-z*Math.cos(rot))*p.size[0],
          z:point.z+point.dx*r}
      })
    }
    wand(s){
      const b=this.batch,a=s.back?this.data.W_mis_return:this.data.W_mis;
      const child=this.data[a.ball3.children[0].slice('Lux_'.length)];
      const points=this.ends(s,a,0),h=s.y+48;
      ribbon(b,s,a.Trail,h,15,3.45,1.28,s.back);
      if(a.Temp_GroundGlow1){
        const p=a.Temp_GroundGlow1;
        b.quad(p,s.x-s.dx*154,h,s.z-s.dz*154,p.size[0]*.89,p.size[1]*.51,
          Math.atan2(-s.dz*.83,s.dx),color(p,.35,.34),{mult:true,u:.31,su:.72,sv:.04})
      }
      const flash=a.Temp_GroundGlow;
      light(b,flash,s.x,h-36,s.z,flash.size[0],color(flash,phase(flash,s.age),.50));
      const line=a.Staff,shine=a.Staff1;
      for(const p of [line,shine]){
        const parts=[];
        for(let i=0;i<=10;i++){
          const f=i/10;
          parts.push({x:mix(points[0].x,points[1].x,f),y:mix(points[0].y,points[1].y,f),
            z:mix(points[0].z,points[1].z,f),w:p.size[1]*(p===line?.5:.93),
            u:f,c:color(p,.25,p===line?3.02:1.05)})
        }
        b.strip(p,parts)
      }
      const mote=child.hoop,spark=child.Sparks_3??child.Sparks_,prism=child.Core_White1;
      const trail=Math.min(s.age,spark.life);
      for(let i=Math.ceil((s.age-trail)*spark.rate);i<=Math.floor(s.age*spark.rate);i++){
        const delay=s.age-i/spark.rate,ends=this.ends(s,a,delay);
        for(let j=0;j<2;j++){
          const p=ends[j],n=i*7+j*3+s.seed,k=delay/spark.life;
          const r=mote.size[0]*(.46+noise(n)*.56);
          const c=spectrum(b,mote,.11+noise(n+1)*.75,.95*(1-k)**.7,.9);
          light(b,mote,p.x+(noise(n+2)-.5)*38,p.y+(noise(n+3)-.5)*38,p.z,r,c)
        }
      }
      for(const [j,end] of points.entries()){
        const {x,y,z}=end;
        const heart=child.Core2??child.Core,ball=child.ball1??child.ball;
        light(b,ball,x,y,z,ball.size[0]*2.85,spectrum(b,a.Trail,.38+.12*j,.49,.82));
        rays(b,child.rays,x,y,z,s.age,.89,s.seed+43*j);
        light(b,prism,x,y,z,prism.size[0]*1.84,color(prism,.5,1.74),s.age);
        light(b,heart,x,y,z,heart.size[0]*1.87,color(heart,.29,1.21),s.age*3.2);
        light(b,child.Core_White,x,y,z,child.Core_White.size[0]*2.92,
          color(child.Core_White,.35,1.67),-s.age*3.9);
        if(child.Core_White2)light(b,child.Core_White2,x,y,z,138,color(child.Core_White2,.3,.62))
      }
    }
    shield(u,base,age,stacked){
      const b=this.batch,a=this.data.W_tar_shield,x=u.pos.x,h=base+114,z=u.pos.y;
      const shell=a.Bubble,s=clamp(age/.145);
      const pulse=1-s,fade=stacked?.82:.76+.1*s;
      const d=shell.size[0]*2*(1+.077*pulse);
      const band=a['rainbow-up'],outer=a.Glow;
      const dark=a.Ground_glowshadow;
      b.quad(dark,x,base+4,z,d*1.4,d*1.23,0,color(dark,phase(dark,age),.47),{ground:true});
      // The two counter-scrolling bands are mapped on the real sphere.
      // Their texture contains four rows. One UV unit spans only one row.
      for(let i=0;i<2;i++){
        const p=i?a['rainbow-down']:band;
        const size=p.size[0]*d/144;
        const shift=.74+.086*Math.sin(TAU*(.13+p.scroll[1]*age));
        const a1=(i?.38:-.38)+Math.sin(age*.95)*.24;
        const cs=Math.cos(a1)*size,sn=Math.sin(a1)*size;
        b.model(p,x,h,z,[cs,sn,0,-sn,cs,0,0,0,size], [1,1,1,(.252+pulse*.08)*fade],
          {rows:4,cell:i?2:0,shift:shift-.28,scatter:.14})
      }
      b.foreground=true;
      light(b,shell,x,h,z,d*1.06,[1,1,1,.71*fade],.12,
        {mult:true,u:.24+shell.multScroll[0]*age*.28,su:.27,sv:-1.08,scatter:.14});
      light(b,shell,x,h,z,d*1.04,[1,1,1,.52*fade],-.21,
        {mult:true,u:.06+shell.multScroll[0]*age*.28,su:.3,sv:-1.04,scatter:.11});
      const ring=a.outer_ring_proc2,glow=.47+.68*pulse;
      light(b,shell,x,h,z,d*1.04,[1,1,1,.6+1.12*pulse],0);
      light(b,outer,x,h,z,d*1.43,color(outer,.36,glow),0);
      light(b,ring,x,h,z,d*1.26,color(ring,.43,1.7+glow),0);
      b.foreground=false;
      if(age<.5){
        const sparks=a.BasicBurst,k=age/.5;
        for(let i=0;i<12;i++){
          const angle=i*2.41,r=d*.49+34*k;
          light(b,sparks,x+r*Math.cos(angle),h+r*Math.sin(angle)*.62,z-r*Math.sin(angle)*.8,
            18,color(sparks,k,1-k),angle)
        }
      }
    }
    control(u,base,age,left){
      const b=this.batch,a=this.data.Q_tar,x=u.pos.x,z=u.pos.y;
      const power=clamp(left*7),phase=wrap(age*.9);
      const y0=base+8,y1=base+223;
      for(const p of [a.up_glow,a.up_glow1]){
        const y=p===a.up_glow?y0:y1,s=p.size,rot=p.angle[1]+p.spin[1]*age;
        b.model(p,x,y,z,yaw(rot*RAD,s[0],(p===a.up_glow?1:-1)*(y1-y0)/139.5,s[2]),
          color(p,.27,power*.92),{mult:!!p.mult})
      }
      for(const [i,y]of [y0,y1].entries()){
        const p=i?a.orbitcap1:a.orbitrunes;
        const edge=i?a.fireCircleTimer1:a.fireCircleTimer,glow=i?a.Constelations1:a.Constelations;
        const s=edge.size[0],angle=RAD*(edge.angle[1]+p.spin[1]*age);
        b.model(edge,x,y,z,yaw(angle,s,1,s),color(edge,.44,power*.44),{mult:true,su:0,sv:1});
        b.model(glow,x,y,z,yaw(-angle,glow.size[0]*.72,1,glow.size[0]*.72),
          color(glow,.43,power*.42),{mult:true,su:0,sv:1});
        const c=spectrum(b,p,.47+.04*Math.sin(phase*TAU),power*1.15,.87);
        b.quad(p,x,y,z,244,244,angle,c,{ground:true});
        b.quad(p,x,y,z,223,223,-angle,[c[0],c[1],c[2],power*.85],{ground:true})
      }
      const bar=a.bars;
      for(let i=0;i<12;i++){
        const angle=(i/12)*TAU+age*.35;
        const c=spectrum(b,bar,.22+noise(i)*.46,power*(1.15+.49*Math.sin(i+phase*TAU)));
        const r=bar.offset[0],t=wrap(phase+i*.41);
        const px=x+Math.cos(angle)*r,pz=z+Math.sin(angle)*r;
        b.quad(bar,px,(y0+y1)/2,pz,16,(y1-y0)*1.35,0,c,{cols:2,rows:2,cell:i%2?2:3});
        light(b,a.energy_Float,px,y0+(y1-y0)*t,pz,19,c)
      }
      if(age<.4)light(b,a.blastring,x,base+100,z,260,color(a.blastring,age/.4,1-age/.4))
    }
    cast(cast,u,actor,base,age,release){
      if(release>.19||!cast.dir)return;
      const p=this.data.Q_cas,k=clamp(age/.45),x=u.pos.x+cast.dir.x*60,z=u.pos.y+cast.dir.y*60;
      light(this.batch,p.Flash2,x,base+97,z,p.Flash2.size[0]*1.3,color(p.Flash2,k,.5));
      rays(this.batch,p.rays,x,base+97,z,age,.46,u.id.slot)
    }
    singularity(s){
      const a=this.data.E_mis,b=this.batch,t=s.age,x=s.x,y=s.y+53,z=s.z;
      const k=clamp(t/.86),angle=Math.atan2(-s.dz*.83,s.dx);
      const g=a.Temp_GroundGlow1;
      b.quad(g,x,y,z,g.size[0]*1.16,g.size[1]*.94,angle,color(g,k,.62),
        {mult:true,u:.4+k*.18,su:.73,sv:.19});
      light(b,a.glow,x,y,z,a.glow.size[0]*1.95,color(a.glow,.55,.23),angle);
      rays(b,a.rays,x,y,z,t,.55,s.seed);
      const spin=a.Spinners;
      for(let j=0;j<4;j++){
        const age=wrap((t-j/spin.rate)/spin.life);
        const phi=(spin.angle[0]+(t-j*.018)*spin.spin[0])*RAD,sz=size(spin,age);
        const cs=Math.cos(phi),sn=Math.sin(phi),dx=s.dx,dz=s.dz;
        // Slash is an XZ crescent. Its 90 degree birth roll places the
        // open side behind the light; rotate it about the flight axis.
        const mat=[-dx*sz[0],0,-dz*sz[0],-dz*cs*sz[1],-sn*sz[1],dx*cs*sz[1],
          -dz*sn*sz[2],cs*sz[2],dx*sn*sz[2]];
        const c=tint(color(spin,.47,.9-j*.19),spectrum(b,spin,.38+.11*j));
        b.model(spin,x+dx*23,y,z+dz*23,mat,c,{cols:spin.cells[0],rows:spin.cells[1],cell:j})
      }
      const p=a.Core_Glow;
      b.quad(p,x,y,z,p.size[0]*.73,p.size[1]*1.98,angle,color(p,k,1.68));
      light(b,a.Core_Glow1,x,y,z,128,color(a.Core_Glow1,k,.46));
      light(b,a.LaunchFlash,x,y,z,65,color(a.LaunchFlash,k,.58),angle+t*1.7);
      b.quad(g,x,y,z,365,262,angle,color(g,k,1.16),{mult:true,u:.23,su:.52,sv:-.44});
      scattering(b,s,a.motes,y,.44,s.seed,spin,.7,44)
    }
    zone(zone,ally,h,t,left){
      const b=this.batch,a=ally?this.data.E_tar_aoe_green:this.data.E_tar_aoe_red;
      const x=zone.center.x,z=zone.center.y,y=h+128,r=zone.radius;
      const edge=a.teamring_circle1??a.teamring_circle,d=r*2;
      const edgeScale=r/30.55;
      // The displayed radius, including the team-specific texture, comes
      // from the visible area record. Never use the vision-only circle.
      b.model(edge,x,h+7,z,yaw(0,edgeScale,0,edgeScale),
        color(edge,.47,ally?1.36:1.12));
      const k=Math.min(.88,(t+.13)/a.LaunchFlash.life),ending=clamp((.24-left)/.24);
      const wash=a.Temp_GroundGlow2;
      b.quad(wash,x,h+6,z,d*1.26,d*1.3,t*.53,color(wash,.36,.54),
        {ground:true,mult:true,u:.25+t*.17,su:1,sv:-.54});
      const g=a.Glow_Center;
      b.quad(g,x,h+8,z,d,d,-t*.3,color(g,.31,.69),
        {ground:true,mult:true,u:.14+t*.11,su:.79,sv:.32});
      const halo=a.LaunchFlash2;
      light(b,halo,x,y,z,halo.size[0]*1.17,color(halo,k,.13),t*.31);
      const spark=a.sparks;
      for(let i=0;i<Math.round(spark.rate*.75);i++){
        const u=wrap(t/spark.life+i*.618),k=19*i+4;
        const angle=noise(k)*TAU+t*.25,dist=r*(.28+.6*noise(k+1));
        const c=spectrum(b,g.mult?g:wash,noise(k+2),.92*Math.sin(Math.PI*u),.88);
        const p=a.motes??a.WaveRight;
        light(b,p,x+dist*Math.cos(angle),h+28+u*61,z+dist*Math.sin(angle),
          spark.size[0]*(.75+.74*noise(k+3)),c)
      }
      const p=a.LaunchFlash,glow=a.Temp_GroundGlow;
      light(b,glow,x,y,z,glow.size[0]*.62,color(glow,.42,.43));
      light(b,p,x,y,z,166+16*Math.sin(6*t),color(p,k,.83+ending),t*p.spin[0]*RAD);
      light(b,a.LaunchFlash1,x,y,z,140,color(a.LaunchFlash1,k,.52),t*.52);
      light(b,p,x,y,z,72,color(p,.47,1.1),-.76*t);
      const core=a.Glow_Center1;
      light(b,core,x,y,z,core.size[0]*1.1,color(core,.25,1.26),t,
        {mult:true,u:.39,su:.25,sv:.16});
      rays(b,a.rays1??a.rays,x,y,z,t,1.7,17)
    }
    hit(hit,u,base,age){
      const p=this.data.E_tar_hit.flash;
      if(age<0||age>=p.life)return;
      const t=phase(p,age),d=size(p,t);
      this.batch.quad(p,u.pos.x,base+100,u.pos.y,2*d[0],2*d[1],age*p.spin[0]*RAD,color(p,t))
    }
    nova(zone,base,k){
      const a=this.data.E_tar_nova,b=this.batch,x=zone.center.x,z=zone.center.y;
      const r=zone.radius,d=(.15+.9*Math.sqrt(k))*r*2;
      const c=color(a.Flame_Shockwave,k,.62*(1-k));
      b.quad(a.Flame_Shockwave,x,base+14,z,d,d,k*1.2,c,{ground:true,fade:k*.76});
      light(b,a.flash,x,base+86,z,d*.84,color(a.flash,.27,1-k));
      light(b,a.CenterFlare,x,base+122,z,365,color(a.CenterFlare,.28,(1-k)**2));
      for(let i=0;i<25;i++){
        const theta=i*2.4,dist=d*(.29+.19*noise(7*i));
        light(b,a.motes_RAINBOW,x+Math.cos(theta)*dist,base+35+k*90,z+Math.sin(theta)*dist,
          35*(1-k),color(a.motes_RAINBOW,.38,1-k))
      }
    }
  }
  return Lux
})();
