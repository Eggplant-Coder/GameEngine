// P3. Select only the combat clips driven by visible Frame data. Compiled
// once per loaded GLB; no native graph, asset fetch, or time source here.
const RiftAnimation=(()=>{
  const ms=RiftContent.tick_ms;
  const profiles=new Map();
  // These are clip markers in seconds, not simulation deadlines. For timed
  // casts without a separate usable marker, sample the clip at def.cast.
  // Authored castFrame data: ashe-cast-timing.json and lux-w.json (30 fps).
  const definitions={
    Ahri:{
      Q:{clip:'spell1',exit:['spell1_toidle','spell1_torun']},
      W:{clip:'spell2',exit:['spell2_toidle','spell2_torun']},
      // The rig turns toward visible facing. Do not turn a directional clip twice.
      E:{clip:'spell3_north',cue:{bone:'C_Buffbone_Glb_Center_Loc',ink:'#ff88ae',frame:1}},
      R:{clip:'spell4',dash:true}
    },
    Ashe:{
      Q:{clip:'spell1_in',stance:{attack:'spell1'}},
      W:{clip:'spell2',contact:7.5/30},
      E:{clip:'spell3',contact:11.31/30},
      R:{clip:'spell4',contact:7.5/30}
    },
    Lux:{
      Q:{clip:'spell1'}, W:{clip:'spell2',contact:10.845/30},
      E:{clip:'spell3'}, R:{clip:'spell4'}
    },
    Leona:{
      Q:{clip:'spell1',empower:true},
      W:{clip:'spell2',stance:{idle:'spell2_idle',walk:'spell2_run',attack:'spell2_attack'}},
      E:{clip:'spell3',dash:true}, R:{clip:'spell4'}
    },
    MasterYi:{
      // spell1 aliases an ordinary attack. R has no authored body clip.
      Q:{vanish:true}, W:{clip:'spell2_in',loop:'spell2_loop'},
      E:{clip:'spell3',cue:{bone:'Sword',ink:'#61edff'}},
      R:{stance:{walk:'run_haste'},cue:{bone:'Sword',ink:'#ffdc73'}}
    }
  };
  Object.assign(definitions,globalThis.RiftFive?.animations);
  const byRig=new Map(Object.keys(definitions).map(k=>[k.toLowerCase()+'-base',k]));
  function bind(key,actions,clips){
    const champion=byRig.get(key);
    if(!champion)return;
    const kit=RiftContent.abilities.find(k=>k.key===champion.toLowerCase());
    const exact=name=>actions.find(c=>c.name===name);
    const profile={};
    for(const [slot,source] of Object.entries(definitions[champion])){
      const def=kit.spells['QWER'.indexOf(slot)+1];
      const rule=profile[slot]={slot,...source};
      const clip=clips[slot]=source.clip?exact(source.clip):null;
      if(source.swing)clips[slot+'Swing']=exact(source.swing);
      rule.duration=clip?.duration??0;
      rule.timed=def.cast>0;
      rule.contact=Math.min(rule.duration,source.contact??def.cast);
      if(source.exit){
        clips[slot+'Idle']=exact(source.exit[0]);
        clips[slot+'Move']=exact(source.exit[1]);
      }
      if(source.loop)clips.channel=exact(source.loop);
      if(source.stance){
        // stance is a seat-private deadline for these three different buffs.
        for(const [action,name] of Object.entries(source.stance))clips['stance_'+action]=exact(name);
      }
      if(source.vanish){
        const {bounces,interval,radius}=def.stats;
        rule.radius=radius[0];
        // Earliest *sample* after each possible return, measured from release.
        const periodMs=Math.round(interval[0]*1000);
        rule.returns=Array.from({length:bounces[0]},(_,i)=>Math.ceil((i+1)*periodMs/ms)+1);
      }
      if(source.dash)profile.dash=rule;
    }
    profiles.set(champion,profile)
  }

  // The onset can be absent at spectator cadence. A visible release still
  // enters at contact, never at the first frame of the windup.
  function release(rule,prev,tick,primary){
    if(rule.vanish)return {start:tick,rule,primary,vanish:true,until:(tick+rule.returns.at(-1))*ms};
    if(rule.empower&&!rule.swing)return null;
    if(!rule.duration)return prev;
    const action=prev?.cast?.finish===tick&&prev.rule===rule?prev:
      {anim:rule.slot,start:tick,rule,contact:rule.contact};
    action.releasedAt=tick;action.until=Infinity;
    return action
  }

  // A vanished ally is still in the friendly snapshot. If its visible primary
  // dies with no nearby follow-up, shorten only the body animation; never
  // choose a bounce target or calculate a landing point here.
  function primaryLost(action,tick,dead,units){
    const {rule,start}=action;
    if(!dead)return;
    if(tick>=start+rule.returns[0]-1&&units.some(u=>u.hp>0&&u.team===dead.team&&
      u.id.slot!==dead.id.slot&&Math.hypot(u.pos.x-dead.pos.x,u.pos.y-dead.pos.y)<=rule.radius+u.radius))return;
    const boundary=rule.returns.find(t=>start+t-1>tick);
    if(boundary)action.until=(start+boundary)*ms
  }

  function cast(rule,pose){
    return {rule,anim:pose.slot,cast:pose,start:pose.start,contact:rule.contact,until:Infinity}
  }

  // Advance the body only. Arrows, ground effects and attached cues have
  // independent lifetimes. Walking can interrupt recovery immediately.
  function advance(action,u,f,clips){
    const rule=action.rule;
    if(action.vanish)return f.tick*ms<action.until?action:null;
    if(action.releasedAt==null){
      if(!u.cast_pose&&f.sampleTick>=action.start)return null;
      return action
    }
    const moving=u.moving.x**2+u.moving.y**2>.05;
    const released=action.releasedAt;
    if(action.exit){
      return moving===action.moving&&f.tick*ms<action.until?action:null
    }
    if(rule.dash&&u.dash){
      action.dashing=true;
      return action
    }
    if(action.dashing||rule.dash&&!rule.timed&&f.sampleTick>released)return null;
    const tail=(rule.duration-rule.contact)*1000;
    const done=(f.tick-released)*ms>=tail;
    if(!done&&!(moving&&f.sampleTick>released))return action;
    if(!rule.exit)return null;
    const anim=rule.slot+(moving?'Move':'Idle'),clip=clips[anim];
    if(!clip)return null;
    const start=moving?f.sampleTick:released+tail/ms;
    const until=start*ms+clip.duration*1000;
    if(f.tick*ms>=until)return null;
    return {anim,rule,start,exit:true,moving,until,releasedAt:released}
  }

  function sample(action,tick,clip){
    const {cast,rule,releasedAt}=action;
    if(action.exit)return (tick-action.start)*ms/1000;
    if(action.sustained){
      const elapsed=(tick-action.start)*ms/1000;
      return elapsed<rule.duration?elapsed:(elapsed-rule.duration)%clip.duration
    }
    if(cast&&releasedAt==null){
      return action.contact*Math.min(1,Math.max(0,(tick-cast.start)/Math.max(1,cast.finish-cast.start)))
    }
    return Math.min(clip.duration,rule.contact+Math.max(0,tick-releasedAt)*ms/1000)
  }
  return {bind,release,cast,advance,sample,primaryLost,
    profile:champion=>profiles.get(champion),hasRig:key=>byRig.has(key)}
})();

// Actors share geometry, textures and clips. Each hero owns a rig, mixer
// and light uniform. Never tint the shared GLB template on damage.
const RiftModels=(()=>{
  const T=THREE,library=new Map(),waiting=new Map(),pending=new Map(),pool=new Map();
  const heroes=new Set(RiftContent.champions.map(c=>c.key+'-base'));
  const shared=Object.keys(RiftContent.models).filter(k=>!heroes.has(k)&&k!=='ashe-q-arrow');
  const loader=new ThreeRift.loader.GLTFLoader();
  const maps=RiftContent.models;
  const wild=new Map();
  function useWorldRigs(rigs){
    for(const [kind,info] of Object.entries(rigs))wild.set(info.key,{...info,kind})
  }
  // These GLBs live entirely inside Client so they work with the existing
  // offline worker, without replacing the prepackaged fallback assets.
  const skin0=new Set(['darius-base','ezreal-base','morgana-base','vi-base']);
  let skinIndex;
  function nativeIndex(){
    if(!skinIndex)skinIndex=new Promise((resolve,reject)=>{
      const tag=document.createElement('script');
      tag.src='./client/assets/skin0/manifest.js';
      tag.onload=()=>{tag.remove();resolve(globalThis.RiftSkin0Models)};
      tag.onerror=()=>{tag.remove();reject(Error('Missing skin0 manifest'))};
      document.head.append(tag)
    }).catch(e=>{skinIndex=null;throw e});
    return skinIndex
  }
  const seconds=RiftContent.tick_ms/1000;
  const spinSeconds=RiftContent.abilities.find(a=>a.key==='garen').spells[3].stats.duration[0];
  // Clip-local seconds, never game timing. Supplied base clips use the local
  // Practice attack records and local skin0 animation markers.
  const releaseTime={
    'ashe-base':9/30,'garen-base':10/30,'masteryi-base':8/30,
    'ahri-base':9/30,'leona-base':11/30,'lux-base':7.5/30,
    'vi-base':7/30,'darius-base':.38,'ezreal-base':.25,'morgana-base':.29
  };
  const empoweredTime={'garen-base':10/30,'leona-base':7.5/30,'darius-base':.30,'vi-base':.22};
  Object.assign(releaseTime,globalThis.RiftFive?.attack);
  Object.assign(empoweredTime,globalThis.RiftFive?.empowered);
  const decode=s=>Uint8Array.fromBase64?Uint8Array.fromBase64(s):Uint8Array.from(atob(s),c=>c.charCodeAt(0));
  function receive(key,s){const f=waiting.get(key);waiting.delete(key);if(f)f(s)}
  async function asset(key){
    const replacement=skin0.has(key);
    const spec=replacement?(await nativeIndex())[key]:wild.get(key)??maps[key];
    const data=await new Promise((resolve,reject)=>{
      waiting.set(key,resolve);
      const js=document.createElement('script');
      js.src=(spec.source==='objectives'?'./client/assets/objectives/models/':
        spec.source==='ready-five'?'./client/assets/ready-five/models/':
        replacement?'./client/assets/skin0/models/':'./play/models/')+key+'.js';
      js.onload=js.onerror=()=>{
        js.remove();
        if(waiting.delete(key))reject(Error('無法讀取模型 '+key))
      };
      document.head.append(js)
    });
    const bytes=await new Response(new Blob([decode(data)]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer();
    if(bytes.byteLength!==spec.bytes)throw Error('模型長度不符 '+key);
    return loader.parseAsync(bytes,'')
  }
  const species={Blue:'blue',Red:'red',Wolf:'murkwolf',Pup:'murkwolfmini',Raptor:'razorbeak',Chick:'razorbeakmini',
   FirstScuttle:'crab',Scuttle:'crab',Gromp:'gromp',Krug:'krugmini',AncientKrug:'krug',MiniKrug:'krugminimini',
   Grub:'voidgrub',Herald:'riftherald',Baron:'baron',Elder:'elder-dragon'};
  function name(u){
    if(u.champion)return u.champion.toLowerCase()+'-base';
    if(u.monster&&wild.size&&globalThis.RiftWildRigs?.[u.monster])return RiftWildRigs[u.monster].key;
    if(u.monster)return 'sru-'+(species[u.monster]||'dragon')+'-base';
    if(u.kind==='Ward')return (u.max_hp===4?'control':'sight')+'ward-base';
    if(u.pet==='Voidmite'&&wild.size&&globalThis.RiftWildRigs?.Voidmite)return RiftWildRigs.Voidmite.key;
    if(u.kind==='Summon')return (u.pet==='Mercenary'?'sru-riftherald':'sru-voidgrub')+'-base';
    if(['Melee','Siege','Super','Caster'].includes(u.kind))return u.team.toLowerCase()+'-'+u.kind.toLowerCase();
    return ''
  }
  function clips(key,actions){
    const meta=skin0.has(key)?{}:(wild.get(key)??maps[key]).clips;
    const find=(...choices)=>{
      for(const str of choices){
        const m=actions.find(c=>c.name.toLowerCase()===str)||actions.find(c=>meta[c.name]===str||meta[c.name]?.endsWith('_'+str));
        if(m)return m
      }
    };
    const result={
      idle:find('idle1','idle1_base','idle','idle_normal','idle_aggro','idle_var2','idle2'),
      walk:find('run','run_base','walk','run2','run_fast','run_haste'),
      qRun:key==='garen-base'?find('run_spell1','run_haste','run_base'):null,
      qWindup:key==='darius-base'?find('spell1_windup'):null,
      attack:find('attack1','attack1_base','attack','attack2','attack2_base','crit'),
      death:find('death','death_base','death1'),
      recall:find('recall_loop','recall','recall_base','channel','spell2_loop'),
      charge:find('charge'),
      rRun:find('r_run'),rLand:find('r_land'),third:find('attack3'),
      wIdle:find('spell2_idle'),wRun:find('spell2_run'),
      channel:key==='masteryi-base'?find('spell2_loop'):null,
      spin:key==='garen-base'?find('spell3_0','spell3'):null,
      Q:find('spell1','spell1_base','spell1_in','spell1_north'),
      W:find('spell2','spell2_in','spell2_base','spell2_loop'),
      E:find('spell3','spell3_0','spell3_north','spell3_south','spell3_base'),
      R:find('spell4','spell4_base','spell4_in','spell4_loop')
    };
    if(wild.has(key)){
      result.spawn=find('spawn');result.alert=find('hover');
      result.alternate=find('attack2');
      if(['Grub','Voidmite'].includes(wild.get(key).kind)){
        result.death2=find('death2');result.fourth=find('attack4')
      }
    }
    if(key==='sru-crab-base'){
      result.walk=find('run2','run');result.flee=find('flee','flee2');
      result.spawn=find('spawn');result.stun=find('stun');result.death=find('hide')
    }
    RiftAnimation.bind(key,actions,result);
    return result
  }
  async function decodeModel(view,key){
    const gltf=await asset(key);
    let avatar;
    if(key==='nasus-base'&&globalThis.RiftFive){
      const ext=gltf.parser.json.meshes[0].primitives[0].extensions.KHR_materials_variants;
      const variant=await gltf.parser.getDependency('material',ext.mappings[0].material);
      avatar=variant.map;avatar.anisotropy=2;view.renderer.initTexture(avatar)
    }
    const used=new Map();
    gltf.scene.traverse(o=>{
      if(!o.isMesh)return;
      const mat=o.material;
      if(!used.has(mat)){
        const base=mat.map?new T.MeshBasicMaterial({map:mat.map,color:mat.color,side:T.DoubleSide,alphaTest:mat.transparent?.22:0}):
          new T.MeshLambertMaterial({color:mat.color,vertexColors:!!o.geometry.attributes.color,side:T.DoubleSide});
        base.name=mat.name;
        if(mat.userData?.sourceSubmesh||skin0.has(key))base.userData.skinPart=mat.userData?.sourceSubmesh??mat.name;
        if(base.map){base.map.anisotropy=2;view.renderer.initTexture(base.map)}
        if(!o.geometry.attributes.normal&&!base.map)o.geometry.computeVertexNormals();
        used.set(mat,base)
      }
      o.material=used.get(mat);o.frustumCulled=false;
      if(skin0.has(key))o.visible=!mat.userData?.defaultHidden;
    });
    library.set(key,{model:gltf.scene,clips:clips(key,gltf.animations),avatar,users:0})
  }
  function ensure(view,key){
    if(!wild.has(key)&&!Object.hasOwn(maps,key))return Promise.reject(Error('未登錄模型 '+key));
    if(library.has(key)){
      const current=library.get(key);
      library.delete(key);library.set(key,current);
      return Promise.resolve()
    }
    if(!pending.has(key)){
      const job=decodeModel(view,key).catch(e=>{throw Error(key+' · '+e.message)})
        .finally(()=>pending.delete(key));
      pending.set(key,job)
    }
    return pending.get(key)
  }
  async function load(view,progress,keys=Object.keys(maps)){
    const list=[...new Set(keys)];let cursor=0,done=0,failure;
    async function next(){
      while(!failure&&cursor<list.length){
        try{await ensure(view,list[cursor++]);progress(++done,list.length)}
        catch(e){failure=e}
      }
    }
    // Drain in-flight jobs before a retry can update the same progress bar.
    await Promise.all([next(),next(),next()]);
    if(failure)throw failure
  }
  function rosterKeys(roster){
    const common=wild.size?shared.filter(k=>k!=='sru-dragon-base'):shared;
    return [...new Set([...common,...wild.keys(),...roster.map(h=>h.key+'-base')])]
  }
  // Keep the current roster and a small LRU of preview-only rigs. A mesh
  // still owned by a live actor can never be evicted by a late preview.
  function trim(pinned,spares=3){
    const free=[...library.keys()].filter(k=>heroes.has(k)&&!pinned.has(k)&&!library.get(k).users);
    for(const k of free.slice(0,Math.max(0,free.length-spares))){
      for(const actor of pool.get(k)??[])disposeActor(actor);
      pool.delete(k);
      const {model,avatar}=library.get(k),resources=new Set();
      if(avatar)resources.add(avatar);
      model.traverse(o=>{
        if(!o.isMesh)return;
        resources.add(o.geometry);resources.add(o.material);
        if(o.material.map)resources.add(o.material.map)
      });
      for(const res of resources)res.dispose();
      library.delete(k)
    }
  }
  const strikeBones={'garen-base':'Weapon','leona-base':'weapon','masteryi-base':'Sword',
    'darius-base':'Weapon','vi-base':'R_Hand'};
  function litMaterial(shared,light,tail){
    // Clone once per distinct material, not per mesh or frame. The shader
    // program and all texture maps remain shared across actors.
    const mat=shared.clone();
    if(tail)mat.customProgramCacheKey=()=> 'skin0-tail-light';
    mat.onBeforeCompile=shader=>{
      shader.uniforms.riftHitLight=light;
      shader.fragmentShader='uniform float riftHitLight;\n'+shader.fragmentShader.replace('#include <opaque_fragment>',
        'outgoingLight += riftHitLight * (vec3(.20,.155,.09) + .28*outgoingLight);\n#include <opaque_fragment>');
      if(tail){
        shader.uniforms.riftTailLight=tail;
        shader.fragmentShader='uniform vec4 riftTailLight;\n'+shader.fragmentShader.replace('#include <opaque_fragment>',
          'outgoingLight=mix(outgoingLight, (outgoingLight*.54+.46)*riftTailLight.rgb*riftTailLight.rgb, riftTailLight.a);\n#include <opaque_fragment>');
      }
    };
    return mat
  }
  class Actor{
    constructor(key){
      const src=library.get(key);if(!src)throw Error('模型不存在 '+key);
      this.key=key;this.root=ThreeRift.skeleton.clone(src.model);
      this.display=key.endsWith('-base')?RiftContent.champion_display[key.slice(0,-5)]:null;
      this.baseScale=100*(this.display?.model_scale??1);
      this.root.scale.setScalar(this.baseScale);
      this.mixer=new T.AnimationMixer(this.root);this.clips=src.clips;
      this.cueBones=new Map();
      this.grips={L:this.root.getObjectByName('L_Hand')??this.root.getObjectByName('GripL'),
        R:this.root.getObjectByName('R_Hand')??this.root.getObjectByName('GripR')};
      this.wingParts=[];
      this.actions=new Map();this.current=null;this.lock=0;this.seen=0;this.first=true;
      if(this.display||wild.has(key)||key==='sru-crab-base'){
        this.hitLight={value:0};
        if(key==='ahri-base')this.tailLight={value:new T.Vector4(0,0,0,0)};
        this.materials=new Map();
        if(strikeBones[key])this.weapon=this.root.getObjectByName(strikeBones[key]);
      }
      this.root.traverse(o=>{
        if(!o.isMesh)return;
        o.frustumCulled=false;o.renderOrder=1;
        if(!this.materials)return;
        const m=o.material;
        if(key==='morgana-base'&&m.userData.skinPart?.startsWith('wings_')){
          this.wingParts.push(o);o.visible=m.userData.skinPart!=='wings_open'
        }
        const tail=(m.name==='Tails'||m.name==='Tail_Large')?this.tailLight:null;
        if(!this.materials.has(m))this.materials.set(m,litMaterial(m,this.hitLight,tail));
        o.material=this.materials.get(m);
        if(src.avatar)this.avatar={mat:o.material,base:m.map,active:src.avatar};
        if(key==='ezreal-base'&&m.userData.skinPart==='Ezreal_Base_Gauntlet_Mat')this.gauntlet=o.material
      });
    }
    prepareCombat(){
      // Called on the loading screen's pooled rig. Create the actions without
      // playing or advancing them. No second skeleton or copy of the clips.
      if(!this.display)return;
      for(const clip of Object.values(this.clips))if(clip)this.actionFor(clip)
    }
    actionFor(clip){
      let action=this.actions.get(clip);
      if(!action){action=this.mixer.clipAction(clip);this.actions.set(clip,action)}
      return action
    }
    setCue(cue){
      if(this.cue===cue)return;
      this.cue=cue;this.cueBone=null;
      if(!cue)return;
      const bone=cue.bone;
      if(!this.cueBones.has(bone))this.cueBones.set(bone,this.root.getObjectByName(bone));
      this.cueBone=this.cueBones.get(bone)
    }
    // Retain the R contact pose on the wing joints while the body is free
    // to walk, attack or cast again. Sample the GLB once, never per frame.
    spreadWings(contact,weight){
      if(this.wingParts.length){
        for(const mesh of this.wingParts)mesh.visible=(mesh.material.userData.skinPart==='wings_open')===(weight>.25);
        this.wingsHeld=true;return
      }
      this.wings??=this.clips.R.tracks.filter(t=>/^(Mantle|Quill)[LR]\d*\.quaternion$/.test(t.name)).map(track=>{
        const joint=this.root.getObjectByName(track.name.split('.')[0]);
        const open=new T.Quaternion().fromArray(track.createInterpolant().evaluate(contact));
        return {joint,open,normal:new T.Quaternion()}
      });
      for(const {joint,open,normal} of this.wings){
        normal.copy(joint.quaternion);
        joint.quaternion.slerp(open,weight)
      }
      this.wingsHeld=true
    }
    restoreWings(){
      if(!this.wingsHeld)return;
      if(this.wingParts.length){
        for(const mesh of this.wingParts)mesh.visible=mesh.material.userData.skinPart!=='wings_open';
        this.wingsHeld=false;return
      }
      for(const {joint,normal} of this.wings)joint.quaternion.copy(normal);
      this.wingsHeld=false
    }
    pose(label,dx=0,scale=1,force=false){
      const clip=this.clips[label]||this.clips.idle||this.clips.walk;
      if(!clip)return;
      const action=this.actionFor(clip);
      if(action!==this.current||force){
        const prev=this.current;
        const single=label==='death'||label==='death2'||label==='attack'||label==='stance_attack'||label==='qWindup'||label.length===1||/^[QWER](Idle|Move)$/.test(label);
        action.reset().setEffectiveWeight(1).setLoop(single?T.LoopOnce:T.LoopRepeat,single?1:Infinity);
        action.clampWhenFinished=single;action.play();
        if(prev&&prev!==action){
          // Spell1 begins at full extension. Avoid blending its fast first
          // quarter turn back through the raised-axe pose.
          const join=label==='Q'&&prev.getClip()===this.clips.qWindup;
          action.crossFadeFrom(prev,join?1/31:.085,false)
        }
        this.current=action;
        if(!this.first&&!single&&dx>0)action.time=dx*clip.duration;
      }
      action.setEffectiveTimeScale(scale)
    }
    attackTime(trigger,tick,clip){
      const marker=trigger.clip&&trigger.clip!=='stance_attack'?empoweredTime[this.key]:releaseTime[this.key];
      const contact=Math.min(clip.duration,marker??releaseTime[this.key]);
      const {start,finish,released}=trigger;
      if(released){
        const recover=Math.min(clip.duration-contact,trigger.recovery);
        const since=(tick-finish)*seconds;
        return contact+Math.max(0,Math.min(since,recover))
      }
      // On a mid-windup first sighting, only the deadline is known. Play
      // the remaining native windup, without inventing an earlier start.
      if(start==null)return Math.max(0,contact-(finish-tick)*seconds);
      if(finish==null)return Math.min(contact,Math.max(0,(tick-start)*seconds));
      return contact*Math.min(1,Math.max(0,(tick-start)/Math.max(1,finish-start)))
    }
    place(x,y,z,heading,anim,dt,now,rate,trigger,modelScale=1,tick=0,dashing=false){
      this.root.visible=true;
      this.root.position.set(x,y,z);
      this.root.scale.setScalar(this.baseScale*modelScale);
      let yaw=this.root.rotation.y;
      if(this.first)yaw=heading;
      else{
        const a=heading-yaw;
        yaw+=Math.atan2(Math.sin(a),Math.cos(a))*Math.min(1,dt*20);
      }
      this.root.rotation.y=yaw;
      let label=trigger?.clip||trigger?.anim;
      if(trigger?.swing&&this.clips[label+'Swing'])label+='Swing';
      if(trigger?.sustained&&trigger.rule?.loop&&(tick-trigger.start)*seconds<trigger.rule.duration){
        label=trigger.rule.slot
      }
      if(this.key==='vi-base'){
        if(trigger?.cast?.slot==='R')this.viUlt={end:trigger.cast.finish};
        if(this.viUlt&&tick>=this.viUlt.end){
          if(dashing)label='rRun';
          else if(this.viUlt.dash){
            this.viUlt.land??=tick;
            if((tick-this.viUlt.land)*seconds<this.clips.rLand.duration&&!(trigger?.swing))label='rLand';
            else this.viUlt=null
          }else if(tick>this.viUlt.end+2)this.viUlt=null;
          if(this.viUlt&&dashing)this.viUlt.dash=true
        }
      }
      // Darius has two authored Q clips. Spend the long lead-in on the
      // raised axe, then sample the spin forward at its authored speed.
      // A Release notification can precede the first cast_pose snapshot.
      const cleave=label==='Q'&&this.clips.qWindup&&!trigger.swing;
      let cleaveTime;
      if(cleave){
        const cast=trigger.cast,contact=trigger.contact??0;
        const spinTime=cast?contact+(tick-cast.finish)*seconds:-1;
        if(spinTime<0){
          label='qWindup';
          const lead=cast?(cast.finish-cast.start)*seconds-contact:0;
          const phase=lead>0?(tick-cast.start)*seconds/lead:0;
          cleaveTime=Math.max(0,Math.min(1,phase))*this.clips.qWindup.duration
        }else cleaveTime=Math.min(spinTime,this.clips.Q.duration)
      }
      const clip=this.clips[label]||(trigger?.swing?this.clips.attack:null);
      let sampled=false;
      if(clip&&anim!=='death'&&anim!=='recall'){
        const duration=clip.duration;
        let time;
        if(cleave)time=cleaveTime;
        else if(label==='rRun'||label==='rLand'){
          const start=label==='rRun'?this.viUlt.end:this.viUlt.land;
          time=Math.min(duration,(tick-start)*seconds)
        }else if(trigger.worldTime!=null){
          time=Math.min(duration,trigger.worldTime)
        }else if(trigger.rule){
          time=RiftAnimation.sample(trigger,tick,clip)
        }else if(trigger.cast){
          const {start,finish}=trigger.cast;
          const contact=Math.min(duration,trigger.contact??duration*.58);
          time=tick<=finish ? contact*Math.max(0,tick-start)/Math.max(1,finish-start)
            : contact+(duration-contact)*Math.min(1,(tick-finish)/trigger.recovery);
        }else if(trigger.sustained){
          const phase=Math.max(0,(tick-trigger.start)*seconds);
          time=label==='spin' ? (phase%spinSeconds)*duration/spinSeconds : phase%duration;
        }else if(trigger.swing){
          time=this.attackTime(trigger,tick,clip)
        }else{
          const age=Math.max(0,now-trigger.start*RiftContent.tick_ms);
          if(age<Math.min(trigger.ms,duration*1000))time=age/1000
        }
        if(time!=null){
          this.pose(this.clips[label]?label:'attack',0,0,trigger!==this.trigger);
          this.current.time=time;
          this.trigger=trigger;
          this.lock=!trigger||trigger.rule||trigger.sustained||trigger.cast||trigger.worldTime!=null?0:trigger.until;
          sampled=true
        }
      }
      if(!sampled){
        this.trigger=null;this.lock=0;this.trail=null;
        this.pose(anim,0,rate)
      }
      this.strike=this.weapon&&this.trigger?.swing&&this.trigger.released&&
        (tick-this.trigger.finish)*RiftContent.tick_ms<95?this.trigger:null;
      this.restoreWings();
      this.mixer.update(dt);this.first=false;
    }
  }
  function take(key,scene){
    const v=pool.get(key)?.pop()||new Actor(key);v.first=true;v.lock=0;v.trigger=null;v.trail=null;
    library.get(key).users++;scene.add(v.root);return v
  }
  function disposeActor(actor){
    if(actor.materials)for(const mat of actor.materials.values())mat.dispose();
    actor.root.traverse(o=>{if(o.isSkinnedMesh)o.skeleton.dispose()});
    actor.mixer.uncacheRoot(actor.root)
  }
  function drop(actor){
    library.get(actor.key).users--;
    actor.restoreWings();actor.root.removeFromParent();actor.mixer.stopAllAction();
    actor.setCue(null);
    actor.current=null;actor.trigger=null;actor.trail=null;actor.strike=null;actor.lock=0;
    if(actor.hitLight)actor.hitLight.value=0;
    if(actor.tailLight)actor.tailLight.value.w=0;
    if(actor.avatar)actor.avatar.mat.map=actor.avatar.base;
    actor.viUlt=null;
    if(actor.gauntlet)actor.gauntlet.color.setRGB(1,1,1);
    if(!pool.has(actor.key))pool.set(actor.key,[]);
    const list=pool.get(actor.key);
    if(list.length<32)list.push(actor);
    else disposeActor(actor);
  }
  return {name,load,ensure,rosterKeys,trim,take,drop,receive,useWorldRigs,
    assetModel:key=>library.get(key)?.model,keys:()=>[...library.keys()],clips:key=>library.get(key)?.clips}
})();
