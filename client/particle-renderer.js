// Client-only playback for the base skin emitter packs. Coordinates are game
// centimetres, Three world = (map x, height, map y). No wall time or RNG.
globalThis.RiftParticles=(()=>{
  const TAU=Math.PI*2,RAD=Math.PI/180,clamp=x=>Math.max(0,Math.min(1,x));
  const mix=(a,b,t)=>a+(b-a)*t;
  function noise(seed){
    let v=(Math.imul(seed|0,0x45d9f3b)+0x748fb83)|0;
    v=Math.imul(v^(v>>>16),0x45d9f3b);
    return ((v^(v>>>16))>>>0)/4294967296
  }
  function sample(p,key,t){
    const keys=p[key+'Keys'];if(!keys)return p[key];
    const [times,values]=keys;
    if(t<=times[0])return values[0];
    const n=times.length;
    if(t>=times[n-1])return values[n-1];
    for(let i=1;i<n;i++){
      if(t>times[i])continue;
      const a=values[i-1],b=values[i],f=(t-times[i-1])/(times[i]-times[i-1]||1);
      return typeof a==='number'?mix(a,b,f):a.map((x,j)=>mix(x,b[j],f))
    }
    return values[n-1]
  }
  const white=[1,1,1,1];
  function color(p,t,strength=1,born=null){
    const a=born==null?p.birth:sample(p,'birth',born),b=sample(p,'color',t);
    return [a[0]*b[0],a[1]*b[1],a[2]*b[2],a[3]*b[3]*strength]
  }
  function size(p,t){
    const a=p.size,b=sample(p,'scale',t);
    return [a[0]*b[0],a[1]*b[1],a[2]*b[2]]
  }
  function tint(a,b,power=1){
    return [a[0]*b[0],a[1]*b[1],a[2]*b[2],a[3]*b[3]*power]
  }

  async function decode(name){
    const encoded=globalThis.RiftSpellPacks?.[name];
    if(!encoded)throw Error('Missing spell pack '+name);
    const raw=atob(encoded),bytes=new Uint8Array(raw.length);
    for(let i=0;i<raw.length;i++)bytes[i]=raw.charCodeAt(i);
    const stream=new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'));
    const data=await new Response(stream).arrayBuffer();
    const length=new DataView(data).getUint32(0,true);
    const meta=JSON.parse(new TextDecoder().decode(new Uint8Array(data,4,length)));
    const rgba=new Uint8Array(data,4+length);
    if(meta.hero!==name||meta.version!==1||meta.width*meta.height*4!==rgba.length)
      throw Error('Invalid spell pack '+name);
    return {meta,rgba}
  }

  // One indexed stream per champion type. Ribbons and meshes preserve the
  // draw order of the surrounding translucent quads. UVs always refer to the
  // top mip. Address secondary ramps independently of the source texture.
  const stride=26;
  const vertexShader=`
    attribute vec4 rgba;
    attribute vec4 secondary;
    attribute vec4 control;
    attribute vec2 maskUV;
    attribute vec3 passFlags;
    attribute vec4 channels;
    varying vec2 slice;
    varying vec4 mixer;
    varying vec4 ink;
    varying vec4 rect;
    varying vec4 mode;
    varying vec2 tex;
    varying vec2 noiseUV;
    void main(){
      gl_Position=projectionMatrix*viewMatrix*vec4(position,1.);
      // A cliff may be taller than a missile. Only the visible Frame
      // supplies flights and zones. Don't silently occlude those cues.
      if(passFlags.x>.5)gl_Position.z=min(gl_Position.z,0.);
      slice=passFlags.yz;mixer=channels;
      ink=rgba; rect=secondary; tex=uv; mode=control; noiseUV=maskUV;
    }`;
  const fragmentShader=`
    uniform sampler2D sheet;
    varying vec2 slice;
    varying vec4 mixer;
    varying vec4 ink;
    varying vec4 rect;
    varying vec4 mode;
    varying vec2 tex;
    varying vec2 noiseUV;
    void main(){
      if(mode.x>1.5&&!gl_FrontFacing)discard;
      vec4 t=texture2D(sheet,tex);
      if(mode.y>.5){
        vec4 layer=texture2D(sheet,rect.xy+fract(noiseUV)*rect.zw);
        if(mode.y<1.5) t.rgb*=layer.rgb;
        else {
          float threshold=mode.z-clamp(dot(layer,mixer),0.,1.);
          float hi=clamp((threshold+slice.x)/max(mode.w,.001),0.,1.);
          float lo=clamp(threshold/max(slice.y,.001),0.,1.);
          t.a*=max(0.,hi-lo);
        }
      }
      // White light transmitted through the prismatic material softens
      // the darkest saturated parts of its narrow color ramps.
      if(mode.y<1.5&&mode.z>0.)t.rgb=mix(t.rgb,vec3(max(t.r,max(t.g,t.b))),mode.z);
      if(mode.w<0.)t.a*=1.-smoothstep(.78,1.,length(noiseUV*2.-1.));
      vec4 outColor=t*ink;
      float a=max(outColor.a,0.);
      float cover=mode.x>1.5?mode.x-2.:mode.x;
      gl_FragColor=vec4(outColor.rgb*a,clamp(cover*a,0.,1.));
    }`;
  class Batch{
    constructor(v,meta,rgba,capacity){
      const T=THREE;
      this.hero=meta.hero;this.systems=meta.systems;this.meshes=meta.meshes;
      this.textures=meta.textures;this.width=meta.width;this.height=meta.height;
      const tex=this.sheet=new T.DataTexture(rgba,meta.width,meta.height,T.RGBAFormat);
      tex.magFilter=tex.minFilter=T.LinearFilter;
      tex.generateMipmaps=false;tex.needsUpdate=true;
      for(const q of Object.values(this.textures)){
        q.u=(q.x+.5)/this.width;q.v=(q.y+.5)/this.height;
        q.du=(q.w-1)/this.width;q.dv=(q.h-1)/this.height
      }
      for(const m of Object.values(this.meshes)){
        m.vertices=Float32Array.from(m.vertices);m.indices=Uint16Array.from(m.indices);
        if(m.skin){
          m.skin.matrices=Float32Array.from(m.skin.matrices);
          m.skin.bones=Uint16Array.from(m.skin.bones);
          m.skin.weights=Float32Array.from(m.skin.weights);
          m.live=m.vertices.slice()
        }
      }
      const g=new T.BufferGeometry();
      this.buf=new T.InterleavedBuffer(new Float32Array(capacity*stride),stride).setUsage(T.DynamicDrawUsage);
      this.idx=new T.BufferAttribute(new Uint16Array(capacity*4),1).setUsage(T.DynamicDrawUsage);
      this.bind(g);
      const material=new T.ShaderMaterial({
        name:'Skin0 particles',toneMapped:false,transparent:true,depthWrite:false,depthTest:true,
        side:T.DoubleSide,forceSinglePass:true,blending:T.CustomBlending,
        blendEquation:T.AddEquation,blendSrc:T.OneFactor,blendDst:T.OneMinusSrcAlphaFactor,
        uniforms:{sheet:{value:tex}},vertexShader,fragmentShader
      });
      this.mesh=new T.Mesh(g,material);
      this.mesh.name=meta.hero+' spell particles';this.mesh.frustumCulled=false;
      this.mesh.renderOrder=12;
      this.camera=v.camera;
      this.reset();v.renderer.initTexture(tex);v.scene.add(this.mesh)
    }
    bind(g){
      for(const [key,n,i] of [['position',3,0],['uv',2,3],['rgba',4,5],['secondary',4,9],
        ['control',4,13],['maskUV',2,17],['passFlags',3,19],['channels',4,22]]){
        g.setAttribute(key,new THREE.InterleavedBufferAttribute(this.buf,n,i))
      }
      g.setIndex(this.idx)
    }
    dispose(){
      this.mesh.removeFromParent();this.mesh.geometry.dispose();this.mesh.material.dispose();
      this.sheet.dispose()
    }
    reset(){
      this.n=this.count=this.dropped=0;
      this.foreground=false;
      this.mesh.geometry.setDrawRange(0,0)
    }
    room(v,i){
      if(this.n+v>65532||this.count+i>262144){this.dropped++;return false}
      if(this.n+v<=this.buf.count&&this.count+i<=this.idx.count)return true;
      const vertices=Math.min(65536,Math.max(this.n+v,this.buf.count*2));
      const triangles=Math.min(262144,Math.max(this.count+i,this.idx.count*2));
      const b=new THREE.InterleavedBuffer(new Float32Array(stride*vertices),stride).setUsage(THREE.DynamicDrawUsage);
      const index=new THREE.BufferAttribute(new Uint16Array(triangles),1).setUsage(THREE.DynamicDrawUsage);
      b.array.set(this.buf.array);index.array.set(this.idx.array);
      this.mesh.geometry.dispose();
      this.buf=b;this.idx=index;
      this.bind(this.mesh.geometry);return true
    }
    flush(){
      this.mesh.geometry.setDrawRange(0,this.count);
      if(!this.count)return;
      for(const [a,n] of [[this.buf,this.n*stride],[this.idx,this.count]]){
        a.clearUpdateRanges();a.addUpdateRange(0,n);a.needsUpdate=true
      }
    }
    // Read a native color ramp for dots, track vertices and light streaks.
    ramp(name,u,v=.5){
      const t=this.textures[name],x=t.x+Math.round((u-Math.floor(u))*(t.w-1)),
        y=t.y+Math.round((v-Math.floor(v))*(t.h-1)),i=(x+y*this.width)*4,b=this.sheet.image.data;
      return [b[i]/255,b[i+1]/255,b[i+2]/255,b[i+3]/255]
    }
    style(p,opts={}){
      const t=this.textures[p.tex],sx=opts.cols||1,sy=opts.rows||1,k=opts.cell||0;
      this.u=t.u+(k%sx)*t.w/this.width/sx;this.v=t.v+Math.floor(k/sx)*t.h/this.height/sy;
      this.du=(t.w/sx-1)/this.width;this.dv=(t.h/sy-1)/this.height;
      if(opts.shift)this.v+=opts.shift*this.dv;
      this.cover=(opts.cover??(p.blend===1?1:0))+(opts.cull?2:0);
      this.mode=opts.fade!=null&&p.erosion?2:opts.mult&&p.mult?1:0;
      this.rect=this.textures[this.mode===2?p.erosion:p.mult]||t;
      this.fade=this.mode===2?opts.fade:(opts.scatter??0);this.feather=opts.disc?-1:(opts.feather??p.feather??.1);
      this.featherOut=p.featherOut??.1;this.slice=p.erosionWidth??1.5;
      this.mixer=p.mixer??white
    }
    vertex(x,y,z,u,v,c,s=u,t=v){
      const a=this.buf.array,i=this.n++*stride,r=this.rect;
      a[i]=x;a[i+1]=y;a[i+2]=z;a[i+3]=this.u+u*this.du;a[i+4]=this.v+v*this.dv;
      a[i+5]=c[0];a[i+6]=c[1];a[i+7]=c[2];a[i+8]=c[3];
      a[i+9]=r.u;a[i+10]=r.v;a[i+11]=r.du;a[i+12]=r.dv;
      a[i+13]=this.cover;a[i+14]=this.mode;a[i+15]=this.fade;a[i+16]=this.feather;
      a[i+17]=s;a[i+18]=t;
      a[i+19]=this.foreground?1:0;a[i+20]=this.slice;a[i+21]=this.featherOut;
      a[i+22]=this.mixer[0];a[i+23]=this.mixer[1];a[i+24]=this.mixer[2];a[i+25]=this.mixer[3]
    }
    face(n){
      const a=this.idx.array,i=this.count;this.count+=6;
      a[i]=n;a[i+1]=n+1;a[i+2]=n+2;a[i+3]=n+2;a[i+4]=n+1;a[i+5]=n+3
    }
    // x/y/z here and below are THREE coordinates. A positive sprite rotation
    // turns towards screen-up. Ground sprites keep their perspective.
    quad(p,x,y,z,w,h,angle,c,opts={}){
      if(!c||c[3]<.0001||!this.room(4,6))return;
      const m=this.camera.matrixWorld.elements,co=Math.cos(angle),si=Math.sin(angle),
        upY=opts.ground?0:m[5],upZ=opts.ground?-1:m[6];
      const dx=.5*w*co,dy=.5*w*si*upY,dz=.5*w*si*upZ,
        ux=-.5*h*si,uy=.5*h*co*upY,uz=.5*h*co*upZ;
      this.style(p,opts);this.face(this.n);
      const v0=opts.flip?1:0,v1=1-v0,s=opts.u??0,t=opts.v??0,
        su=opts.su??1,sv=opts.sv??0;
      this.vertex(x-dx+ux,y-dy+uy,z-dz+uz,0,v0,c,s,t);
      this.vertex(x+dx+ux,y+dy+uy,z+dz+uz,1,v0,c,s+su,t);
      this.vertex(x-dx-ux,y-dy-uy,z-dz-uz,0,v1,c,s+sv,t+1);
      this.vertex(x+dx-ux,y+dy-uy,z+dz-uz,1,v1,c,s+su+sv,t+1)
    }
    // Particle-only skeletons (bird and bow) use the same source frame
    // clock as the displayed missiles. Interpolate the baked joint poses.
    pose(m,age){
      const {bones,weights,matrices,size,frames,duration}=m.skin;
      const t=(age%duration)/duration*(frames-1),i=Math.floor(t),f=t-i;
      const a=i*size*12,b=Math.min(frames-1,i+1)*size*12;
      const v=m.vertices,out=m.live;
      for(let k=0,h=0;k<v.length;k+=9,h+=4){
        for(let axis=0;axis<3;axis++){
          let sum=0;
          for(let j=h;j<h+4;j++){
            if(!weights[j])continue;
            const at=12*bones[j]+4*axis,l=a+at,r=b+at;
            const left=matrices[l]*v[k]+matrices[l+1]*v[k+1]+matrices[l+2]*v[k+2]+matrices[l+3];
            const right=matrices[r]*v[k]+matrices[r+1]*v[k+1]+matrices[r+2]*v[k+2]+matrices[r+3];
            sum+=weights[j]*mix(left,right,f)
          }
          out[k+axis]=sum
        }
      }
      return out
    }
    // Basis columns give the mapping of the source mesh's X/Y/Z axes.
    model(p,x,y,z,basis,c,opts={}){
      if(!c||c[3]<.0001)return;
      const m=this.meshes[p.mesh],v=m.skin?this.pose(m,Math.max(0,opts.age??0)):m.vertices,indices=m.indices;
      if(!this.room(v.length/9,indices.length))return;
      const start=this.n,mc=[0,0,0,0],d=basis;
      this.style(p,opts);
      for(let i=0;i<v.length;i+=9){
        const a=v[i],b=v[i+1],f=v[i+2],u=v[i+3],t=v[i+4];
        mc[0]=c[0]*v[i+5]/255;mc[1]=c[1]*v[i+6]/255;
        mc[2]=c[2]*v[i+7]/255;mc[3]=c[3]*v[i+8]/255;
        this.vertex(x+a*d[0]+b*d[3]+f*d[6],y+a*d[1]+b*d[4]+f*d[7],z+a*d[2]+b*d[5]+f*d[8],
          clamp(u),clamp(t),mc,(opts.u??0)+u*(opts.su??1)+t*(opts.sv??0),(opts.v??0)+t)
      }
      const out=this.idx.array;
      for(let j=0;j<indices.length;j++)out[this.count++]=start+indices[j]
    }
    // Sections are ordered from head to tail. Derive each side vector from
    // its own tangent in the camera plane, including bends during homing.
    strip(p,points,opts={}){
      const n=points.length;if(n<2||!this.room(n*2,(n-1)*6))return;
      const m=this.camera.matrixWorld.elements,uy=m[5],uz=m[6];
      this.style(p,opts);
      for(let j=0;j<n;j++){
        const a=points[j?j-1:j],b=points[j===n-1?j:j+1],s=points[j];
        const dx=a.x-b.x,dy=(a.y-b.y)*uy+(a.z-b.z)*uz;
        const k=s.w/(Math.hypot(dx,dy)||1),xx=-dy*k,yy=dx*uy*k,zz=dx*uz*k;
        if(j)this.face(this.n-2);
        const u=s.u??j/(n-1),mx=s.ramp??u;
        if(s.fade!=null)this.fade=s.fade;
        if(opts.across){
          this.vertex(s.x+xx,s.y+yy,s.z+zz,0,u,s.c,.001,mx);
          this.vertex(s.x-xx,s.y-yy,s.z-zz,1,u,s.c,.999,mx)
        }else{
          this.vertex(s.x+xx,s.y+yy,s.z+zz,u,0,s.c,mx,0);
          this.vertex(s.x-xx,s.y-yy,s.z-zz,u,1,s.c,mx,1)
        }
      }
    }
    warm(){
      this.reset();
      const p=Object.values(this.systems).flatMap(a=>Object.values(a)).find(p=>p.tex);
      this.quad(p,0,95,0,20,20,0,white);this.flush()
    }
  }
  const yaw=(a,sx,sy,sz)=>{
    const c=Math.cos(a),s=Math.sin(a);
    return [sx*c,0,-sx*s,0,sy,0,sz*s,0,sz*c]
  };
  return {Batch,decode,clamp,mix,sample,color,tint,size,noise,TAU,RAD,yaw}
})();
