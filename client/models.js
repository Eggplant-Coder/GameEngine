// The supplied models have one rig per actor and share geometry, materials
// and atomic clips. Only nearby actors own active mixers.
const RiftModels=(()=>{
  const T=THREE,library=new Map(),waiting=new Map(),pool=new Map();
  const loader=new ThreeRift.loader.GLTFLoader();
  const maps=RiftContent.models;
  const decode=s=>Uint8Array.fromBase64?Uint8Array.fromBase64(s):Uint8Array.from(atob(s),c=>c.charCodeAt(0));
  function receive(key,s){const f=waiting.get(key);waiting.delete(key);if(f)f(s)}
  async function asset(key){
    const data=await new Promise((resolve,reject)=>{
      waiting.set(key,resolve);
      const js=document.createElement('script');
      js.src='./play/models/'+key+'.js';
      js.onerror=()=>reject(Error('無法讀取模型 '+key));js.onload=()=>js.remove();document.head.append(js)
    });
    const bytes=await new Response(new Blob([decode(data)]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer();
    if(bytes.byteLength!==maps[key].bytes)throw Error('模型長度不符 '+key);
    return loader.parseAsync(bytes,'')
  }
  const species={Blue:'blue',Red:'red',Wolf:'murkwolf',Pup:'murkwolfmini',Raptor:'razorbeak',Chick:'razorbeakmini',
   FirstScuttle:'crab',Scuttle:'crab',Gromp:'gromp',Krug:'krugmini',AncientKrug:'krug',MiniKrug:'krugminimini',
   Grub:'voidgrub',Herald:'riftherald',Baron:'baron',Elder:'elder-dragon'};
  function name(u){
    if(u.champion)return u.champion.toLowerCase()+'-base';
    if(u.monster)return 'sru-'+(species[u.monster]||'dragon')+'-base';
    if(u.kind==='Ward')return (u.max_hp===4?'control':'sight')+'ward-base';
    if(u.kind==='Summon')return (u.pet==='Mercenary'?'sru-riftherald':'sru-voidgrub')+'-base';
    if(['Melee','Siege','Super','Caster'].includes(u.kind))return u.team.toLowerCase()+'-'+u.kind.toLowerCase();
    return ''
  }
  function clips(key,actions){
    const meta=maps[key].clips;
    const find=(...choices)=>{
      for(const str of choices){
        const m=actions.find(c=>c.name.toLowerCase()===str)||actions.find(c=>meta[c.name]===str||meta[c.name]?.endsWith('_'+str));
        if(m)return m
      }
    };
    return {
      idle:find('idle1','idle1_base','idle','idle_normal','idle_aggro','idle_var2','idle2'),
      walk:find('run','run_base','walk','run2','run_fast','run_haste'),
      qRun:key==='garen-base'?find('run_spell1','run_haste','run_base'):null,
      attack:find('attack1','attack1_base','attack','attack2','attack2_base','crit'),
      death:find('death','death_base','death1'),
      recall:find('recall_loop','recall','recall_base','channel','spell2_loop'),
      charge:find('charge'),
      Q:find('spell1','spell1_base','spell1_in','spell1_north'),
      W:find('spell2','spell2_in','spell2_base','spell2_loop'),
      E:find('spell3','spell3_0','spell3_north','spell3_south','spell3_base'),
      R:find('spell4','spell4_base','spell4_in','spell4_loop','crit')
    }
  }
  async function load(view,progress){
    const keys=Object.keys(maps);let cursor=0,done=0;
    async function next(){
      for(;;){
        const key=keys[cursor++];if(!key)return;
        const gltf=await asset(key);
        const used=new Map();
        gltf.scene.traverse(o=>{
          if(!o.isMesh)return;
          const mat=o.material;
          if(!used.has(mat)){
            const base=mat.map?new T.MeshBasicMaterial({map:mat.map,color:mat.color,side:T.DoubleSide,alphaTest:mat.transparent?.22:0}):
              new T.MeshLambertMaterial({color:mat.color,vertexColors:!!o.geometry.attributes.color,side:T.DoubleSide});
            if(base.map){base.map.anisotropy=2;view.renderer.initTexture(base.map)}
            if(!o.geometry.attributes.normal&&!base.map)o.geometry.computeVertexNormals();
            used.set(mat,base)
          }
          o.material=used.get(mat);o.frustumCulled=false;
        });
        library.set(key,{model:gltf.scene,clips:clips(key,gltf.animations)});
        progress(++done,keys.length);
      }
    }
    await Promise.all([next(),next(),next()])
  }
  class Actor{
    constructor(key){
      const src=library.get(key);if(!src)throw Error('模型不存在 '+key);
      this.key=key;this.root=ThreeRift.skeleton.clone(src.model);
      this.display=key.endsWith('-base')?RiftContent.champion_display[key.slice(0,-5)]:null;
      this.baseScale=100*(this.display?.model_scale??1);
      this.root.scale.setScalar(this.baseScale);
      this.mixer=new T.AnimationMixer(this.root);this.clips=src.clips;
      this.grips={L:this.root.getObjectByName('GripL'),R:this.root.getObjectByName('GripR')};
      this.actions=new Map();this.current=null;this.lock=0;this.seen=0;this.first=true;
      this.root.traverse(o=>{if(o.isMesh){o.frustumCulled=false;o.renderOrder=1}});
    }
    // Retain the R contact pose on the wing joints while the body is free
    // to walk, attack or cast again. Sample the GLB once, never per frame.
    spreadWings(contact,weight){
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
      for(const {joint,normal} of this.wings)joint.quaternion.copy(normal);
      this.wingsHeld=false
    }
    pose(label,dx=0,scale=1,force=false){
      const clip=this.clips[label]||this.clips.idle||this.clips.walk;
      if(!clip)return;
      let action=this.actions.get(clip);
      if(!action){action=this.mixer.clipAction(clip);this.actions.set(clip,action)}
      if(action!==this.current||force){
        const prev=this.current;
        const single=label==='death'||label==='attack'||label.length===1;
        action.reset().setLoop(single?T.LoopOnce:T.LoopRepeat,single?1:Infinity);
        action.clampWhenFinished=single;action.play();
        if(prev&&prev!==action)action.crossFadeFrom(prev,.085,false);
        this.current=action;
        if(!this.first&&!single&&dx>0)action.time=dx*clip.duration;
      }
      action.setEffectiveTimeScale(scale)
    }
    place(x,y,z,heading,anim,dt,now,rate,trigger,modelScale=1,tick=0){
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
      const timed=trigger?.cast && this.clips[trigger.anim];
      if(timed){
        // Sample the clip on the simulation clock, including pause, replay and
        // enemies entering vision halfway through the cast. Do not restart at hit.
        const {start,finish}=trigger.cast;
        const duration=timed.duration;
        const contact=Math.min(duration,trigger.contact??duration*.58);
        const t=tick<=finish ? contact*Math.max(0,tick-start)/(finish-start)
          : contact+(duration-contact)*Math.min(1,(tick-finish)/trigger.recovery);
        this.pose(trigger.anim,0,0,trigger!==this.trigger);
        this.current.time=t;
        this.trigger=trigger;this.lock=0;
      }else if(trigger&&trigger!==this.trigger){
        this.trigger=trigger;
        const clip=trigger.clip||trigger.anim, speed=trigger.speed||1;
        if(this.clips[clip]){
          this.pose(clip,0,speed,true);
          this.lock=now+Math.min(trigger.ms,this.clips[clip].duration*1000/speed);
        }
      }
      if(!timed&&(now>=this.lock||anim==='death'||anim==='recall'))this.pose(anim,0,rate);
      this.restoreWings();
      this.mixer.update(dt);this.first=false;
    }
  }
  function take(key,scene){
    const v=pool.get(key)?.pop()||new Actor(key);v.first=true;v.lock=0;v.trigger=null;v.trail=null;
    scene.add(v.root);return v
  }
  function drop(actor){
    actor.restoreWings();actor.root.removeFromParent();actor.mixer.stopAllAction();actor.current=null;
    if(!pool.has(actor.key))pool.set(actor.key,[]);
    const list=pool.get(actor.key);
    if(list.length<32)list.push(actor);
    else{
      actor.root.traverse(o=>{if(o.isSkinnedMesh)o.skeleton.dispose()});actor.mixer.uncacheRoot(actor.root)
    }
  }
  return {name,load,take,drop,receive,keys:()=>[...library.keys()],clips:key=>library.get(key)?.clips}
})();
