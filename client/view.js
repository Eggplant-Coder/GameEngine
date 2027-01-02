// Display-only coordinate adapter. X / Y are centered Web-LOL ground units.
// Rendering uses X / terrain height / Y. The playing camera always aims at Y=0.
const RiftView=(()=>{
 const tickMs=RiftContent.tick_ms,stepSeconds=tickMs/1000;
 const ticksFor=ms=>Math.ceil(ms/tickMs);
 const T=THREE,half=7425,span=14850;
 const isStructure=u=>RiftContent.unit_groups[u.kind]==='Structure';
 const key=id=>id==null?undefined:id.generation===1?id.slot:id.slot+":"+id.generation;
 const ground=(x,y)=>Ridge.grid.heightAt({x,y});
 // The bar is linear in HP. Zero marks destruction, not an interior divider.
 const plateLimits=RiftContent.lane.plate_fractions.filter(f=>f>0&&f<1);
 const plated=RiftContent.geometry.forts.map(f=>['outer-turret','inner-turret','inhibitor-turret'].includes(f.role));
 const kits=new Map(RiftContent.abilities.map(kit=>[kit.key,kit.spells]));
 const picks=RiftContent.selection;
 const heroPicks=new Map(RiftContent.champions.map(c=>[c.key,{
   selection_radius:c.selection_radius,selection_height:picks.champion_heights[c.key]
 }]));
 // Intersect the cursor ray with the upright selection cylinder. Clip it to
 // the height interval first, then find the closest point to the axis in XZ.
 // The gameplay camera always looks down, including the top of the viewport.
 function cylinder(ray,rec){
   const {origin:o,direction:d}=ray,{x,y,base,pick}=rec;
   if(d.y>=0)return false;
   const near=Math.max(0,(base+rec.pickHeight-o.y)/d.y),far=(base-o.y)/d.y;
   if(near>far)return false;
   const dx=o.x-x,dz=o.z-y,a=d.x*d.x+d.z*d.z;
   const t=a>1e-12?Math.min(far,Math.max(near,-(dx*d.x+dz*d.z)/a)):near;
   return (dx+t*d.x)**2+(dz+t*d.z)**2<=pick.selection_radius**2+1e-7
 }
 const skill=(u,slot)=>kits.get(u.champion.toLowerCase())?.[1+'QWER'.indexOf(slot)];
 // Local clip contact seconds. World cast/impact deadlines remain authoritative.
 const skinContacts={Darius:{Q:4/31,W:.30,E:.33,R:13/30},Ezreal:{Q:.25,W:.24,E:.23,R:.95},
   Morgana:{Q:.28,W:8/30,E:.05,R:.35},Vi:{Q:.10,E:.20,R:.19}};
 const contactFrame={Q:.70,W:.30,E:.55,R:.70};
 const circle=Array.from({length:44},(_,i)=>{
   const angle=i*2*Math.PI/44;
   return [Math.cos(angle),Math.sin(angle)]
 });
 const color=(a,b)=>a===b?'#51d5dc':'#f17468';
 const randColor=[0x79b4fd,0xf0cb7c,0x8cf3ae,0xf299e8,0xffc549,0x70ddfc,0xec785a,0xf378b9,0xfff7b3,0xc589ed];
 const monsterLabel={Wolf:'暗影狼首領',Blue:'蒼藍雕紋魔像',Red:'赤焰紋章樹怪',Raptor:'巨喙鳥',Gromp:'啾吉',Baron:'巴龍納什',Herald:'預示者',Grub:'虛空幼蟲',AncientKrug:'遠古石甲蟲',Krug:'石甲蟲',Scuttle:'河蟹',FirstScuttle:'河蟹'};
 class FloorFog{
  constructor(){
    this.n=236;
    this.data=new Uint8Array(this.n*this.n).fill(255);
    this.map=new T.DataTexture(this.data,this.n,this.n,T.RedFormat,T.UnsignedByteType);
    this.map.magFilter=this.map.minFilter=T.LinearFilter;this.map.needsUpdate=true;
    this.last=-99;this.discs=[];
  }
  attach(layer){
    const patched=new Set();
    layer.traverse(o=>{
      if(!o.isMesh||patched.has(o.material))return;
      const mat=o.material;patched.add(mat);
      const before=mat.onBeforeCompile.bind(mat),tag=mat.customProgramCacheKey();
      mat.onBeforeCompile=(shader,renderer)=>{
        before(shader,renderer);
        shader.uniforms.riftFog={value:this.map};
        shader.vertexShader='varying vec2 visibilityUV;\n'+shader.vertexShader.replace('#include <begin_vertex>',
          '#include <begin_vertex>\nvisibilityUV=(modelMatrix*vec4(transformed,1.0)).xz/14850.0+0.5;');
        shader.fragmentShader='uniform sampler2D riftFog; varying vec2 visibilityUV;\n'+shader.fragmentShader.replace('#include <opaque_fragment>',
          'outgoingLight *= mix(vec3(.18,.23,.32),vec3(1.0),texture2D(riftFog,visibilityUV).r);\n#include <opaque_fragment>');
      };
      mat.customProgramCacheKey=()=>tag+'-visibility-1';mat.needsUpdate=true;
    });
  }
  reset(){this.last=-99;this.data.fill(255);this.map.needsUpdate=true}
  update(f,team){
    if(f.tick===this.last)return;
    this.last=f.tick;const n=this.n,g=this.data;g.fill(0);
    const disc=(p,r)=>{
      const cx=(p.x+half)*n/span-.5,cy=(p.y+half)*n/span-.5,d=r*n/span,rs=d*d;
      const x0=Math.max(0,Math.floor(cx-d)),x1=Math.min(n-1,Math.ceil(cx+d));
      for(let i=Math.max(0,Math.floor(cy-d));i<=Math.min(n-1,cy+d);i++){
        const y2=(cy-i)**2;
        for(let j=x0;j<=x1;j++){
          const idx=i*n+j;if(g[idx]===255)continue;
          const a=1-((cx-j)**2+y2)/rs;
          if(a>0)g[idx]=Math.max(g[idx],Math.min(255,Math.round(a*840)));
        }
      }
    };
    for(const u of f.units)if(u.team===team&&u.hp>0)disc(u.pos,isStructure(u)?1350:u.kind==='Ward'?900:u.kind==='Hero'?1350:1100);
    for(const z of f.areas)if(z.team===team&&z.kind<=1)disc(z.center,z.radius);
    this.map.needsUpdate=true;
  }
 }
 class View{
  static entityKey(id){return key(id)}
  constructor(){
    this.scene=new T.Scene();this.scene.background=new T.Color(0x061921);
    this.world=document.getElementById('world');
    this.glass=document.getElementById('glass');
    this.ctx=this.glass.getContext('2d');
    this.renderer=new T.WebGLRenderer({canvas:this.world,antialias:true,powerPreference:'high-performance',alpha:false,depth:true,stencil:false,preserveDrawingBuffer:false});
    this.renderer.autoClear=true;
    this.camera=new T.PerspectiveCamera(40,1,15,12000);
    this.clipMatrix=new T.Matrix4();this.frustum=new T.Frustum();this.effectBounds=new T.Sphere();
    this.vertices=[];this.crossing=new T.Vector4();
    this.ray=new T.Raycaster();this.ndc=new T.Vector2();this.vec=new T.Vector3();
    this.fog=new FloorFog();
    this.projectiles=[];this.actors=new Map();this.fallen=[];this.effects=[];this.triggers=new Map();
    this.records=[];this.shown=new Map();
    this.forts=RiftContent.geometry.forts.map((_,site)=>({site,hp:1}));
    // Inline the HUD sprite so file:// replays can export the canvas.
    // UI.wad.client 48feab81bbd58efc, atlas region (6,256) 192x34.
    this.turretFrame=new Image();
    this.turretFrame.src='data:image/png;base64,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';
    this.motion=new RiftMotion(tickMs);this.frame=null;this.before=new Map();this.focus={x:0,y:0};
    this.target={x:0,y:0};this.locked=true;this.hover=null;this.frameNo=0;this.pickDebug=false;
    this.wingUntil=new Map();this.spins=new Map();this.hitAt=new Map();this.cues=new Map();
    // Embedded views can load the shared rig without the particle add-on.
    this.garenSpin=typeof GarenSpin==='function'?new GarenSpin(this.scene):null;
    this.preview=null;this.previewRequest=0;this.pinned=new Set();this.warmed=false;
    this.aim=null;this.dim=0;
    this.scene.add(new T.HemisphereLight(0xeaffff,0xaab9d0,1.95));const light=new T.DirectionalLight(0xfff0ce,2.15);
    light.position.set(-600,1400,750);this.scene.add(light);
    this.handPoint=new T.Vector3();
    this.overlay=new T.Group();this.scene.add(this.overlay);
    const shade=document.createElement('canvas');shade.width=shade.height=96;
    const pen=shade.getContext('2d'),brush=pen.createRadialGradient(48,48,0,48,48,48);
    for(const [p,a] of [[0,.97],[.44,.77],[.77,.29],[1,0]])brush.addColorStop(p,'rgba(255,255,255,'+a+')');
    pen.fillStyle=brush;pen.fillRect(0,0,96,96);
    this.shadow=new T.MeshBasicMaterial({map:new T.CanvasTexture(shade),transparent:true,depthWrite:false,opacity:.79,color:0x020d12,side:T.DoubleSide});
    this.shadows=new T.InstancedMesh(new T.CircleGeometry(1,20).rotateX(-Math.PI/2),this.shadow,768);
    this.shadows.frustumCulled=false;this.shadows.count=0;this.shadows.renderOrder=0;this.scene.add(this.shadows);
    this.matrix=new T.Matrix4();
    this.resize()
  }
  resize(){
    const w=this.w=innerWidth,h=this.h=innerHeight;
    // Aim for 1440 render lines on HiDPI screens. Keep HUD and input in CSS pixels.
    // Three floors fractional drawing-buffer sizes, so guard against 1439.999… .
    const ratio=this.ratio=Math.min(devicePixelRatio,Math.max(1,1440/h+Number.EPSILON));
    this.renderer.setPixelRatio(ratio);this.renderer.setSize(w,h,false);
    this.glass.width=this.world.width;this.glass.height=this.world.height;
    this.ctx.setTransform(this.glass.width/(w||1),0,0,this.glass.height/(h||1),0,0);
    this.camera.aspect=w/h;this.camera.updateProjectionMatrix()
  }
  async load(progress,previewKey){
    // Existing embedded viewers with no lobby still request the whole scene.
    await Promise.all([
      RiftScene.load(this.renderer,(d,n)=>progress(.9*d/n)),
      this.loadWorld(),
      previewKey?RiftModels.ensure(this,previewKey):null
    ]);
    RiftScene.draw(this,{forts:this.forts});this.fog.attach(this.rift);
    if(this.worldLoaded)this.arenaFX=new RiftWorld.Player(this);
    this.cam(0,0);
    const mats=new Set();this.rift.traverse(o=>{if(o.material?.map)mats.add(o.material.map)});
    let loaded=0;
    for(const tex of mats){
      this.renderer.initTexture(tex);
      if(++loaded%24===0){progress(.90+.09*loaded/mats.size);await new Promise(requestAnimationFrame)}
    }
    // Map geometry and the chosen preview are ready. Decode common lane,
    // jungle and ward rigs behind the draft without loading the other heroes.
    if(previewKey){
      this.common=RiftModels.load(this,()=>{},RiftModels.rosterKeys([])).catch(e=>{
        // A failed prefetch is retried through the visible match loader.
        console.warn('共用模型將在進場時重試',e)
      })
    }else await this.prepareBattle(RiftHUD.defaultLineup);
    progress(1)
  }
  async loadWorld(){
    try{
      if(!globalThis.RiftWorld)await new Promise((ok,fail)=>{
        const script=document.createElement('script');
        script.src='./client/world.js';
        script.onload=()=>{script.remove();ok()};
        script.onerror=()=>{script.remove();fail(Error('world.js'))};
        document.head.append(script)
      });
      await RiftWorld.load();
      this.worldLoaded=true
    }catch(e){console.warn('未載入防禦塔與河道補充素材，保留基本模型',e)}
  }
  async prepareEffects(roster){
    // Load the optional local script without fetch(), which requires an
    // HTTP origin. Leave the original combat cues available on failure.
    if(!globalThis.RiftEffects){
      await new Promise((resolve,reject)=>{
        const js=document.createElement('script');
        js.src='./client/effects.js';
        js.onload=()=>{js.remove();resolve()};
        js.onerror=()=>{js.remove();reject(Error('effects.js'))};
        document.head.append(js)
      })
    }
    this.fx??=new RiftEffects.Player(this);
    await this.fx.load();
    try{await this.fx.loadSpells(roster)}
    catch(e){console.warn('原皮特效無法使用，保留基本戰鬥提示',e)}
    try{await this.arenaFX?.prepare()}
    catch(e){console.warn('未載入地圖粒子，保留基本提示',e)}
    if(roster.some(h=>h.key==='ashe')){
      try{await this.fx.loadArrows()}
      catch(e){console.warn('冰箭模型無法使用，改用光箭',e)}
    }
  }
  async prepareBattle(roster,progress=()=>{}){
    this.warmed=false;
    this.sceneReset();
    const keys=RiftModels.rosterKeys(roster);
    this.pinned=new Set(keys);
    RiftModels.trim(this.pinned,0);
    progress(.04,'確認戰場資源');
    await this.common;
    await RiftModels.load(this,(n,total)=>progress(.04+.48*n/total,'載入戰場與英雄模型'),keys);
    progress(.53,'準備技能特效');
    try{await this.prepareEffects(roster)}
    catch(e){console.warn('戰鬥特效無法使用，保留基本戰鬥提示',e)}
    if(this.garenSpin&&!this.garenSpin.assets){
      try{await this.garenSpin.load(this.renderer)}
      catch(e){console.warn('略過選用的旋轉特效',e);this.garenSpin=null}
    }
    progress(.68,'綁定英雄動作');
    // Reuse the preview rig. Duplicate champions still need separate mixers.
    const samples=[];
    const actors=keys.filter(k=>!roster.some(h=>k===h.key+'-base')).concat(roster.map(h=>h.key+'-base'));
    try{
      for(const key of actors){
        const obj=RiftModels.take(key,this.scene);
        samples.push(obj);obj.prepareCombat();obj.place(0,0,0,0,'idle',0,0,1,null);
        if(samples.length%10===0)await new Promise(requestAnimationFrame)
      }
      progress(.78,'預熱戰場與光效');
      await this.warmScene(progress)
    }finally{
      for(const actor of samples)RiftModels.drop(actor)
    }
    this.warmed=true;
    progress(.98,'準備進場')
  }
  async warmScene(progress){
    // compileAsync alone leaves the first program log read until render.
    // Submit the optional zero-count emitters in this loading pass too.
    const previewFx=this.garenSpin?.createSlot();
    if(this.fx?.ready)this.fx.warm();
    this.cam(0,0);
    try{
      await this.renderer.compileAsync(this.scene,this.camera);
      this.renderer.render(this.scene,this.camera)
    }finally{
      this.fx?.reset();
      if(previewFx){
        previewFx.root.removeFromParent();
        // Dispose temporary instance buffers, keep shared shaders/textures.
        for(const {mesh} of previewFx.emitters){mesh.dispose();mesh.geometry.dispose()}
      }
    }
    if(this.mapWarm)return;
    let step=0;
    for(const [x,y]of [[-4050,2400],[3450,-2550],[-5700,-5700],[6000,6000],[-5830,5670],[5470,-5560],[0,0]]){
       this.cam(x,y);this.renderer.render(this.scene,this.camera);
       progress(.80+.16*(++step/7),'預熱戰場與光效');
       await new Promise(requestAnimationFrame)
    }
    this.mapWarm=true
  }
  cam(x,y,preview=false){
    const draft=preview&&this.drafting;
    const pitch=(preview?32:56)*Math.PI/180,d=preview?(draft?845:755):2306;
    const a=preview?ground(x,y)+this.preview.display.preview_height-(draft?36:0):0;
    this.camera.position.set(x,a+d*Math.sin(pitch),y+d*Math.cos(pitch));
    this.camera.lookAt(x,a,y);this.camera.updateMatrixWorld(true);
    this.clipMatrix.multiplyMatrices(this.camera.projectionMatrix,this.camera.matrixWorldInverse);
    this.frustum.setFromProjectionMatrix(this.clipMatrix)
  }
  pointerRay(px,py){
    this.ndc.set(px/this.w*2-1,1-2*py/this.h);
    this.ray.setFromCamera(this.ndc,this.camera);
    return this.ray.ray
  }
  ground(px,py){
    const ray=this.pointerRay(px,py);let lo=0,hi=11500;
    for(let i=0;i<19;i++){
      const p=ray.at((lo+hi)*.5,this.vec);
      if(p.y>ground(p.x,p.z))lo=(lo+hi)*.5;else hi=(lo+hi)*.5;
    }
    const p=ray.at(hi,this.vec);
    return {x:Math.min(half,Math.max(-half,p.x)),y:Math.min(half,Math.max(-half,p.z))}
  }
  project(x,y,h=0){
    const q=this.vec.set(x,h,y).project(this.camera);
    return {x:(1+q.x)*this.w*.5,y:(1-q.y)*this.h*.5,z:q.z}
  }
  actorPoint(x,y,dy=0){return this.project(x,y,ground(x,y)+dy)}
  async showHero(index){
    const ticket=++this.previewRequest,key=RiftContent.champions[index].key+'-base';
    if(this.preview?.key===key)return;
    try{await RiftModels.ensure(this,key)}
    catch(e){if(ticket===this.previewRequest)throw e;return}
    if(ticket===this.previewRequest){
      if(this.preview)RiftModels.drop(this.preview);
      this.preview=RiftModels.take(key,this.scene);this.fog.reset()
    }
    RiftModels.trim(this.pinned)
  }
  sceneReset(){
    this.previewRequest++;
    if(this.preview){RiftModels.drop(this.preview);this.preview=null}
    for(const v of this.actors.values())RiftModels.drop(v);
    for(const body of this.fallen)RiftModels.drop(body.actor);
    this.fallen.length=0;this.actors.clear();this.before.clear();this.triggers.clear();this.shown.clear();
    this.spins.clear();this.wingUntil.clear();this.hitAt.clear();this.cues.clear();this.garenSpin?.reset();
    this.fx?.reset();this.arenaFX?.clear();
    this.indicators?.clear();
    this.motion.reset();this.frame=null;this.effects.length=0;this.projectiles.length=0;this.fog.reset();
    for(const v of this.forts)v.hp=1;
    this.records.length=0;this.hover=null;this.world.classList.remove('can-attack');
    this.locked=true;this.shadows.count=0;
    if(this.rift)RiftScene.draw(this,{forts:this.forts});
  }
  lobby(now,dt){
    if(!this.preview)return;
    const x=-205,y=224,h=ground(x,y);
    this.cam(x,y,true);
    const scale=this.preview.display.preview_scale;
    this.preview.place(x,h,y,-.21+Math.sin(now/4800)*.32,'idle',dt,now,1,null,scale);
    this.shadows.count=0;this.contact(x,y,h,111);this.shadows.instanceMatrix.needsUpdate=true;
    this.ctx.clearRect(0,0,this.w,this.h);
    this.renderer.render(this.scene,this.camera);
  }
  contact(x,y,h,r){
    if(this.shadows.count>=768)return;
    this.matrix.makeScale(r,1,r*.72).setPosition(x+6,h+5,y+5);
    this.shadows.setMatrixAt(this.shadows.count++,this.matrix)
  }
  frameIn(f,now,initial=false){
    // Keep ingress free of combat side effects: an incoming frame may be
    // several ticks ahead of what the viewer is currently watching.
    this.motion.add(f,now,initial)
  }
  // Only the observing seat supplies a stance deadline. Never borrow it
  // for the same champion on another seat or infer it from armor or speed.
  stance(u,action){
    const f=this.frame;
    if(u.seat!==f.seat||!u.champion||!(f.me.stance>f.tick))return null;
    const label='stance_'+action;
    return RiftModels.clips(RiftModels.name(u))?.[label]?label:null
  }
  cue(id,slot,rule,tick){
    const light=rule.cue;
    if(!light)return;
    const start=tick*tickMs+(light.frame??0)*1000/30;
    // Visual accents only. No extra timers, particles or hit inference.
    this.cues.set(id,{...light,slot,start,until:start+160})
  }
  attackPose(u,event=null){
    // Basic and BasicRelease may arrive in one batch. Use its deadline to
    // pose the windup, but wait for the displayed release to show a strike.
    const sample=event&&this.motion.attackSamples.get(event);
    const row=sample?.byId.get(u.id.slot);
    const state=row?.id.generation===u.id.generation?row:u;
    const start=event?.tick??null;
    const id=key(u.id),target=key(event?.target??u.target);
    const next=sample?.frame.events.find(e=>e.id>event.id&&key(e.source)===id&&
        (e.kind==='Basic'||e.kind==='BasicRelease'));
    const finish=next?(next.kind==='BasicRelease'&&key(next.target)===target?next.tick:null)
      :state.windup>start?state.windup:null;
    let clip=(u.garen_q_active||state.garen_q_active)?'Q':(u.attack_buff??state.attack_buff);
    // Activation, Basic and BasicRelease may all arrive in one batch.
    // Only use public activations already reached on this exact tick.
    const profile=RiftAnimation.profile(u.champion);
    let variant=this.stance(u,'attack');
    if(sample&&profile&&!clip){
      for(const e of sample.frame.events){
        if(e.tick!==start||e.id>=event.id||key(e.source)!==id||!e.kind?.Release)continue;
        const rule=profile[e.kind.Release];
        if(rule?.empower)clip=rule.slot;
        if(rule?.stance?.attack)variant='stance_attack';
      }
    }
    const recovery=clip ? .33 : .28;
    return {anim:'attack',swing:true,clip:clip??variant,start,finish,target,recovery,
      until:(finish??start)*tickMs+recovery*1000}
  }
  present(f,now,reset){
    const prev=this.frame;
    this.before.clear();
    if(prev&&!reset)for(const u of prev.units)this.before.set(key(u.id),u);
    this.arenaFX?.update(f,this.shown,this.before,reset||!prev);
    this.frame=f;this.team=f.seat<5?'Blue':'Red';
    if(!prev||reset){
      if(!prev){this.focus={...f.me.pos};this.locked=true}
      this.effects.length=0;this.fog.reset();this.garenSpin?.reset();
      this.spins.clear();this.wingUntil.clear();this.hitAt.clear();this.cues.clear();this.triggers.clear();
      for(const actor of this.actors.values())RiftModels.drop(actor);
      this.actors.clear();
      for(const body of this.fallen)RiftModels.drop(body.actor);
      this.fallen.length=0
    }
    let fortChanged=false,reward=null;
    for(const u of f.units)if(isStructure(u)&&this.forts[u.site]){
      if((this.forts[u.site].hp<=0)!==(u.hp<=0))fortChanged=true;
      this.forts[u.site].hp=u.hp;
    }
    for(const [id,cue] of this.cues)if(now>=cue.until||!this.shown.has(id))this.cues.delete(id);
    for(const [id,at] of this.hitAt)if(now-at>=80||!this.shown.has(id))this.hitAt.delete(id);
    for(const [id,end] of this.wingUntil)if(f.tick>=end)this.wingUntil.delete(id);
    for(const [id,trigger] of this.triggers){
      if(trigger.until<now||!trigger.rule&&trigger.cast&&f.tick>trigger.cast.finish+trigger.recovery)this.triggers.delete(id);
    }
    for(const e of f.events){
      const start=e.tick*tickMs;
      const id=key(e.source);
      if(e.kind==='LastHit'&&id===key(f.me.id)&&e.value>0&&now-start<1000){
        if(reward?.tick===e.tick)reward.gold+=e.value;
        else{
          const row=this.effects.filter(fx=>fx.kind==='gold'&&now-fx.start<440).length;
          reward={kind:'gold',tick:e.tick,start,p:{...f.me.pos},gold:e.value,row:row%3};
          this.effects.push(reward)
        }
      }
      if(e.kind==='Death'&&e.target?.slot>=10&&e.target.slot<40){
        this.forts[e.target.slot-10].hp=0;fortChanged=true;
      }
      if(e.kind==='Basic'||e.kind==='BasicRelease'){
        const u=this.shown.get(id);
        if(!u?.hp)continue;
        if(e.kind==='Basic'){
          this.triggers.set(id,u.champion?this.attackPose(u,e):
            {anim:'attack',start:e.tick,until:start+600,ms:540,target:key(e.target)});
        }else if(u.champion){
          let attack=this.triggers.get(id);
          if(!attack?.swing||attack.released||attack.target!==key(e.target)){
            attack=this.attackPose(u);
            attack.target=key(e.target);
            this.triggers.set(id,attack)
          }
          attack.finish=e.tick;attack.released=true;
          attack.until=start+attack.recovery*1000
        }
        continue
      }
      if(e.kind?.ChannelComplete||e.kind==='Interrupted'){
        const pose=this.triggers.get(id);
        if(pose?.sustained&&(!e.kind.ChannelComplete||e.kind.ChannelComplete===pose.slot)){
          this.triggers.delete(id)
        }
      }
      if(e.kind?.Release||e.kind?.Channel){
        const actor=this.shown.get(id);
        if(!actor?.champion)continue;
        const slot=e.kind.Release??e.kind.Channel,def=skill(actor,slot);
        const rule=RiftAnimation.profile(actor.champion)?.[slot];
        if(rule&&e.kind.Release){
          const pose=RiftAnimation.release(rule,this.triggers.get(id),e.tick,key(e.target));
          if(pose)this.triggers.set(id,pose);
          else this.triggers.delete(id);
          if(!rule.timed)this.cue(id,slot,rule,e.tick);
          continue
        }
        if(actor.champion==='Garen'&&slot==='E'){
          this.spins.set(id,{anim:'spin',start:e.tick,sustained:true,until:Infinity});
          this.triggers.delete(id);continue
        }
        // Only a visible, successful release can start the sustained pose.
        if(actor.champion==='Morgana'&&slot==='R'){
          this.wingUntil.set(id,e.tick+ticksFor(def.effects.find(e=>e.triggers.includes('OnRelease')).duration_ms))
        }
        if(e.kind.Channel){
          const channel=def?.channel,charge=def?.charge;
          const duration=charge?.max_hold_ms??channel?.duration_ms;
          if(duration){
            this.triggers.set(id,{anim:charge?'charge':'channel',slot,start:e.tick,rule,
              sustained:true,until:(e.tick+ticksFor(duration))*tickMs})
          }
          continue
        }
        if(def?.cast>0||actor.cast_pose?.slot===slot)continue;
        if((actor.champion==='Garen'&&slot==='Q')||def?.effects.some(e=>e.basic_effects[0].EmpowerAttack)){
          // Arming an attack resets the previous pose. The swing starts on Basic.
          this.triggers.delete(id);
          const model=this.actors.get(id);
          if(model)model.lock=0;
        }else if(!(actor.champion==='Garen'&&slot==='W')){
          this.triggers.set(id,{anim:slot,start:e.tick,until:start+630,ms:585,target:key(e.target)});
        }
      }
      if(e.kind==='Hit'&&e.value>0&&now-start<720){
        const target=key(e.target),unit=this.shown.get(target);
        if(unit?.hp>0&&(unit.champion||this.arenaFX?.mobs.has(target))&&now-start<80)this.hitAt.set(target,start);
        if(unit&&(id===key(f.me.id)||key(e.target)===key(f.me.id)))this.effects.push({kind:'damage',start,p:unit.pos,hp:Math.max(1,Math.round(e.value)),hurt:id!==key(f.me.id)});
      }
      if(e.kind==='Death'&&e.target){
        const target=key(e.target),u=this.before.get(target);
        for(const action of this.triggers.values()){
          if(action.vanish&&action.primary===target){
            RiftAnimation.primaryLost(action,e.tick,u??this.shown.get(target),f.units)
          }
        }
        const river=this.arenaFX&&RiftWorld.wild(u);
        if(u&&now-start<520&&!river&&!(this.arenaFX&&u.kind==='Turret'))this.effects.push({kind:'death',start,p:u.pos});
        const actor=this.actors.get(target);
        if(actor?.clips.death&&actor.root.visible){
          this.actors.delete(target);
          actor.restoreWings();
          if(actor.hitLight)actor.hitLight.value=0;
          const death=actor.clips.death2&&e.target.slot%2?'death2':'death';
          actor.pose(death,0,river?0:1,true);
          const duration=actor.clips[death].duration*1000;
          const life=river?duration:Math.min(u?.champion?2200:1050,duration);
          this.fallen.push({actor,start,river,until:start+life})
        }
        this.triggers.delete(target);this.wingUntil.delete(target);this.spins.delete(target);this.hitAt.delete(target);this.cues.delete(target);
      }
    }
    // Stop the pose on a canceled windup. After release, walking may replace
    // the recovery animation without affecting an arrow already in flight.
    for(const u of f.units){
      if(u.kind!=='Hero')continue;
      const id=key(u.id),attack=this.triggers.get(id),cast=u.cast_pose;
      if(!u.hp){this.spins.delete(id);this.triggers.delete(id);this.cues.delete(id);continue}
      if(u.champion==='Garen'){
        const spin=this.spins.get(id);
        if(attack?.swing&&attack.start>=f.sampleTick)this.spins.delete(id);
        else if(u.spin&&!spin)this.spins.set(id,{anim:'spin',start:f.sampleTick,sustained:true,until:Infinity});
        else if(!u.spin&&spin&&f.sampleTick>spin.start)this.spins.delete(id);
      }
      const profile=RiftAnimation.profile(u.champion);
      if(profile&&cast&&f.tick<=cast.finish&&!(attack?.start>cast.start)&&attack?.releasedAt!==cast.finish){
        const rule=profile[cast.slot];
        if(attack?.cast?.finish!==cast.finish||attack.anim!==cast.slot){
          this.triggers.set(id,RiftAnimation.cast(rule,cast));
          this.cue(id,cast.slot,rule,cast.start)
        }
        continue
      }
      if(!profile&&cast&&(!attack?.swing||attack.start==null||attack.start<cast.start)){
        if(attack?.cast?.finish!==cast.finish||attack?.anim!==cast.slot){
          // An instant release can precede the first pose snapshot (Darius Q).
          // Refine that exact action in place so the mixer does not restart.
          const pose=attack?.anim===cast.slot&&attack.start===cast.start?attack:{anim:cast.slot};
          pose.cast=cast;pose.until=Infinity;pose.recovery=ticksFor(250);
          pose.contact=skinContacts[u.champion]?.[cast.slot]??null;
          // Finish the native sweep unless movement or a new order intervenes.
          if(u.champion==='Darius'&&cast.slot==='Q'){
            const duration=RiftModels.clips('darius-base')?.Q?.duration;
            if(duration>pose.contact)pose.recovery=ticksFor(1000*(duration-pose.contact))
          }
          this.triggers.set(id,pose);
        }
        continue;
      }
      const moving=u.moving.x**2+u.moving.y**2>.05;
      if(attack?.sustained){
        const fx=u.effects;
        if(f.sampleTick>attack.start&&(fx.stunned>f.tick||fx.silenced>f.tick||
            (attack.anim==='charge'?(u.seat===f.seat?f.me.charge_start==null:fx.slowed<=f.tick):moving))){
          this.triggers.delete(id)
        }
        continue
      }
      if(!attack&&u.champion==='Vi'&&u.seat===f.seat&&f.me.charge_start!=null){
        const start=f.me.charge_start,hold=skill(u,'Q').charge?.max_hold_ms;
        if(hold&&f.tick<start+ticksFor(hold))this.triggers.set(id,{
          anim:'charge',slot:'Q',start,sustained:true,until:(start+ticksFor(hold))*tickMs});
        continue
      }
      if(profile?.dash&&u.dash&&!attack?.swing&&attack?.rule!==profile.dash){
        // A dash may start after the projectile and its original cast have ended.
        this.triggers.set(id,RiftAnimation.release(profile.dash,null,f.sampleTick));
        continue
      }
      if(attack?.rule){
        const next=RiftAnimation.advance(attack,u,f,RiftModels.clips(RiftModels.name(u)));
        if(next)this.triggers.set(id,next);
        else this.triggers.delete(id);
        continue
      }
      if(attack?.cast){
        if(f.sampleTick<=attack.cast.finish||f.tick>attack.cast.finish+1&&moving)this.triggers.delete(id);
        continue;
      }
      if(!attack&&u.windup>f.tick){
        this.triggers.set(id,this.attackPose(u))
      }else if(attack?.swing){
        if(attack.released?moving&&f.sampleTick>attack.finish:
            !u.windup&&(attack.start==null||f.sampleTick>attack.start)){
          this.triggers.delete(id)
        }
      }
    }
    for(const id of this.before.keys()){
      if(!this.shown.has(id)){this.triggers.delete(id);this.wingUntil.delete(id);this.spins.delete(id)}
    }
    this.garenSpin?.observe(f,this.actors,this.spins);
    if(fortChanged)RiftScene.draw(this,{forts:this.forts});
    this.fog.update(f,this.team)
  }
  record(u,x,y,base,p){
    // Keep model and health bar dimensions independent of click tolerance.
    const radius=u.radius;
    const tall=u.kind==='Hero'?238:isStructure(u)?(u.kind==='Turret'?500:290):
      this.arenaFX&&RiftWorld.dragon(u)?(u.monster==='Elder'?622:507):
      this.arenaFX&&RiftWorld.herald(u)?435:
      u.kind==='Monster'?Math.min(420,2*radius+98):u.kind==='Ward'?93:u.kind==='Summon'?195:117;
    const top=this.project(x,y,base+tall).y;
    const r=Math.max(10,Math.abs(this.project(x+Math.max(26,radius),y,base).x-p.x));
    const pick=u.champion?heroPicks.get(u.champion.toLowerCase()):picks.units[u.kind];
    const pickHeight=(u.team==='Red'?pick?.red_selection_height:null)??pick?.selection_height;
    return {x,y,u,p,r,h:p.y-top,top,base,pick,pickHeight}
  }
  pickCenter(rec){
    return rec.pick?this.project(rec.x,rec.y,rec.base+rec.pickHeight*.5):{x:rec.p.x,y:rec.p.y-rec.h*.35}
  }
  hit(x,y,mode='any',kinds=null){
    let chosen=null,nearest=Infinity,ray;
    for(const rec of this.records){
      const {u,p,r,h}=rec;
      if(!u.hp||mode==='enemy'&&!u.attackable||mode==='ally'&&u.team!==this.team)continue;
      if(kinds&&!kinds.includes(u.kind)&&!kinds.includes(RiftContent.unit_groups[u.kind]))continue;
      let dx,dy;
      if(rec.pick){
        ray??=this.pointerRay(x,y);
        if(!cylinder(ray,rec))continue;
        const center=this.pickCenter(rec);
        dx=x-center.x;dy=y-center.y
      }else{
        // Retain the existing screen ellipse for uncalibrated unit kinds.
        dx=x-p.x;dy=y-(p.y-h*.35);
        if((dx/r)**2+(dy/Math.max(h*.62,r))**2>1)continue
      }
      // Compare in CSS pixels. Dividing by radius would favor larger bodies
      // even when a smaller unit is closer to the pointer.
      const d=dx*dx+dy*dy;
      if(d<nearest||d===nearest&&u.id?.slot<chosen?.id?.slot){chosen=u;nearest=d}
    }
    return chosen
  }
  // Spells that opt in may snap a missed click to the nearest visible ally.
  // Use interpolated world positions, never screen pixels or extra cast range.
  forgivenAlly(point,kinds,radius){
    if(!(radius>0))return null;
    let best=null,limit=radius*radius;
    for(const {u,x,y} of this.records){
      if(!u.hp||u.team!==this.team||!kinds.includes(u.kind))continue;
      const d=(x-point.x)**2+(y-point.y)**2;
      if(d<limit||d===limit&&(!best||u.id.slot<best.id.slot)){
        best=u;limit=d
      }
    }
    return best
  }
  effectVisible(p,h,r){
    this.effectBounds.center.set(p.x,h,p.y);
    this.effectBounds.radius=r;
    return this.frustum.intersectsSphere(this.effectBounds)
  }
  overlayVertex(i,x,y,h=ground(x,y)+16){
    const v=this.vertices[i]??=new T.Vector4();
    v.set(x,h,y,1).applyMatrix4(this.clipMatrix)
  }
  overlayPolygon(count,stroke,width,fill){
    // Canvas doesn't clip 3D paths. Clip at the WebGL near plane before dividing
    // by w, or edges behind the camera can flip across the entire viewport.
    const c=this.ctx;
    let a=this.vertices[count-1],da=a.z+a.w,started=false;
    const emit=v=>{
      const x=(1+v.x/v.w)*this.w*.5,y=(1-v.y/v.w)*this.h*.5;
      if(started)c.lineTo(x,y);
      else{c.beginPath();c.moveTo(x,y);started=true}
    };
    for(let i=0;i<count;i++){
      const b=this.vertices[i],db=b.z+b.w;
      if((da>=0)!==(db>=0))emit(this.crossing.lerpVectors(a,b,da/(da-db)));
      if(db>=0)emit(b);
      a=b;da=db
    }
    if(!started)return;
    c.closePath();
    if(fill){c.fillStyle=fill;c.fill()}
    c.strokeStyle=stroke;c.lineWidth=width;c.stroke()
  }
  ring(p,r,stroke,width=2,fill=''){
    const h=ground(p.x,p.y)+7;
    if(!this.effectVisible(p,h,r))return;
    for(let i=0;i<circle.length;i++){
      const [dx,dy]=circle[i];
      this.overlayVertex(i,p.x+r*dx,p.y+r*dy,h)
    }
    this.overlayPolygon(circle.length,stroke,width,fill)
  }
  marker(p,attack=false){this.effects.push({kind:attack?'attack':'move',p,start:performance.now()})}
  drawTurretBar(rec){
    const {u,x,y,base}=rec,c=this.ctx;
    const p=this.project(x,y,base+425);
    // Measured in the 720p lane footage and the 2160p practice capture.
    const w=Math.round(Math.max(108,178+(this.h-720)*308/1440)),h=Math.round(w*61/486);
    const left=Math.round(p.x-w/2),top=Math.round(p.y-h*.39);
    if(top+h<0||top>this.h||left+w<0||left>this.w)return;
    if(this.turretFrame.naturalWidth)c.drawImage(this.turretFrame,left,top,w,h);
    // Inner bevel of the 192 x 34 frame. Keep dividers inside the well.
    const inset=Math.round(w*11/192),width=w-2*inset;
    const bx=left+inset,by=top+Math.round(h*7/34),bh=Math.round(h*24/61);
    const ally=u.team===this.team,shade=c.createLinearGradient(0,by,0,by+bh);
    shade.addColorStop(0,ally?'#284d6c':'#833a35');
    shade.addColorStop(.06,ally?'#4c98d8':'#ce756b');
    shade.addColorStop(.19,ally?'#4d9adb':'#c86f65');
    shade.addColorStop(.23,ally?'#3c7aaa':'#ad3c31');
    shade.addColorStop(.85,ally?'#31628b':'#942418');
    shade.addColorStop(1,ally?'#31628b':'#942418');
    const fill=Math.max(0,Math.min(1,u.hp/u.max_hp));
    c.fillStyle=shade;c.fillRect(bx,by,Math.round(width*fill),bh);
    if(!plated[u.site])return;
    c.fillStyle='#020914cc';
    const cut=Math.max(1,Math.round(w/137));
    for(const limit of plateLimits){
      c.fillRect(bx+Math.round(width*limit-cut/2),by,cut,bh)
    }
  }
  drawBar(rec,now){
    const {u,p,r}=rec,hero=u.kind==='Hero',me=u.seat===this.frame.seat,fort=isStructure(u);
    const lift=hero&&(this.fx?.roster?.lift(key(u.id),this.frame.tick)||this.fx?.extra?.lift(key(u.id),this.frame.tick));
    // Give the emerging grub room above its crest without moving its hit area.
    const barHeight=lift?238+lift:this.arenaFX&&u.monster==='Grub'?320:0;
    const top=barHeight?this.project(rec.x,rec.y,rec.base+barHeight).y:rec.top;
    if(u.hp<=0)return;
    if(u.kind==='Turret')return this.drawTurretBar(rec);
    if(RiftContent.unit_groups[u.kind]==='Summon'&&u.hp>=u.max_hp&&this.hover!==u)return;
    const c=this.ctx,big=hero||fort||u.kind==='Monster'&&u.max_hp>1800;
    const epic=this.arenaFX&&u.kind==='Monster'&&(RiftWorld.herald(u)||RiftWorld.dragon(u));
    const w=hero?111:fort?143:epic?136:big?82:Math.max(32,Math.min(63,r*1.55)),h=hero?10:fort?9:epic?12:big?7:4;
    const left=Math.round(p.x-w/2),y=Math.round(top-h-4),ally=u.team===this.team;
    if(top<0||top>this.h||left< -w||left>this.w)return;
    c.fillStyle='#080d11e8';c.fillRect(left-2,y-2,w+4,h+(hero&&u.max_mana?8:4));
    c.fillStyle='#311e21';c.fillRect(left,y,w,h);
    const pct=Math.min(1,Math.max(0,u.hp/u.max_hp));
    c.fillStyle=me?'#67ca46':ally?'#3ab1cd':u.team==='Neutral'?'#e28047':'#dc4942';c.fillRect(left,y,Math.round(w*pct),h);
    c.fillStyle='#fffffc3d';c.fillRect(left,y,Math.round(w*pct),2);
    if(hero||big){
      // Never submit more tick marks than a 111px bar can distinguish.
      // Choose the next readable health increment, including stress dummies.
      let step=100;
      while(u.max_hp/step>w/3)step*=5;
      const count=hero?Math.max(1,Math.floor(u.max_hp/step)):5;
      c.fillStyle='#04131aa6';for(let j=1;j<count;j++)c.fillRect(left+Math.floor(w*j/count),y,1,j%5===0?h:h*.52);
    }
    if(epic){
      c.save();c.font='bold 13px Spiegel, sans-serif';c.textAlign='center';
      c.lineWidth=3;c.strokeStyle='#15120f';c.fillStyle='#fffcf3';
      const label=String(Math.ceil(u.hp));
      c.strokeText(label,p.x,y+h-1);c.fillText(label,p.x,y+h-1);c.restore()
    }
    const shield=u.effects.shield+u.effects.magic_shield;
    if(shield>0){
      const n=Math.min(w,Math.round(w*shield/u.max_hp));
      c.fillStyle=u.effects.magic_shield>0?'#d67cff':'#ebf2ff';c.fillRect(left+Math.min(w-n,Math.floor(pct*w)),y,n,h);
    }
    if(hero&&u.max_mana>0){c.fillStyle='#178bcd';c.fillRect(left,y+h+2,Math.round(w*u.mana/u.max_mana),3)}
    if(hero){
      c.fillStyle='#071925';c.fillRect(left-21,y-3,21,21);
      c.strokeStyle=me?'#ddc982':'#634d29';c.lineWidth=1;c.strokeRect(left-21.5,y-3.5,21,21);
      c.font='600 13px Spiegel, sans-serif';c.textAlign='center';c.fillStyle='#fff4d8';c.fillText(u.level,left-11,y+12);
      if(u.marked){
        const n=Math.min(5,u.marked);
        c.fillStyle='#ffd688';
        for(let j=0;j<n;j++)c.fillRect(left+j*7,y+h+7,5,3)
      }
      const attack=this.triggers.get(key(u.id));
      if(u.cast_pose||attack?.swing&&!attack.released&&attack.start!=null&&attack.finish!=null){
        const start=u.cast_pose?.start??attack.start,finish=u.cast_pose?.finish??attack.finish;
        const progress=Math.min(1,Math.max(0,(this.frame.tick-start)/Math.max(1,finish-start)));
        c.fillStyle='#141e24';c.fillRect(left,y+h+11,w,3);
        c.fillStyle=u.cast_pose?'#fce090':ally?'#9ce5f7':'#ff9967';
        c.fillRect(left,y+h+11,w*progress,3)
      }
      const name=(RiftHUD.champions.find(h=>h.key===u.champion.toLowerCase())||RiftHUD.defaultLineup[u.seat]).cn;
      const state=u.effects.stunned>this.frame.tick?'暈眩':u.effects.rooted>this.frame.tick?'定身':u.effects.silenced>this.frame.tick?'沉默':'';
      c.font='bold 13px "Microsoft JhengHei", sans-serif';c.strokeStyle='#000d';c.lineWidth=3;c.lineJoin='round';
      const label=state||name;c.strokeText(label,p.x,y-7);c.fillStyle=state?'#ffde93':me?'#ffefbb':'#fcf9f2';c.fillText(label,p.x,y-7)
    }else if(fort||big){c.font='600 12px Spiegel, sans-serif';c.textAlign='center';c.fillStyle='#f5eeda';c.fillText(Math.ceil(u.hp),p.x,y-6)}
  }

  attachedLight(actor,now){
    const cue=actor.cue,anchor=actor.cueBone;
    if(!cue||!anchor||now<cue.start||now>=cue.until)return;
    const pos=this.handPoint.setFromMatrixPosition(anchor.matrixWorld);
    const p=this.project(pos.x,pos.z,pos.y);
    if(p.z< -1||p.z>1)return;
    const c=this.ctx,r=this.h*.021;
    const halo=c.createRadialGradient(p.x,p.y,0,p.x,p.y,r);
    halo.addColorStop(0,'#fffad6ed');halo.addColorStop(.25,cue.ink+'c0');halo.addColorStop(1,cue.ink+'00');
    c.save();c.globalCompositeOperation='lighter';c.globalAlpha=(cue.until-now)/(cue.until-cue.start);
    c.fillStyle=halo;c.fillRect(p.x-r,p.y-r,2*r,2*r);c.restore()
  }
  handEffect(u,actor,tick){
    // Draw after the skeleton matrices have been updated. Keep a short trail
    // in world space so camera pans and stationary replays cannot smear it.
    const action=actor.current,t=actor.trigger;
    if(!action)return;
    const strike=actor.strike;
    if(t?.swing&&!strike)return; // A raised weapon is not a confirmed attack.
    const charge=action.getClip()===actor.clips.charge;
    const slot=charge?'charge':t?.clip||t?.anim;
    if(!strike&&!charge&&(!contactFrame[slot]||actor.clips[slot]!==action.getClip()))return;
    const axe=u.champion==='Darius',vi=u.champion==='Vi',arcane=u.champion==='Ezreal';
    const left=arcane||(vi&&slot==='E')||(u.champion==='Morgana'&&slot==='E');
    const grip=strike?actor.weapon:actor.grips[left?'L':'R'];
    if(!grip)return;
    const contact=vi&&slot==='Q' ? .115 : contactFrame[slot];
    const power=strike?1-(tick-strike.finish)*tickMs/95:charge ? .6 : Math.max(0,1-Math.abs(action.time-contact)/(axe ? .24 : .32));
    if(!power)return;
    const pos=this.handPoint.set(0,axe ? -.38 : vi ? -.185 : strike ? 0 : -.11,axe ? 1.04 : strike&&!vi ? 0 : .05).applyMatrix4(grip.matrixWorld);
    const p=this.project(pos.x,pos.z,pos.y);
    if(p.z< -1||p.z>1)return;
    const ink=strike&&!axe&&!vi?'#ffda88':axe?'#ff5530':vi?'#4eeaff':arcane?'#ffcc48':'#cf6aff';
    const c=this.ctx;
    c.save();c.globalCompositeOperation='lighter';c.globalAlpha=power;
    if(strike||!charge&&(axe||vi)){
      if(actor.trail?.trigger!==t)actor.trail={trigger:t,samples:[]};
      const line=actor.trail.samples;
      if(line.length&&(tick<line.at(-1).tick||(tick-line.at(-1).tick)*tickMs>84))line.length=0;
      while(line.length&&(tick-line[0].tick)*tickMs>84)line.shift();
      if(line.at(-1)?.tick!==tick)line.push({tick,x:pos.x,y:pos.z,h:pos.y});
      c.lineCap='round';
      for(let i=1;i<line.length;i++){
        const a=line[i-1],b=line[i],q=this.project(a.x,a.y,a.h),r=this.project(b.x,b.y,b.h);
        c.strokeStyle=ink+'77';c.lineWidth=Math.max(1,this.h*.009*i/line.length);
        c.beginPath();c.moveTo(q.x,q.y);c.lineTo(r.x,r.y);c.stroke()
      }
    }
    const radius=this.h*(strike ? .012 : axe ? .016 : vi ? .022 : .026);
    const halo=c.createRadialGradient(p.x,p.y,0,p.x,p.y,radius);
    halo.addColorStop(0,'#ffffe6ed');halo.addColorStop(.23,ink+'be');halo.addColorStop(1,ink+'00');
    c.fillStyle=halo;c.fillRect(p.x-radius,p.y-radius,2*radius,2*radius);
    c.restore()
  }
  castEffect(u,center){
    const {x,y}=center,cast=u.cast_pose;
    const def=skill(u,cast.slot),stats=def.stats;
    const progress=Math.min(1,(this.frame.tick-cast.start)/(cast.finish-cast.start));
    const ally=u.team===this.team,ink=ally?'#6fdaff':'#ff694f';
    const c=this.ctx;
    c.save();
    c.globalAlpha=.65+progress*.35;
    if(def.indicator==='ring'){
      const outer=stats.radius[0],inner=stats.inner[0],h=ground(x,y)+7;
      // The blade is the annulus. Keep the weaker handle hit visually distinct.
      let n=0;
      for(const r of [outer,inner]){
        for(let i=0;i<=circle.length;i++){
          const [dx,dy]=circle[(r===outer?i:circle.length-i)%circle.length];
          this.overlayVertex(n++,x+r*dx,y+r*dy,h)
        }
      }
      this.overlayPolygon(n,'transparent',1,ink+'40');
      this.ring(center,inner,ink+'a8',1.4,ink+'0e');
      this.ring(center,outer,ink,2.4);
      this.ring(center,inner+(outer-inner)*progress,ally?'#d9fbff':'#ffdda4',1.6+progress*2);
    }else if(cast.facing&&(cast.facing.x||cast.facing.y)){
      const d=cast.facing;
      const vertex=(i,along,side)=>this.overlayVertex(i,x+d.x*along-d.y*side,y+d.y*along+d.x*side);
      if(def.indicator==='cone'){
        const a=stats.angle[0]*Math.PI/360,r=stats.radius[0];
        vertex(0,0,0);
        for(let i=0;i<=20;i++){
          const angle=a*(i/10-1);
          vertex(i+1,r*Math.cos(angle),r*Math.sin(angle))
        }
        this.overlayPolygon(22,ink,2,ink+'30')
      }else if(def.indicator==='line'){
        const r=stats.radius[0],length=stats.range[0];
        vertex(0,0,-r);vertex(1,length,-r);vertex(2,length,r);vertex(3,0,r);
        this.overlayPolygon(4,ink,1.5,progress>.85?'#fff6b98c':ink+'2c')
      }
    }
    c.restore()
  }
  turretBolt(v,tower,p,tick){
    // Project the descent from the tower crystal to the target. The engine
    // still controls the horizontal trajectory, release and impact tick.
    const target=this.shown.get(key(v.target));
    const from=tower.pos;
    const flown=Math.hypot(p.x-from.x,p.y-from.y);
    const left=target?Math.hypot(target.pos.x-p.x,target.pos.y-p.y):Math.max(0,tower.range-flown);
    const span=Math.max(1,flown+left);
    const base=ground(from.x,from.y)+325;
    const low=target?ground(target.pos.x,target.pos.y)+(target.champion?92:58):ground(p.x,p.y)+75;
    const head=this.project(p.x,p.y,base+(low-base)*flown/span);
    if(head.z< -1||head.z>1||head.x< -240||head.x>this.w+240||head.y< -240||head.y>this.h+240)return;
    const d=Math.min(190,flown);
    const tail=this.project(p.x-v.dir.x*d,p.y-v.dir.y*d,base+(low-base)*(flown-d)/span);
    if(tail.z< -1||tail.z>1)return;
    const c=this.ctx,dx=head.x-tail.x,dy=head.y-tail.y;
    const scale=Math.max(.75,this.h/1080),length=Math.hypot(dx,dy)/scale;
    const blue=v.team==='Blue',rim=blue?'#147fff':'#ff3224',hot=blue?'#6cfaff':'#ffb249';
    const phase=tick*stepSeconds*19.8+tower.site;
    c.save();c.globalAlpha=1;c.translate(head.x,head.y);c.rotate(Math.atan2(dy,dx));c.scale(scale,scale);
    if(length>2){
      const wake=c.createLinearGradient(-length,0,0,0);
      wake.addColorStop(0,rim+'00');wake.addColorStop(.48,rim+'a0');wake.addColorStop(1,hot);
      c.fillStyle=wake;
      c.beginPath();c.moveTo(-length,0);c.quadraticCurveTo(-length*.32,-6,0,-11);
      c.lineTo(0,11);c.quadraticCurveTo(-length*.32,6,-length,0);c.fill();
      c.strokeStyle=hot;c.lineWidth=1.6;
      for(const s of [-1,1]){
        c.globalAlpha=.78;c.beginPath();c.moveTo(-length*.85,0);
        c.quadraticCurveTo(-length*.42,s*(12+4*Math.sin(phase)),0,0);c.stroke();
        for(let i=0;i<3;i++){
          const k=(tick*stepSeconds*2.52+i/3+(s+1)*.09)%1;
          c.globalAlpha=(1-k)*.95;c.fillStyle=hot;
          c.beginPath();c.arc(-length*k,s*(5+13*k+3*Math.sin(i+phase)),2.1-k,0,Math.PI*2);c.fill()
        }
      }
      c.globalAlpha=.95;c.fillStyle='#fffbee';c.beginPath();c.moveTo(-length*.78,0);
      c.lineTo(0,-3);c.lineTo(0,3);c.fill()
    }
    c.globalAlpha=1;
    const glow=c.createRadialGradient(0,0,1,0,0,30);
    glow.addColorStop(0,'#ffffff');glow.addColorStop(.28,hot);glow.addColorStop(.49,rim+'b5');glow.addColorStop(1,rim+'00');
    c.fillStyle=glow;c.fillRect(-30,-30,60,60);
    c.rotate(phase*.4);c.fillStyle='#ffffef';
    c.beginPath();
    for(let i=0;i<8;i++){
      const radius=i%2?5:15+1.6*Math.sin(phase);
      c.lineTo(radius*Math.cos(i*Math.PI/4),radius*Math.sin(i*Math.PI/4))
    }
    c.closePath();c.fill();c.restore()
  }
  missiles(now,f){
    const c=this.ctx;
    c.save();c.lineCap='round';
    for(const v of f.projectiles){
      if(this.fx?.drawn.has(v))continue;
      const arrow=v.kind==='Crystal',spell=v.kind?.Spell;
      const dir=v.dir;
      const p=v.pos;
      const owner=v.kind==='Attack'&&this.shown.get(key(v.owner));
      if(owner?.kind==='Turret'){
        this.turretBolt(v,owner,p,f.tick);
        continue
      }
      const h=ground(v.pos.x,v.pos.y)+(v.kind==='Hawk'?330:75);
      const end=this.project(p.x,p.y,h);if(end.z< -1||end.z>1||end.x< -170||end.y< -170||end.x>this.w+170||end.y>this.h+170)continue;
      const basic=v.kind==='Attack'||v.kind==='Flurry';
      const d=basic?32:arrow?280:spell?155:v.kind==='Volley'?99:86;
      const start=this.project(p.x-dir.x*d,p.y-dir.y*d,h);
      if(start.z< -1||start.z>1)continue;
      const ink=spell?({Ahri:spell[1]==='E'?'#ffa0dd':'#82dfff',Morgana:'#ca7bff',Lux:'#fff0a1',Ezreal:'#ffcd6d',Leona:'#ffc35f'}[spell[0]]||'#a2dcff')
             :basic?color(v.team,this.team):'#63dfff';
      let width=basic?2.4:11;
      if(!basic&&v.radius>0){
        // Project both edges perpendicular to travel at the projectile's actual height.
        const l=this.project(p.x-dir.y*v.radius,p.y+dir.x*v.radius,h);
        const r=this.project(p.x+dir.y*v.radius,p.y-dir.x*v.radius,h);
        width=Math.max(6,Math.hypot(l.x-r.x,l.y-r.y))
      }
      const core=basic?width:Math.min(19,Math.max(4,width*.27));
      if(!basic){
        // The faint swept edge spans the collision width; the bright tip shows travel.
        const glow=c.createLinearGradient(start.x,start.y,end.x,end.y);
        glow.addColorStop(0,ink+'00');glow.addColorStop(1,ink+'85');
        c.globalAlpha=1;c.strokeStyle=glow;c.lineWidth=width;
        c.beginPath();c.moveTo(start.x,start.y);c.lineTo(end.x,end.y);c.stroke()
      }
      const trail=(size,opacity,shade)=>{
        c.globalAlpha=opacity;c.strokeStyle=shade;c.lineWidth=size;
        c.beginPath();c.moveTo(start.x,start.y);c.lineTo(end.x,end.y);c.stroke()
      };
      if(basic)trail(5,.24,ink);
      else trail(width*.52,.24,ink);
      trail(core,.96,ink);trail(Math.max(1,core*.35),1,'#fffbea');
      c.fillStyle=ink;c.beginPath();c.arc(end.x,end.y,basic?2.2:core*.72,0,Math.PI*2);c.fill()
    }
    c.restore()
  }
  goldText(fx,k){
    const c=this.ctx,p=this.actorPoint(fx.p.x,fx.p.y,270);
    const rise=1-(1-k)**3;
    c.translate(p.x,p.y-31-52*rise-25*fx.row);
    c.globalAlpha=Math.min(1,(1-k)*3.5);
    const scale=1+.18*Math.sin(Math.PI*Math.min(1,k*4));
    c.scale(scale,scale);
    c.font='bold 19px Spiegel, sans-serif';c.textBaseline='middle';c.textAlign='center';
    const label='+'+Math.round(fx.gold)+'g',edge=c.measureText(label).width/2+10;
    c.lineJoin='round';c.lineWidth=4;c.strokeStyle='#211305';c.strokeText(label,6,0);
    c.fillStyle='#ffe07c';c.fillText(label,6,0);
    c.beginPath();c.ellipse(6-edge,0,5,7,.36,0,Math.PI*2);
    c.lineWidth=3;c.stroke();c.fillStyle='#f7b735';c.fill();
    c.strokeStyle='#fff1a0';c.lineWidth=1.4;c.stroke();
    if(k<.38){
      const t=k/.38;
      c.globalAlpha=1-t;c.fillStyle='#fff7ca';
      for(let i=0;i<6;i++){
        const angle=i*Math.PI/3+.3;
        const x=Math.cos(angle)*(edge+15*t),y=Math.sin(angle)*(9+17*t);
        c.fillRect(x-1,y-3,2,6);c.fillRect(x-3,y-1,6,2)
      }
    }
  }
  particles(now,wallNow){
    const c=this.ctx;
    this.effects=this.effects.filter(fx=>{
      const clock=fx.kind==='move'||fx.kind==='attack'?wallNow:now;
      const k=(clock-fx.start)/(fx.kind==='gold'?1000:fx.kind==='damage'?720:fx.kind==='death'?520:365);
      if(k>1)return false;
      if(!this.effectVisible(fx.p,ground(fx.p.x,fx.p.y)+215,300))return true;
      c.save();c.globalAlpha=1-k;
      if(fx.kind==='gold'){
        this.goldText(fx,k)
      }else if(fx.kind==='damage'){
        const p=this.actorPoint(fx.p.x,fx.p.y,160);
        c.textAlign='center';c.font='700 '+(fx.hp>110?24:18)+'px Spiegel, sans-serif';
        c.fillStyle=fx.hurt?'#ff9478':'#ffc784';c.strokeStyle='#391808';c.lineWidth=3;
        c.strokeText(fx.hp,p.x+32+k*14,p.y-44*k);c.fillText(fx.hp,p.x+32+k*14,p.y-44*k)
      }else if(fx.kind==='death'){
        const a=this.actorPoint(fx.p.x,fx.p.y,5),b=this.actorPoint(fx.p.x,fx.p.y,430);
        c.strokeStyle='#fff0b344';c.lineWidth=26*(1-k);c.beginPath();c.moveTo(a.x,a.y);c.lineTo(b.x,b.y);c.stroke();
        this.ring(fx.p,k*160,'#ffdd93',2)
      }else{
        const p=this.actorPoint(fx.p.x,fx.p.y,5),ink=fx.kind==='attack'?'#ff8c6e':'#7aff7d';
        this.ring(fx.p,25+65*k,ink,1.6);
        c.translate(p.x,p.y);c.scale(1,.78);c.fillStyle=ink;
        for(let i=0;i<4;i++){
          const q=7+k*8;c.rotate(Math.PI/2);c.beginPath();c.moveTo(0,q);c.lineTo(-5,q+10);c.lineTo(5,q+10);c.closePath();c.fill()
        }
      }
      c.restore();return true
    })
  }
  perf(){return {...this.renderer.info.render,resources:this.renderer.info.memory,active:this.actors.size}}
  updateHover(pointer,canOrder){
    // Resolve again each frame: the pointer can be stationary while units move.
    const nearest=pointer&&pointer.onWorld!==false?this.hit(pointer.x,pointer.y):null;
    // An ally can be nearer than the enemy that a right-click will attack.
    const enemy=nearest&&(canOrder||this.pickDebug)
      ? (nearest.attackable?nearest:this.hit(pointer.x,pointer.y,'enemy')):null;
    const sword=!!(canOrder&&enemy);
    this.hover=sword?enemy:nearest;
    this.world.classList.toggle('can-attack',sword);
    return enemy
  }
  render(wallNow,wallDelta,pointer,canOrder=false,paused=wallDelta===0,ended=false){
    const slice=this.motion.time(wallNow,{paused,ended});
    if(!slice)return;
    const f=slice.frame,now=f.tick*tickMs,dt=slice.delta;
    this.shown.clear();
    for(const u of f.units)this.shown.set(key(u.id),u);
    this.present(f,now,slice.reset);
    const c=this.ctx;c.clearRect(0,0,this.w,this.h);
    if(this.locked)this.focus=f.me.pos;
    this.cam(this.focus.x,this.focus.y);
    this.frameNo++;this.records.length=0;this.shadows.count=0;
    const own=key(f.me.id);
    for(const u of f.units){
      const id=key(u.id),self=id===own;
      if(u.hp<=0)continue;
      if(Math.abs(u.pos.x-this.focus.x)>3300||Math.abs(u.pos.y-this.focus.y)>2100)continue;
      const {x,y}=u.pos,height=ground(x,y),screen=this.project(x,y,height);
      if(screen.z>1||screen.x< -240||screen.x>this.w+240||screen.y< -190||screen.y>this.h+445)continue;
      const fort=isStructure(u),hero=u.kind==='Hero',radius=u.radius;
      this.records.push(this.record(u,x,y,height,screen));
      if(!fort){
        const k=RiftModels.name(u);if(!k)continue;
        let a=this.actors.get(id);if(!a){a=RiftModels.take(k,this.scene);this.actors.set(id,a)}
        const trigger=this.spins.get(id)??this.triggers.get(id);
        if(trigger?.until<now)this.triggers.delete(id);
        const target=this.shown.get(key(u.target)??trigger?.target);
        const move=u.moving.x**2+u.moving.y**2>.05;
        const face=u.cast_pose?.facing;
        if(face&&(face.x||face.y))a.lastHeading=Math.atan2(face.x,face.y);
        else if(target&&(trigger?.until>now||u.target))a.lastHeading=Math.atan2(target.pos.x-x,target.pos.y-y);
        else if(move)a.lastHeading=Math.atan2(u.moving.x,u.moving.y);
        else if(a.first&&u.monster==='Grub')a.lastHeading=Math.atan2(-x,-y);
        else if(a.first)a.lastHeading=u.team==='Red'?-.75:2.35;
        const base=u.champion==='Darius'&&u.attack_buff==='W'?(move?'wRun':'wIdle'):
          move?(u.garen_q_active?'qRun':'walk'):'idle';
        const anim=self&&f.me.recall_until>f.tick?'recall':this.stance(u,base)??base;
        const pose=this.arenaFX?.mobs.has(id)?this.arenaFX.pose(u,id,a,f.tick,anim,trigger):null;
        if(hero)a.setCue(this.cues.get(id)??null);
        a.seen=this.frameNo;
        if(a.hitLight){
          const hit=this.hitAt.get(id);
          a.hitLight.value=hit==null?0:(1-(now-hit)/80)**2;
        }
        if(a.tailLight)a.tailLight.value.w=0;
        const scale=hero&&this.fx?.extra?.scale(u);
        if(a.avatar)a.avatar.mat.map=scale>1?a.avatar.active:a.avatar.base;
        a.place(x,height,y,a.lastHeading||0,pose?.anim??anim,dt,now,1,pose?pose.trigger:trigger?.until>now?trigger:null,
          scale||(u.empowered?1.23:1),f.tick,u.dash);
        if(trigger?.vanish){a.root.visible=false;continue}
        if(u.champion==='Morgana'){
          const remaining=(this.wingUntil.get(id)??0)-f.tick;
          if(remaining>0)a.spreadWings(contactFrame.R,Math.min(1,remaining/ticksFor(250)))
        }
        this.contact(x,y,height,hero?radius*1.48:radius*1.19);
      }
    }
    for(const [id,a]of this.actors)if(a.seen!==this.frameNo){
      a.root.visible=false;
      if(this.frameNo-a.seen>30||!this.shown.has(id)){this.actors.delete(id);RiftModels.drop(a)}
    }
    for(let i=this.fallen.length-1;i>=0;i--){
      const body=this.fallen[i];
      if(now>=body.until){RiftModels.drop(body.actor);this.fallen.splice(i,1)}
      else if(body.river){
        body.actor.current.time=Math.max(0,now-body.start)*.001;
        // Advance the crossfade but sample the death clip on display time.
        body.actor.mixer.update(dt)
      }else body.actor.mixer.update(dt)
    }
    this.garenSpin?.draw(f.tick,this.actors);
    this.fx?.draw(slice);
    this.arenaFX?.draw(f,this.fx?.drawn);
    this.shadows.instanceMatrix.needsUpdate=true;
    this.indicators?.clear();
    if(this.aim&&f.me.hp>0)this.aim(this,pointer);
    this.renderer.render(this.scene,this.camera);
    const rightClick=this.updateHover(pointer,canOrder);
    for(const area of f.areas){
      if(area.kind<10)continue;
      if(this.fx?.extra?.hasField(area)||this.fx?.roster?.hasField(RiftEffects.areaSpell(area)))continue;
      if(this.fx?.native?.get('Lux')&&RiftEffects.areaSpell(area)==='Lux.E')continue;
      const ink=area.team===this.team?'#97e7ff':'#fb8061';
      this.ring(area.center,area.radius,ink,1.65,area.team===this.team?'#5cc4fc33':'#993dd156');
      if(!this.fx?.ready||!RiftEffects.areaSpell(area)){
        this.ring(area.center,area.radius*(.71+.15*Math.sin(now/285)),ink+'7a',1)
      }
    }
    for(const u of f.units)if(u.cast_pose){
      if(this.fx?.extra?.has(u.champion))continue;
      if(u.champion==='Lux'&&u.cast_pose.slot==='R'&&this.fx?.roster?.has('Lux'))continue;
      if(u.champion==='Darius'&&this.fx?.roster?.has('Darius'))continue;
      this.castEffect(u,u.pos)
    }
    for(const {u} of this.records)if(u.champion){
      const a=this.actors.get(key(u.id));
      if(!a?.root.visible)continue;
      if(a.cue)this.attachedLight(a,now);
      if(a.strike&&!this.fx?.roster?.has(u.champion))this.handEffect(u,a,f.tick)
    }
    this.arenaFX?.overlay(f);
    this.missiles(now,f);
    if(this.pickDebug)RiftSelection.draw(this,rightClick);
    for(const rec of this.records){
      const {x,y,u}=rec;
      if(own===key(u.id)){
        this.ring({x,y},u.radius+14,'#b0e6a2a8',1.1);
        if(f.me.recall_until>f.tick){
          this.ring({x,y},112,'#79f5ff',2.3,'#80efff35');this.ring({x,y},77+33*Math.sin(now/152),'#78f7ff',3)
        }
      }else if(this.hover===u&&(!this.pickDebug||RiftContent.unit_groups[u.kind]!=='Minion'))this.ring({x,y},Math.max(u.radius,45)+8,color(u.team,this.team),2);
      if(u.garen_q_active&&!u.windup&&!u.spin){
        this.ring({x,y},u.radius+22,'#ffdb75d9',2,'#ffca4016');
      }
      if(u.dash){
        const q=this.actorPoint(x-u.moving.x*4,y-u.moving.y*4,62);
        c.save();c.beginPath();c.moveTo(q.x,q.y);c.lineTo(rec.p.x,rec.p.y-rec.h*.28);
        c.lineWidth=13;c.lineCap='round';c.strokeStyle='#d7fcff5c';c.stroke();c.restore()
      }
      this.drawBar(rec,now)
    }
    this.particles(now,wallNow);
    return slice
  }
 }
 return View
})();
