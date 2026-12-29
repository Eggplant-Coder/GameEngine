// Helpers for the labelled skin0 emitters. Never fall back to another
// champion's texture. Positions use X/Y-up/Z in centimetres.
globalThis.RiftSkillBrush=(()=>{
  const {clamp,noise,sample,color,yaw,TAU,RAD}=RiftParticles;
  const between=(x,l,h)=>Math.min(h,Math.max(l,x));
  const dir=(dx,dz)=>{const n=Math.hypot(dx,dz);return n?{dx:dx/n,dz:dz/n}:{dx:0,dz:1}};
  const pos=(v,y=0)=>({x:v.x,y:v.y+y,z:v.z,dx:v.dx,dz:v.dz});
  const move=(p,d,h=0,side=0)=>({x:p.x+p.dx*d-p.dz*side,y:p.y+h,z:p.z+p.dz*d+p.dx*side,dx:p.dx,dz:p.dz});
  const at=(p,h=0)=>({x:p.x,y:Ridge.grid.heightAt(p)+h,z:p.y,dx:0,dz:1});
  const heading=p=>Math.atan2(p.dx,p.dz);
  const angle=p=>Math.atan2(-p.dz*.83,p.dx);
  const towards=(a,b)=>dir(b.x-a.x,b.z-a.z);
  // Source particles may face +Y, +Z or -Z depending on the original mesh.
  function forward(d,sx,sy=sx,sz=sx){
    return [-d.dz*sx,0,d.dx*sx,d.dx*sy,0,d.dz*sy,0,sz,0]
  }
  const bonePoint=new THREE.Vector3();
  function bone(actor,p,names,h=85){
    if(actor){
      for(const name of names.split('|')){
        if(!actor.cueBones.has(name))actor.cueBones.set(name,actor.root.getObjectByName(name));
        const joint=actor.cueBones.get(name);
        if(!joint)continue;
        joint.getWorldPosition(bonePoint);
        return {...p,x:bonePoint.x,y:bonePoint.y,z:bonePoint.z}
      }
    }
    return pos(p,h)
  }
  class Brush{
    constructor(batch){
      this.b=batch;this.birthTime=.25;
      this.fx={};
      for(const [k,row]of Object.entries(batch.systems))this.fx[k]=Object.values(row);
      this.used=new Set()
    }
    reset(){this.used.clear();this.b.reset()}
    style(p,k,options){
      let o=options??{};
      if(p.cells[0]*p.cells[1]>1&&o.cell==null){
        const n=Math.min(p.cells[0]*p.cells[1],Math.max(1,p.frames));
        o={...o,cols:p.cells[0],rows:p.cells[1],cell:Math.min(n-1,Math.floor(clamp(k)*n))}
      }
      return o
    }
    // Blend 3 uses an opaque textured mesh. Alpha and additive branches
    // remain in a single premultiplied draw stream.
    ink(p,k,gain){
      const born=p.birthKeys?clamp(this.birthTime/(p.duration>0?p.duration:1)):null;
      const c=color(p,clamp(k),gain,born);
      if(p.lookup&&p.lookup==='common_color-beacontrail32'){
        const lut=this.b.ramp(p.lookup,.2+.53*k);
        for(let i=0;i<4;i++)c[i]*=lut[i]
      }
      if(p.lookup==='vi_w_rays_colormap'){
        const lut=this.b.ramp(p.lookup,.18+.56*k);
        for(let i=0;i<3;i++)c[i]*=lut[i]
      }
      if(p.lookup==='color-spectralbell'||p.lookup==='color-rainbowbell'||
          p.lookup==='color-eyefade'||p.lookup?.startsWith('globalhit_blue_tar_')){
        const lut=this.b.ramp(p.lookup,k);
        for(let i=0;i<3;i++)c[i]*=lut[i]
      }
      if(p.blend===3)c[3]=gain;
      return c
    }
    quad(sys,i,p,w,h=w,rot=0,gain=1,k=.36,options){
      const e=this.fx[sys]?.[i];
      if(!e?.tex||gain<=0||!w||!h)return;
      const c=this.ink(e,k,gain);
      if(!(c[3]>.0003))return;
      this.used.add(sys);
      this.b.quad(e,p.x,p.y,p.z,w,h,rot,c,this.style(e,k,options))
    }
    light(sys,i,p,w,gain=1,k=.36,rot=0){
      this.quad(sys,i,p,w,w,rot,gain,k)
    }
    floor(sys,i,p,d,gain=1,k=.36,spin=0){
      this.quad(sys,i,p,d,d,spin,gain,k,{ground:true})
    }
    model(sys,i,p,basis,gain=1,k=.35,options){
      const e=this.fx[sys]?.[i];
      if(!e?.mesh||!e.tex||gain<=0)return;
      const c=this.ink(e,k,gain);
      if(!(c[3]>.0003))return;
      this.used.add(sys);
      const style={cover:e.blend===3||e.blend===1?1:0,...options};
      this.b.model(e,p.x,p.y,p.z,basis,c,this.style(e,k,style))
    }
    // A complete strip uses the real camera-projected tangent, so beams
    // keep their endpoints even when the caster moves or the view pans.
    beam(sys,i,a,b,width,gain=1,k=.35,wiggle=0,phase=0){
      const e=this.fx[sys]?.[i];
      if(!e?.tex||gain<=0)return;
      const c=this.ink(e,k,gain);
      if(!(c[3]>.0003))return;
      const pts=[],n=wiggle?18:6;
      for(let j=0;j<=n;j++){
        const u=j/n,dy=Math.sin(u*Math.PI)*Math.sin(phase+u*9)*wiggle;
        pts.push({x:a.x+(b.x-a.x)*u,y:a.y+(b.y-a.y)*u+dy,z:a.z+(b.z-a.z)*u,
          w:width*.5,c,u,ramp:u+phase*.02})
      }
      this.used.add(sys);
      const across=sys==='r_mis_beam'||sys==='r_beam_level_16_update';
      this.b.strip(e,pts,{mult:!!e.mult&&(!across||i===1),across})
    }
    trail(sys,i,s,length,width,gain=1,bend=0){
      const e=this.fx[sys]?.[i];if(!e?.tex||gain<=0)return;
      const span=Math.min(e.life>0?e.life:1,length/(s.speed||1000));
      const samples=between(Math.ceil(Math.max(12,e.rate)*span),6,30);
      const pts=[],hasPath=s.path&&s.age>.003;
      for(let n=0;n<=samples;n++){
        const u=n/samples,dt=span*u;
        const a=hasPath?s.at(Math.min(dt,s.age)):move(s,-u*length);
        const wave=bend*Math.sin(Math.PI*u)*Math.sin(10*u+s.age*9);
        const c=this.ink(e,.09+.65*u,gain*(1-u*u));
        const sz=sample(e,'scale',.1+u*.65)[0];
        pts.push({x:a.x-wave*s.dz,y:s.y+wave*.45,z:a.z+wave*s.dx,
          w:width*.5*between(Math.abs(sz),.46,1.55),u,c,ramp:u+s.age*.9})
      }
      this.used.add(sys);this.b.strip(e,pts,{mult:!!e.mult})
    }
    flecks(sys,i,p,time,radius,n=10,gain=1,lift=60){
      const e=this.fx[sys]?.[i];if(!e?.tex)return;
      const life=between(e.life,.25,1.75);
      const count=Math.min(n,Math.max(3,Math.ceil(e.rate*life)));
      for(let j=0;j<count;j++){
        const seed=j*37+19*i,k=(time/life+noise(seed))%1,a=TAU*noise(seed+2)+time*.87;
        const r=radius*(.24+.76*noise(seed+3)),w=between(e.size[0]*1.4,7,48)*(.6+noise(seed+1)*.77);
        const q={x:p.x+Math.cos(a)*r,y:p.y+k*lift,z:p.z+Math.sin(a)*r};
        this.quad(sys,i,q,w,w,a+k,gain*Math.sin(k*Math.PI),k)
      }
    }
    burst(sys,choices,p,k,r,gain=1){
      if(k<0||k>=1)return;
      const fx=this.fx[sys];if(!fx)return;
      for(const i of choices){
        const e=fx[i];if(!e?.tex||e.mesh||e.actor)continue;
        const d=between(Math.abs(e.size[0])*2,26,r*2.4);
        const local=clamp(k*.87+.045);
        const scale=between(Math.abs(sample(e,'scale',local)[0]),.33,1.55);
        const theta=(e.angle[0]+e.spin[0]*k*.3)*RAD;
        if(!e.single&&e.rate>=4){
          const n=between(Math.ceil(e.rate*.35),4,14);
          for(let j=0;j<n;j++){
            const a=TAU*j/n+noise(i+j)*.84,distance=r*Math.sqrt(k)*(.26+noise(j*21)*.79);
            const pt={x:p.x+Math.sin(a)*distance,y:p.y+k*55,z:p.z+Math.cos(a)*distance};
            this.light(sys,i,pt,Math.min(r*.73,d*scale),gain*(1-k),local,a+theta)
          }
        }else this.quad(sys,i,p,d*scale,d*scale,theta,gain*(1-k*k),local,{ground:e.ground})
      }
    }
    static create(v,meta,rgba,cap){
      return new Brush(new RiftParticles.Batch(v,meta,rgba,cap))
    }
  }
  return {Brush,dir,pos,move,at,heading,angle,towards,forward,bone,between}
})();
