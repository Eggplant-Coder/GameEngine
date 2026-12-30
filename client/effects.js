// One renderer per view. Presentation only: all positions, directions, radii,
// visibility and time come from the displayed snapshot. No simulation clock.
globalThis.RiftEffects=(()=>{
  const ms=RiftContent.tick_ms, TAU=Math.PI*2;
  const spells=new Set(['Ahri.Q','Ahri.W','Ahri.E','Ahri.R','Lux.Q','Lux.W','Lux.E',
    'Leona.E','Ezreal.Q','Ezreal.W','Ezreal.E','Ezreal.R','Morgana.Q']);
  for(const name of globalThis.RiftFive?.missiles??[])spells.add(name);
  const types=new Set(['Volley','Crystal','Hawk','Flurry']);
  function shotProfile(p,owner){
    if(p.kind==='Attack'){
      if(owner?.kind==='Turret')return null;
      return owner?.champion==='Ashe'?'Ashe.Attack':'Attack'
    }
    if(types.has(p.kind))return p.kind;
    const key=p.kind?.Spell?.join('.');
    return spells.has(key)?key:null
  }
  // The Frame uses 10 + champion ordinal * 4 + slot. Sight and shrines
  // use other codes and must never become spell circles.
  const fields=new Map();
  RiftContent.champions.forEach(({key},i)=>{
    const names={lux:['Lux.E',2],morgana:['Morgana.W',1],leona:['Leona.R',3]};
    const record=names[key];
    if(record)fields.set(10+4*i+record[1],record[0])
  });
  const areaSpell=a=>fields.get(a.kind);
  const id=u=>u&&u.slot+':'+u.generation;
  const nativeShots=new Set(['Ahri.Q','Ahri.E','Lux.Q','Lux.W','Lux.E']);
  const trackKey=p=>{
    if(!p.owner)return null;
    const key=p.kind?.Spell?.join('.')??p.kind;
    return (spells.has(key)||key==='Hawk'||key==='Crystal')?key+'/'+id(p.owner):null
  };

  class FlightHistory{
    constructor(){this.reset()}
    reset(){this.active=new Map();this.prior=new Map();this.tick=-1}
    get size(){return this.active.size}
    info(p){return this.active.get(trackKey(p))??null}
    returning(p){return !!this.info(p)?.inbound}
    observe(frame){
      const next=new Map();
      const dt=(frame.tick-this.tick)*ms;
      for(const shot of frame.projectiles){
        const k=trackKey(shot);
        if(!k)continue;
        // There are no public projectile IDs. Do not link a volley or try
        // to select a nearest neighbour when two shots share the same key.
        if(next.has(k)){next.set(k,null);continue}
        const prev=this.active.get(k);
        let inbound=false,continuous=false;
        const spell=shot.kind?.Spell?.join('.')??shot.kind;
        if(prev&&dt>=0&&dt<=500&&shot.team===prev.shot.team){
          const a=prev.shot,b=shot;
          const dist=Math.hypot(b.pos.x-a.pos.x,b.pos.y-a.pos.y);
          const slot=b.kind?.Spell?.[1]??(b.kind==='Hawk'?'E':'R');
          const replaced=frame.events?.some(e=>e.kind?.Release===slot&&
            id(e.source)===id(b.owner)&&e.tick>=this.tick);
          if(!replaced&&dist<=Math.max(a.speed,b.speed)*dt/1000+1){
            continuous=true;inbound=prev.inbound;
            if(!inbound&&(spell==='Ahri.Q'||spell==='Lux.W')&&a.dir.x*b.dir.x+a.dir.y*b.dir.y<-.45){
              const caster=frame.units.find(u=>id(u.id)===id(b.owner)&&u.hp>0);
              if(caster){
                const dx=caster.pos.x-b.pos.x,dy=caster.pos.y-b.pos.y;
                inbound=dx*b.dir.x+dy*b.dir.y>.8*Math.hypot(dx,dy)
              }
            }
          }
        }
        const turn=continuous&&!prev.inbound&&inbound;
        const start=continuous?prev.start:frame.tick;
        // Never read a future snapshot to fill in a missing tail. Retain a
        // short, bounded history of visible positions, including the turn.
        const path=continuous?prev.path.slice():[];
        if(path.at(-1)?.tick===frame.tick)path.pop();
        const pos=shot.pos,dir=shot.dir;
        path.push({tick:frame.tick,x:pos.x,z:pos.y,dx:dir.x,dz:dir.y});
        while(path.length>2&&(frame.tick-path[1].tick)*ms>1450)path.shift();
        next.set(k,{shot,inbound,spell,start,path,
          phase:turn||!continuous?frame.tick:prev.phase})
      }
      this.prior=this.active;this.active=next;this.tick=frame.tick
    }
  }

  const keyOf=u=>u==null?undefined:u.generation===1?u.slot:u.slot+':'+u.generation;
  const visible=(view,p,h,r)=>view.effectVisible(p,h,r);
  const height=p=>Ridge.grid.heightAt(p);
  const tileSize=128,columns=6,rows=4;
  const textureKeys=['haze','aura','wisps','star','flare','spokes','globe','ice','chi','bind'];
  const brushKeys=['tail','ring','disk','diamond','wing','slash','spark','rod','shield','rune'];
  const tiles=Object.fromEntries([...textureKeys,...brushKeys].map((key,n)=>[key,n]));
  const scriptJobs=new Map();
  function offlineScript(file){
    if(!scriptJobs.has(file)){
      const job=new Promise((resolve,reject)=>{
        const s=document.createElement('script');s.src='./client/'+file;
        s.onload=()=>{s.remove();resolve()};
        s.onerror=()=>{s.remove();reject(Error(file))};
        document.head.append(s)
      });
      scriptJobs.set(file,job.catch(e=>{scriptJobs.delete(file);throw e}))
    }
    return scriptJobs.get(file)
  }

  // Small procedural masks live in the same atlas as the offline PNGs.
  // The head of a trail is at the right edge; all other tiles are centered.
  function brush(c,kind){
    c.lineWidth=4;c.lineCap='round';c.strokeStyle=c.fillStyle='#fff';
    if(kind==='rod'){
      const g=c.createLinearGradient(0,0,0,128);
      for(const [at,ink] of [[0,'#fff0'],[.36,'#fff3'],[.5,'#ffff'],[.64,'#fff3'],[1,'#fff0']])g.addColorStop(at,ink);
      c.fillStyle=g;c.fillRect(0,0,128,128);return
    }
    if(kind==='tail'){
      const g=c.createLinearGradient(0,0,128,0);
      g.addColorStop(0,'#fff0');g.addColorStop(.5,'#ffffff65');
      g.addColorStop(.80,'#fffd');g.addColorStop(1,'#fff0');
      c.fillStyle=g;
      c.beginPath();c.moveTo(0,64);
      c.bezierCurveTo(44,60,117,22,126,62);
      c.bezierCurveTo(121,105,70,64,0,64);
      c.fill();return
    }
    c.translate(64,64);
    if(kind==='disk'||kind==='spark'){
      const g=c.createRadialGradient(0,0,0,0,0,62);
      g.addColorStop(0,'#fff');g.addColorStop(.35,'#fffb');g.addColorStop(1,'#fff0');
      c.fillStyle=g;c.fillRect(-64,-64,128,128);
      if(kind==='disk')return;
      c.fillStyle='#fff'
    }
    if(kind==='diamond'||kind==='wing'||kind==='spark'){
      c.beginPath();
      for(let i=0;i<4;i++){
        c.moveTo(0,0);c.lineTo(-8,8);c.lineTo(0,61);
        c.lineTo(8,8);c.closePath();c.rotate(Math.PI/2)
      }
      if(kind==='diamond'){
        c.moveTo(0,-42);c.lineTo(27,0);c.lineTo(0,42);c.lineTo(-27,0);c.closePath()
      }
      if(kind==='wing'){
        c.beginPath();
        for(const s of [-1,1]){
          c.moveTo(32,0);c.quadraticCurveTo(10,s*46,-44,s*58);
          c.lineTo(-14,s*28);c.lineTo(-35,s*31);c.lineTo(0,s*11);c.lineTo(-24,0)
        }
        c.closePath()
      }
      c.fill();return
    }
    c.beginPath();c.arc(0,0,58,0,TAU);c.stroke();
    if(kind==='ring')return;
    c.lineWidth=1.5;c.beginPath();c.arc(0,0,51,0,TAU);c.stroke();
    for(let i=0;i<8;i++){
      c.rotate(TAU/8);c.beginPath();c.moveTo(0,47);c.lineTo(-6,55);
      c.lineTo(0,62);c.lineTo(6,55);c.closePath();c.fill();
      if(kind==='rune'){
        c.beginPath();c.moveTo(0,49);c.lineTo(49,0);c.stroke()
      }
    }
  }
  async function atlas(){
    const canvas=document.createElement('canvas');
    canvas.width=columns*tileSize;canvas.height=rows*tileSize;
    const c=canvas.getContext('2d');
    const paint=(key,draw)=>{
      const i=tiles[key];c.save();
      c.translate((i%columns)*tileSize+2,Math.floor(i/columns)*tileSize+2);
      c.scale(124/128,124/128);draw();c.restore()
    };
    for(const key of brushKeys)paint(key,()=>{
      if(key==='slash'){
        c.beginPath();c.moveTo(118,10);
        c.quadraticCurveTo(40,64,118,118);
        c.quadraticCurveTo(0,64,118,10);c.fillStyle='#fff';c.fill()
      }else brush(c,key)
    });
    if(!globalThis.RiftFxImages)await offlineScript('assets/effects/battle-textures.js');
    await Promise.all(textureKeys.map(async key=>{
      const img=new Image();img.src='data:image/png;base64,'+globalThis.RiftFxImages[key];
      await img.decode();
      const w=img.width,h=key==='wisps'?256:Math.min(img.width,img.height);
      paint(key,()=>c.drawImage(img,0,0,w,h,0,0,tileSize,tileSize))
    }));
    const texture=new THREE.CanvasTexture(canvas);
    texture.flipY=false;texture.generateMipmaps=false;texture.minFilter=THREE.LinearFilter;
    return texture
  }

  // One instanced draw for the whole atlas, including ground-aligned quads.
  // RGB is premultiplied light, alpha controls how much background is covered.
  class Sprites{
    constructor(texture,capacity){
      const T=THREE,quad=new T.PlaneGeometry(1,1),g=new T.InstancedBufferGeometry();
      g.setIndex(quad.index);g.setAttribute('position',quad.attributes.position);
      const column=name=>{
        const a=new T.InstancedBufferAttribute(new Float32Array(capacity*4),4);
        a.setUsage(T.DynamicDrawUsage);g.setAttribute(name,a);return a
      };
      this.center=column('originAngle');this.size=column('shape');this.color=column('tint');
      this.max=capacity;this.count=0;
      const m=new T.ShaderMaterial({
        name:'Battle sprites',transparent:true,depthWrite:false,depthTest:true,toneMapped:false,
        blending:T.CustomBlending,blendEquation:T.AddEquation,blendSrc:T.OneFactor,blendDst:T.OneMinusSrcAlphaFactor,
        uniforms:{sheet:{value:texture},grid:{value:new T.Vector2(columns,rows)}},
        vertexShader:`
          attribute vec4 originAngle;
          attribute vec4 shape;
          attribute vec4 tint;
          uniform vec2 grid;
          varying vec4 ink;
          varying vec2 coord;
          void main(){
            float c=cos(originAngle.w),s=sin(originAngle.w);
            vec2 xy=mat2(c,s,-s,c)*(position.xy*shape.xy);
            vec4 pt=modelViewMatrix*vec4(originAngle.xyz,1.);
            if(shape.w>.5)pt+=modelViewMatrix*vec4(xy.x,0.,-xy.y,0.);
            else pt.xy+=xy;
            gl_Position=projectionMatrix*pt;
            ink=tint;
            vec2 tile=vec2(mod(shape.z,grid.x),floor(shape.z/grid.x));
            coord=(tile+vec2(.5)+vec2(position.x,-position.y)*.96875)/grid;
          }`,
        fragmentShader:`
          uniform sampler2D sheet;
          varying vec4 ink;
          varying vec2 coord;
          void main(){
            vec4 t=texture2D(sheet,coord);
            gl_FragColor=vec4(t.rgb*ink.rgb,ink.a)*t.a;
          }`
      });
      this.mesh=new T.Mesh(g,m);
      this.mesh.renderOrder=10;this.mesh.frustumCulled=false;
      this.mesh.name='Battle sprites';g.instanceCount=0
    }
    push(tile,x,z,h,w,d,angle,ink,power=1,cover=0,ground=false){
      if(this.count>=this.max||power<=0)return;
      const i=this.count++;
      this.center.setXYZW(i,x,h,z,angle);
      this.size.setXYZW(i,w,d,tiles[tile],ground?1:0);
      const k=power/255;
      this.color.setXYZW(i,((ink>>16)&255)*k,((ink>>8)&255)*k,(ink&255)*k,Math.min(1,power*cover))
    }
    flush(){
      const n=this.count;
      this.mesh.geometry.instanceCount=n;
      if(!n)return;
      for(const a of [this.center,this.size,this.color]){
        a.clearUpdateRanges();a.addUpdateRange(0,n*4);a.needsUpdate=true
      }
    }
  }

  const capacity=1536;
  class Player{
    constructor(view){
      this.view=view;this.ready=false;this.capacity=capacity;
      this.history=new FlightHistory();this.drawn=new Set();
      this.tiles=textureKeys.length;
      this.beam=RiftContent.abilities.find(a=>a.key==='lux').spells[4].stats;
      this.beams=new Map();this.bursts=[];this.zones=new Map();
      this.matrix=new THREE.Matrix4();
      this.scale=new THREE.Vector3()
    }
    async load(){
      if(this.ready)return;
      const tex=await atlas();
      const v=this.view;
      v.renderer.initTexture(tex);
      this.batch=new Sprites(tex,capacity);
      this.sprites=this.batch.mesh;
      v.scene.add(this.sprites);
      this.ready=true;
      this.reset()
    }
    async loadSpells(roster){
      if(!this.native){
        await offlineScript('particle-renderer.js');
        await offlineScript('spell-effects.js');
        this.native=new RiftSpellEffects.Player(this.view)
      }
      await this.native.prepare(roster,offlineScript);
      if(!this.roster){
        await offlineScript('skill-particles.js');
        // roster-effects reads RiftRosterShots.kinds at module evaluation.
        await Promise.all(['roster-projectiles.js','roster-body.js'].map(offlineScript));
        await offlineScript('roster-effects.js');
        this.roster=new RiftRosterEffects.Player(this.view)
      }
      await this.roster.prepare(roster,offlineScript)
      if(globalThis.RiftFiveEffects){
        this.extra??=new RiftFiveEffects(this.view);
        await this.extra.prepare(roster,offlineScript)
      }
    }
    async loadArrows(){
      if(this.arrows)return;
      const v=this.view,T=THREE;
      await RiftModels.ensure(v,'ashe-q-arrow');
      const arrow=RiftModels.assetModel('ashe-q-arrow').getObjectByProperty('isMesh',true);
      const mat=new T.MeshBasicMaterial({map:arrow.material.map,transparent:true,depthWrite:false,
        side:T.DoubleSide,vertexColors:!!arrow.geometry.attributes.color,color:0xc6f5ff,forceSinglePass:true});
      this.arrows=new T.InstancedMesh(arrow.geometry,mat,192);
      this.arrows.count=0;this.arrows.name='Ice arrows';this.arrows.renderOrder=11;
      this.arrows.frustumCulled=false;this.arrows.instanceMatrix.setUsage(T.DynamicDrawUsage);
      v.scene.add(this.arrows)
    }
    reset(){
      this.history.reset();this.last=null;this.drawn.clear();this.fields=0;
      this.native?.reset();
      this.roster?.reset();
      this.extra?.reset();
      this.beams.clear();this.bursts.length=0;this.zones.clear();
      if(this.arrows)this.arrows.count=0;
      if(this.batch){this.batch.count=0;this.batch.flush()}
    }
    arrow(p,h,x,z,kind){
      const mesh=this.arrows;
      if(!mesh||mesh.count>=mesh.instanceMatrix.count)return false;
      const length=kind==='Crystal'?298:kind==='Volley'?120:kind==='Flurry'?80:68;
      const width=kind==='Crystal'?144:kind==='Volley'?24:16;
      const m=this.matrix;
      // The provided GLB points down local -Z. Its extent is 0.871 by 0.128.
      // Keep the tip on the observed projectile rather than one length ahead.
      m.makeRotationY(Math.atan2(-x,-z));
      m.scale(this.scale.set(width/.128,width/.128,length/.871));
      m.setPosition(p.x-x*length*.46,h,p.y-z*length*.46);
      mesh.setMatrixAt(mesh.count++,m);
      return true
    }
    // Only untyped basic attacks use the shared two-dimensional streak.
    // A failed skin pack leaves the existing HUD cue available.
    shot(shot,kind,h,t){
      const p=shot.pos,dx=shot.dir.x,dz=shot.dir.y;
      const angle=Math.atan2(-dz*this.pitch,dx);
      const ink=shot.team==='Blue'?0x85e6ff:0xff8873;
      const d=Math.hypot(dx,dz*this.pitch)*48;
      this.batch.push('tail',p.x-dx*24,p.y-dz*24,h,d,22,angle,ink,.65);
      this.batch.push('tail',p.x-dx*22,p.y-dz*22,h,d,7,angle,ink,.85);
      this.batch.push('disk',p.x,p.y,h,34,34,0,ink,1.1,.6)
    }
    field(z,t,tick){
      const kind=areaSpell(z);
      if(!kind||z.until<=tick)return;
      const v=this.view,p=z.center,r=z.radius,h=height(p)+12;
      if(!visible(v,p,h,r+100))return;
      this.fields++;
      if(this.roster?.hasField(kind)){this.roster.field(kind,z,tick);return}
      if(kind==='Lux.E')this.native?.field(z,tick)
    }
    body(u,actor,t,tick){
      if(this.extra?.shielded(u)||this.roster?.shielded(u)||(!u.effects.magic_shield&&(!u.effects.shield||this.native?.shielded(u))))return;
      // Only draw the neutral shield cue if no observed ability owns it.
      this.batch.push('ring',u.pos.x,u.pos.y,actor.root.position.y+80,245,239,0,
        u.effects.magic_shield?0xd48eff:0x86edff,.65)
    }
    observeFields(f){
      // Only allied stationary fields are continuously observable. Enemy
      // removal can be fog. Never flash on a lost, merged or stale record.
      const next=new Map();
      for(const z of f.areas){
        const kind=areaSpell(z);
        if(z.team!==this.view.team||(kind!=='Lux.E'&&kind!=='Leona.R'))continue;
        const k=[z.kind,z.team,z.center.x,z.center.y,z.until].join('/');
        next.set(k,next.has(k)?null:z)
      }
      for(const [k,z] of this.zones){
        if(!z||next.has(k)||this.bursts.length>=16)continue;
        const kind=areaSpell(z);
        if(kind==='Leona.R'&&z.until>f.sampleTick)continue;
        this.bursts.push({kind,z,start:Math.min(z.until,f.sampleTick)})
      }
      this.zones=next
    }
    bloom(tick){
      const b=this.batch;
      for(let i=this.bursts.length-1;i>=0;i--){
        const {kind,z,start}=this.bursts[i],age=(tick-start)*ms/270;
        if(age>=1){this.bursts.splice(i,1);continue}
        const p=z.center,h=height(p)+16;
        if(age<0||!visible(this.view,p,h,z.radius))continue;
        if(kind==='Lux.E'){this.native?.burst(z,age);continue}
        if(kind==='Leona.R'&&this.roster?.has('Leona')){this.roster.solar(z,age);continue}
      }
    }
    pulses(frame,tick){
      const v=this.view,b=this.batch;
      for(const e of frame.events){
        const key=keyOf(e.source),u=v.shown.get(key);
        if(!u?.hp||!e.kind?.Release)continue;
        const slot=e.kind.Release;
        let effect;
        if(u.champion==='Lux'&&slot==='R'){
          const old=v.before.get(key)?.cast_pose;
          const dir=v.triggers.get(key)?.cast?.facing??(old?.slot==='R'&&old.finish===e.tick?old.facing:null);
          if(dir)effect={dir,x:u.pos.x,y:u.pos.y,life:250,beam:true}
        }else if(u.champion==='Garen'&&slot==='R'){
          const target=v.shown.get(keyOf(e.target));
          if(target)effect={x:target.pos.x,y:target.pos.y,life:240,meteor:true}
        }
        if(effect)this.beams.set(key,{...effect,start:e.tick});
      }
      for(const [key,e] of this.beams){
        const age=(tick-e.start)*ms/e.life;
        if(age>=1||!v.shown.has(key)){this.beams.delete(key);continue}
      }
    }
    flush(){
      this.batch.flush();
      this.native?.flush();
      this.roster?.flush();
      this.extra?.flush();
      if(this.arrows?.count){
        const m=this.arrows.instanceMatrix;
        m.clearUpdateRanges();m.addUpdateRange(0,16*this.arrows.count);m.needsUpdate=true
      }
    }
    warm(){
      this.reset();
      this.native?.warm();
      this.roster?.warm();
      this.extra?.warm();
      this.batch.push('flare',0,0,0,48,48,0,0xffffff,1);
      if(this.arrows)this.arrow({x:0,y:0},120,1,0,'Volley');
      this.flush()
    }
    draw(slice){
      if(!this.ready)return;
      const v=this.view,f=slice.frame,tick=f.tick,t=tick*ms/1000;
      if(slice.reset)this.reset();
      if(this.last!==slice.a){
        this.last=slice.a;
        this.history.observe(slice.a.frame);
        this.observeFields(f)
      }
      this.pitch=v.camera.matrixWorldInverse.elements[9]*-1;
      this.native?.begin(slice,this.history);
      this.roster?.begin(slice,this.history);
      this.fields=0;this.drawn.clear();this.batch.count=0;
      if(this.arrows)this.arrows.count=0;
      if(this.extra)this.fields+=this.extra.draw(slice,this.history,this.drawn);
      for(const z of f.areas)this.field(z,t,tick);
      for(const {u} of v.records)if(u.champion){
        const actor=v.actors.get(keyOf(u.id));
        if(actor?.root.visible)this.body(u,actor,t,tick)
      }
      this.bloom(tick);
      this.pulses(f,tick);
      for(const p of f.projectiles){
        if(this.drawn.has(p))continue;
        const caster=v.shown.get(keyOf(p.owner));
        const kind=p.kind==='Attack'&&caster?.champion==='Lux'&&this.roster?.has('Lux')?
          'Lux.Attack':shotProfile(p,caster);
        if(!kind)continue;
        const native=nativeShots.has(kind);
        const skin=this.roster?.hasShot(kind);
        if(native&&!this.native?.has(kind))continue;
        if(!native&&!skin&&(kind!=='Attack'||this.batch.count+3>capacity))continue;
        const h=height(p.pos)+(kind==='Hawk'?330:75);
        this.drawn.add(p);
        if(visible(v,p.pos,h,Math.max(native||skin?950:340,p.radius*2))){
          if(native)this.native.shot(p,kind,h,tick,this.history);
          else if(skin){
            if(kind==='Volley'||kind==='Flurry'||kind==='Ashe.Attack')this.arrow(p.pos,h,p.dir.x,p.dir.y,kind);
            this.roster.shot(p,kind,h,tick,this.history)
          }
          else this.shot(p,kind,h,t)
        }
      }
      this.flush()
    }
  }
  return {Player,shotProfile,areaSpell,FlightHistory,isNativeShot:kind=>nativeShots.has(kind)}
})();
