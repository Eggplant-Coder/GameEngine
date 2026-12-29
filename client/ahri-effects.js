// Ahri skin0. The flight clock drives the existing missile and impact
// systems. Dimensions below are in world units, not screen pixels.
globalThis.RiftAhriEffects=(()=>{
  const {clamp,mix,sample,color,size,noise,TAU,RAD,yaw}=RiftParticles;
  const life=(p,age)=>clamp(age/p.life);
  const along=(s,a=0)=>Math.atan2(-s.dz*.83,s.dx)+a;
  function dot(b,p,x,y,z,d,c,k=0){
    b.quad(p,x,y,z,d,d,k,c)
  }

  // Sampling along the displayed path lets each ribbon keep its own width,
  // drift, UV tiling, erosion and lifetime as the orb turns and accelerates.
  function ribbon(b,p,s,h,side,gain,charm=false){
    const age=Math.min(s.age,p.life);
    if(age<.008)return;
    const n=Math.max(4,Math.min(48,Math.ceil(age*p.rate))),pts=[];
    const cap=p.tiling[0]||600;
    const phase=side*1.83+s.age*(p.spin[0]*RAD+3.2);
    let length=0,last;
    for(let j=0;j<=n;j++){
      const delay=j*age/n,u=delay/p.life,k=clamp(j/n),a=s.at(delay);
      if(last)length+=Math.hypot(a.x-last.x,a.z-last.z);
      last=a;
      const scale=sample(p,'scale',u)[0],w=p.size[0]*scale;
      const angle=phase-5.6*u;
      const speed=Math.min(1,length/175),drift=delay*(p.velocity[0]+.5*p.accel[0]*delay);
      let lateral=drift*.58+Math.sin(angle)*speed*(side?18:9);
      let lift=(p.velocity[1]*delay+p.accel[1]*delay*delay*.5)*.38+speed*14*Math.cos(angle);
      let half=w*(p.mult?.63:.68),tip=0;
      if(s.back&&side!==0){
        const arc=Math.sin(clamp(length/294)*Math.PI),bend=Math.sin(s.age*9-u*4.8);
        if(p.mult){
          lateral=Math.sign(side)*(76*arc+12)+bend*9;
          lift=14*bend;half=w*.52
        }else{
          lateral=side*(14+13*arc)+bend*6;
          lift=length*.225+Math.sin(length*.18-s.age*31)*1.6;half=w*.38
        }
      }else if(charm){
        // Ribbon roots sit on different parts of the rotating heart. Their
        // relative offsets evolve with particle age and stay on the path.
        const lane=side===2?-1:side;
        lateral=lane*(62*Math.cos(u*5+s.age*7)+14)+drift*.59;
        lift=lane*42*Math.sin(u*5+s.age*6)+lift*.68;
        half*=1.53;
        tip=side===2?34:0;
        if(side===2){half=w*.46;lift*=.42;lateral*=.57}
      }
      const alpha=gain*(1-k*k)*clamp(length/16+(charm?.64:.21));
      const c=color(p,Math.max(u,charm?.14:s.back?.125:.052),alpha);
      const textureCoord=clamp(length/cap+(charm?.23:.16));
      pts.push({x:a.x-a.dz*lateral+tip*a.dx,y:h+lift,z:a.z+a.dx*lateral+tip*a.dz,
        w:half,u:textureCoord,c,fade:sample(p,'fade',u)})
    }
    if(length>3)b.strip(p,pts,{fade:0,feather:p.feather})
  }

  // Only emit at positions already seen. Stagger the particles on a stable
  // birth grid, independent of the browser's frame rate and pause duration.
  function births(p,s,rate,draw){
    const first=Math.max(0,Math.ceil((s.age-p.life)*rate)),last=Math.floor(s.age*rate);
    for(let i=first;i<=last;i++){
      const age=s.age-i/rate;
      draw(s.at(age),age,age/p.life,s.seed+i*19)
    }
  }
  function ringMesh(b,p,s,h,age){
    const t=life(p,age),v=size(p,t),theta=Math.atan2(s.dx,s.dz)+Math.PI;
    const sx=v[0]*.43,sy=v[1]*.43,sz=v[2]*.43;
    b.model(p,s.x,h,s.z,yaw(theta,sx,sy,sz),color(p,t,.48))
  }

  class Ahri{
    constructor(batch){this.batch=batch;this.data=batch.systems}
    shot(slot,s){
      if(slot==='Q')this.orb(s);
      else this.charm(s)
    }
    orb(s){
      const b=this.batch,back=s.back,a=back?this.data.Q_mis_02:this.data.Q_mis;
      const age=Math.max(.04,s.age),x=s.x,z=s.z,h=s.y+35;
      const dir=along(s),base=back?a.GroundLight:a.GroundDarkness;
      const core=back?a.Inner_Darkness4:a.Inner_Darkness;
      const t=life(core,age);
      const raw=size(core,t);
      // Birth scale is a half extent. The elongated axis follows the actual
      // flight vector. Keep the squash before the native PreSwap flash.
      const width=back?Math.max(106,raw[1]*1.82):119+.91*Math.max(0,raw[1]-60);
      const height=back?Math.max(110,raw[0]*1.86):Math.min(101,raw[0]*2.24);
      const pulse=back?0:clamp((age/a.PreSwap.life-.27)/.13);
      const offset=back?38:102;
      b.quad(base,x-s.dx*offset,h-85,z-s.dz*offset,base.size[0]*1.8,base.size[1]*1.64,
        Math.atan2(-s.dz,s.dx),color(base,life(base,age),back?.55:1.22),{ground:true});
      const wash=a.OverlayGlow;
      dot(b,wash,x,h,z,wash.size[0]*2,color(wash,life(wash,age),back?.41:1.45));
      if(back){
        dot(b,a.Inner_Light1,x,h,z,300,color(a.Inner_Light1,life(a.Inner_Light1,age),.88));
        if(s.age<a.Flash.life){
          const k=s.age/a.Flash.life;
          dot(b,a.Flash,x,h,z,a.Flash.size[0]*(1.15+k),color(a.Flash,k,.34))
        }
      }
      const glow=a.Inner_Light3;
      dot(b,glow,x,h,z,glow.size[0]*2.4,color(glow,life(glow,age),1.24));
      if(back){
        b.quad(core,x-115*s.dx,h,z-115*s.dz,433,155,dir,color(core,t,.41));
        b.quad(glow,x-75*s.dx,h,z-75*s.dz,304,104,dir,color(glow,.32,1.38))
      }
      const ribbons=back?[a.Trail2,a.Trail3,a.Trail4,a.Trail5,a.Trail6]:
                         [a.Trail2,a.Trail3,a.Trail4,a.Trail7,a.Trail8];
      for(let i=0;i<ribbons.length;i++){
        ribbon(b,ribbons[i],s,h,[0,1,-1,2,-2][i],back?[.45,1.48,1.49,.46,.42][i]:
          [.48,.51,.43,.35,.27][i]*(1-pulse*.65))
      }
      const indic=a.Indicator,sz=size(indic,life(indic,age));
      b.model(indic,x-62*s.dx,h-24,z-62*s.dz,yaw(Math.atan2(s.dx,s.dz)+Math.PI,sz[0]*.67,sz[1],sz[2]*.68),
        color(indic,life(indic,age),.79),{fade:sample(indic,'fade',life(indic,age))});
      ringMesh(b,back?a.Temp_Mesh1:a.Temp_Mesh3,s,h,age);
      b.quad(core,x,h,z,width,height,dir,color(core,t,1));
      const sphere=back?a.DISSOLVE_SPHEREb:a.Dissolve_SPHERE;
      const tt=life(sphere,age),sx=width*.046,sy=height*.047;
      const dx=s.dx,dz=s.dz;
      const cos=Math.cos(age*4.1),sin=Math.sin(age*4.1);
      const basis=[dx*sx,0,dz*sx, -dz*sy*sin,sy*cos,dx*sy*sin, -dz*sy*cos,-sy*sin,dx*sy*cos];
      b.model(sphere,x,h,z,basis,color(sphere,tt,back?1.6:.94),
        {cull:back,fade:sample(sphere,'fade',tt+(back?0:.044)),v:sphere.scroll[1]*age});
      if(back){
        const g=a.Inner_Light6,o=a.Inner_Light7;
        b.quad(g,x,h,z,width*1.05,height*1.03,dir,color(g,t,1.42),{mult:true,v:age*.7});
        b.quad(o,x,h,z,width*1.04,height,dir,color(o,t,1.05));
        b.quad(o,x-27*s.dx,h,z-27*s.dz,width*1.17,height*.54,dir+.12,color(o,t,.68));
        // Short burst of native motes remains at the observed turn.
        if(s.age<a.sparkles_burst.life){
          const p=a.sparkles_burst,origin=s.at(s.age),k=s.age/p.life;
          for(let i=0;i<Math.round(p.rate*.31);i++){
            const seed=s.seed+73*i,phi=TAU*noise(seed),r=(40+145*noise(seed+1))*Math.sqrt(k);
            const d=p.size[0]*(.36+noise(seed+2)*.77)*(1-k);
            dot(b,p,origin.x+r*Math.cos(phi),h+55*k,origin.z+r*Math.sin(phi),d,color(p,k,.82))
          }
        }
      }else{
        const p=a.PreSwap;
        b.quad(p,x,h,z,width*(1+.16*pulse),height*(1+.18*pulse),dir,color(p,life(p,age),.87))
      }
      const edge=back?a.Inner_Light8:a.Inner_Light5,edgeColor=color(edge,life(edge,age),back?1.75:1.22);
      b.quad(edge,x,h,z,height*1.1,width*1.1,dir-Math.PI/2,edgeColor);
      b.quad(edge,x,h,z,height*1.09,width*1.09,dir+Math.PI/2,
        color(edge,life(edge,age),back?1.22:.74));
      const sparks=back?a.sparkles_mis:a.sparkles1;
      births(sparks,s,sparks.rate,(pos,a,u,seed)=>{
        const drift=(noise(seed)-.5)*(78+140*u);
        const d=sparks.size[0]*(.32+noise(seed+1)*.81);
        dot(b,sparks,pos.x-pos.dz*drift,h+28*noise(seed+2)+50*u,pos.z+pos.dx*drift,d,
          color(sparks,u,(1-u)*1.12))
      })
    }
    charm(s){
      const b=this.batch,a=this.data.E_mis,h=s.y+37,x=s.x,z=s.z;
      // The simulator may retain a projectile beyond the last solid native
      // key. Fade on observed contact, never while it can still hit.
      const age=Math.max(.046,s.age),t=Math.min(.77,age/a.HeartMesh_ADD1.life);
      const ground=a.GroundLight,dark=a.DarknessBB3,glow=a.AdditiveGlow;
      b.quad(ground,x-s.dx*91,h-91,z-s.dz*91,ground.size[0]*1.65,ground.size[1]*1.36,
        Math.atan2(-s.dz,s.dx),color(ground,life(ground,age),1.15),{ground:true});
      b.quad(dark,x-s.dx*68,h-28,z-s.dz*68,dark.size[0]*2.36,dark.size[1]*1.28,
        along(s),color(dark,t,.57));
      const smoke=a.Dustring4;
      births(smoke,s,smoke.rate*.36,(pos,time,u,seed)=>{
        const d=smoke.size[0]*(1+u*.6+noise(seed)*.56),side=(noise(seed+4)-.5)*105;
        b.quad(smoke,pos.x-pos.dz*side,h+side*.25,pos.z+pos.dx*side,d,d,
          noise(seed+5)*TAU,color(smoke,u,1.13),{cols:2,rows:2,cell:seed%4,fade:sample(smoke,'fade',u)})
      });
      dot(b,glow,x,h,z,glow.size[0]*2.0,color(glow,t,.92));
      b.quad(glow,x-s.dx*145,h,z-s.dz*145,glow.size[0]*2.46,glow.size[1]*1.13,
        along(s),color(glow,t,.46));
      ringMesh(b,a.Temp_Mesh2,s,h,age);
      for(const [p,side,gain] of [[a.Trail6,1,1.03],[a.Trail7,-1,.76]])
        ribbon(b,p,s,h,side,gain,true);
      for(const p of [a.HeartMesh_WORLD3,a.HeartMesh_WORLD1]){
        const large=p===a.HeartMesh_WORLD3;
        births(p,s,p.rate*(large?1.42:.78),(pos,time,u,seed)=>{
          const spread=(noise(seed+5)-.5)*(large?211:143);
          const d=p.size[0]*(large?1.31:.81)*(.6+noise(seed+1)*.56);
          const m=pos.x-pos.dz*spread,n=pos.z+pos.dx*spread;
          const c=color(p,Math.min(.99,Math.max(.09,u*(large?1.8:1))),large?.94:1.25);
          b.quad(p,m,h+spread*.51+time*41,n,d,d,(noise(seed+4)-.5)*.7,c,
            {fade:sample(p,'fade',u)*.81-.03})
        })
      }
      // Two native material passes on the same 776-triangle heart. Local X
      // spans the lobes, local Y is vertical. Travel rotates the real mesh.
      for(const p of [a.HeartMesh_ALPHA2,a.HeartMesh_ADD1]){
        const outer=p===a.HeartMesh_ALPHA2;
        const v=size(p,t),r=v[0];
        const scale=outer?1.006:1;
        const m=(r*.49+p.size[0]*.56)*scale;
        const shape=yaw(Math.atan2(s.dx,s.dz),m*1.19,m*.97,m*1.12);
        b.model(p,x,h,z,shape,color(p,t,outer?1.11:1.58),{cull:true,cover:outer?.92:0})
      }
      dot(b,glow,x,h,z,glow.size[0]*1.13,color(glow,t,.36));
      ribbon(b,a.Trail8,s,h,2,.94,true);
    }
    cast(cast,u,actor,h,age,release){
      if(!actor||!actor.root.visible)return;
      const q=cast.slot==='Q',s=q?this.data.Q_cas:this.data.E_cas;
      const p=q?s.Avatar2:s.Avatar1;
      const c=color(p,life(p,age),q?1.13:1.74);
      if(actor.tailLight)actor.tailLight.value.set(c[0],c[1],c[2],c[3]*clamp((1.55-age)*5));
      if(release>.24||!cast.dir)return;
      const k=clamp(age/.49),dir=cast.dir,glow=q?s.HeartGlow:s.Temp_GroundGlow;
      const x=u.pos.x+dir.x*52,z=u.pos.y+dir.y*52;
      dot(this.batch,glow,x,h+102,z,glow.size[0]*1.48,color(glow,k,.86));
      if(!q){
        const heart=s.HeartMesh_WORLD1;
        dot(this.batch,heart,x,h+118,z,heart.size[0]*1.08,color(heart,k,.64))
      }
    }
    hit(hit,u,h,age){
      if(hit.kind!=='Ahri.Q'&&hit.kind!=='Ahri.E')return;
      const a=hit.kind==='Ahri.E'?this.data.E_tar:hit.back?this.data.Q_tar_02:this.data.Q_tar;
      const x=u.pos.x,z=u.pos.y,b=this.batch,t=clamp(age/.52);
      const p=a.Flash??a.Flash_Rainbow;
      dot(b,p,x,h+102,z,p.size[0]*1.3,color(p,t,(1-t)*1.25));
      const spark=a.sparkles_burst??a.sparks;
      for(let i=0;i<9;i++){
        const phi=TAU*(i/9+.08*noise(i)),d=110*Math.sqrt(t)*(.6+noise(i+18)*.65);
        dot(b,spark,x+Math.cos(phi)*d,h+66+98*t,z+Math.sin(phi)*d,28*(1-t),color(spark,t,1-t))
      }
    }
    control(u,h,age,left){
      const a=this.data.E_buf;
      for(let i=0;i<7;i++){
        const p=i%2?a.Hearts1:a.Hearts2,phase=(i*.28+age)%1;
        const phi=i*2.4+age*1.55;
        const r=73-24*phase;
        dot(this.batch,p,u.pos.x+r*Math.cos(phi),h+38+phase*167,u.pos.y+r*Math.sin(phi),
          p.size[0]*1.1,color(p,phase,clamp(left*6)))
      }
    }
  }
  return Ahri
})();
