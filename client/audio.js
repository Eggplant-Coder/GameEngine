const RiftSounds={
  "ahri-attack": [
    "ahri-attack/547941247.wav",
    "ahri-attack/429489127.wav"
  ],
  "ahri-charm": [
    "ahri-charm/850666001.wav",
    "ahri-charm/429728957.wav"
  ],
  "ahri-fox-fire": [
    "ahri-fox-fire/600109118.wav",
    "ahri-fox-fire/170548952.wav"
  ],
  "ahri-orb": [
    "ahri-orb/1064273841.wav",
    "ahri-orb/334740066.wav"
  ],
  "ahri-passive": [
    "ahri-passive/338455857.wav",
    "ahri-passive/704313670.wav"
  ],
  "ahri-spirit-rush": [
    "ahri-spirit-rush/460339781.wav",
    "ahri-spirit-rush/765120000.wav"
  ],
  "baron-basic": [
    "baron-basic/354923442.wav",
    "baron-basic/159616409.wav"
  ],
  "garen-aa": [
    "garen-aa-63889480.wav",
    "garen-aa-206316614.wav"
  ],
  "garen-e": [
    "garen-e-417478327.wav",
    "garen-e-5845376.wav"
  ],
  "garen-q": [
    "garen-q-536754521.wav",
    "garen-q-642271584.wav"
  ],
  "garen-w": [
    "garen-w-18282464.wav",
    "garen-w-414355549.wav"
  ],
  "hawkshot-cast": [
    "hawkshot-cast-1048576818.wav",
    "hawkshot-cast-413100913.wav"
  ],
  "leona-aa": [
    "leona-aa-689126522.wav",
    "leona-aa-162063785.wav"
  ],
  "leona-e": [
    "leona-e-606727893.wav",
    "leona-e-622933604.wav"
  ],
  "leona-q": [
    "leona-q-149881516.wav",
    "leona-q-256570934.wav"
  ],
  "leona-r": [
    "leona-r-909451855.wav",
    "leona-r-268813398.wav"
  ],
  "leona-sunlight": [
    "leona-sunlight-836514570.wav",
    "leona-sunlight-134510222.wav"
  ],
  "leona-w": [
    "leona-w-354065775.wav",
    "leona-w-557143967.wav"
  ],
  "lux-binding": [
    "lux-binding-148709649.wav",
    "lux-binding-393263512.wav"
  ],
  "lux-e": [
    "lux-e-297022039.wav",
    "lux-e-979274182.wav"
  ],
  "lux-illumination": [
    "lux-illumination-575879865.wav",
    "lux-illumination-295508404.wav"
  ],
  "masteryi-aa": [
    "masteryi-aa-16380216.wav",
    "masteryi-aa-112126905.wav"
  ],
  "masteryi-e": [
    "masteryi-e-289182248.wav",
    "masteryi-e-418782952.wav"
  ],
  "masteryi-q": [
    "masteryi-q-924931329.wav",
    "masteryi-q-48797763.wav"
  ],
  "masteryi-r": [
    "masteryi-r-449771614.wav"
  ],
  "oracle": [
    "oracle-296489751.wav"
  ]
};

const LocalSound=(()=>{
  const playing=new Set(),root='./client/assets/audio/';let enabled=false;
  const ahri={Q:'orb',W:'fox-fire',E:'charm',R:'spirit-rush'};
  let frozen=false,rate=1,chosen=false,lastGold=-Infinity;
  function play(a){
    a.play().catch(()=>{
      // A pause can interrupt the initial play() promise before it resolves.
      if(!a.paused||!frozen)playing.delete(a)
    })
  }
  const personal=(e,f)=>e.source?.slot===f.me.id.slot&&e.source?.generation===f.me.id.generation;
  function reward(f){
    const ms=RiftContent.tick_ms;
    // One attack may finish several minions in the same display slice.
    // Use the credited event, not a death, an XP gain or passive gold.
    let tick=-Infinity;
    for(const e of f.events){
      if(e.kind!=='LastHit'||!(e.value>0)||!personal(e,f))continue;
      const age=(f.tick-e.tick)*ms;
      if(age>=0&&age<=167)tick=Math.max(tick,e.tick)
    }
    if(!Number.isFinite(tick)||(tick-lastGold)*ms<85)return;
    lastGold=tick;
    clip('last-hit/gold.wav',.085,true)
  }
  const key=id=>id==null?null:id.slot+'/'+id.generation;
  const pending=[];
  // Ahri_Base_SFX, Stop_sfx_Ahri_AhriBasicAttack_OnMissileLaunch:
  // action 709351149 stops only the missile container, linearly over 100 ms.
  function stopFlight(voice,tick){
    if(voice&&!voice.flightStop)voice.flightStop={tick,ms:100,gain:voice.volume}
  }
  function fadeFlights(tick){
    for(const voice of playing){
      const stop=voice.flightStop;
      if(!stop)continue;
      const age=Math.max(0,tick-stop.tick)*RiftContent.tick_ms;
      voice.volume=stop.gain*Math.max(0,1-age/stop.ms);
      if(age>=stop.ms){voice.pause();playing.delete(voice)}
    }
  }
  let previous=[];
  function loadScript(path){
    return new Promise(resolve=>{
      const tag=document.createElement('script');
      tag.src=path;
      tag.onload=()=>{tag.remove();resolve()};
      tag.onerror=()=>{tag.remove();console.warn('無法載入音效，保留既有音效',path);resolve()};
      document.head.append(tag)
    })
  }
  async function prepare(){
    await Promise.all([globalThis.RiftAttackSounds||loadScript(root+'attacks/manifest.js'),
      globalThis.RiftSpellAudio||loadScript('./client/spell-audio.js')]);
    const spells=globalThis.RiftSpellAudio;
    if(!spells)return;
    try{
      await spells.prepare(RiftContent.champions);
      spells.preload().catch(e=>console.warn('技能音效將於施放時載入',e))
    }catch(e){console.warn('無法使用 WEM，保留既有音效',e)}
  }
  function material(u){
    if(!u)return 'Flesh';
    if(u.champion)return globalThis.RiftAttackSounds[u.champion]?.armor??'Flesh';
    if(u.kind==='Siege'||u.kind==='Super')return u.team==='Red'?'Metal':'Stone';
    if(['Turret','Nexus','Inhibitor','Ward'].includes(u.kind))return 'Stone';
    if(u.monster==='Red')return 'Wood';
    if(['Blue','Krug','AncientKrug','MiniKrug'].includes(u.monster))return 'Stone';
    return 'Flesh'
  }
  // Match visible releases to confirmed hits, never infer an impact solely
  // from a death, a timer, a spell or a projectile disappearing into fog.
  function attacks(f,focus){
    const profiles=globalThis.RiftAttackSounds;
    if(!profiles)return;
    const ms=RiftContent.tick_ms,lookup=(list,id)=>list.find(u=>u.id.slot===id.slot&&u.id.generation===id.generation);
    const near=(p,r)=>Math.max(0,1-Math.hypot(p.x-focus.x,p.y-focus.y)/r);
    const sample=f.sampleTick??f.tick;
    for(let i=pending.length-1;i>=0;i--){
      const s=pending[i];
      if((f.tick-s.at)*ms>1550){stopFlight(s.flight,f.tick);pending.splice(i,1);continue}
      if(!s.speed)continue;
      const shot=f.projectiles?.find(p=>(p.kind==='Attack'||p.kind==='Flurry')&&key(p.owner)===s.owner&&key(p.target)===s.target);
      if(shot){s.point=shot.pos;s.sample=sample}
      // Resolve any Hit in this same sample before expiring a disappearing
      // projectile. A later hit from another spell must not inherit it.
      else if(s.flight&&f.projectiles&&sample>s.at)s.gone=true
    }
    for(const e of f.events){
      if(!e.source||!['BasicRelease','Hit'].includes(e.kind))continue;
      const age=(f.tick-e.tick)*ms;
      if(age<0||age>50)continue;
      const source=lookup(f.units,e.source),owner=key(e.source),target=key(e.target);
      const victim=e.target&&(lookup(f.units,e.target)??lookup(previous,e.target));
      if(e.kind==='BasicRelease'){
        const profile=profiles[source?.champion];
        if(!profile)continue;
        const speed=RiftContent.champions.find(c=>c.key===source.champion.toLowerCase())?.missile??0;
        const index=e.id%profile.release.length;
        const own=personal(e,f),amount=near(source.pos,1950);
        const voice=clip(profile.release[index],(speed?.138:.082)*amount*(own?1:.64));
        const flight=source.champion==='Ahri'?voice:null;
        if(!victim){stopFlight(flight,f.tick);continue}
        pending.push({owner,target,at:e.tick,speed,profile,index,own,flight,material:material(victim),
          point:source.pos,sample:e.tick,pos:victim.pos});
        if(pending.length>64)stopFlight(pending.shift().flight,f.tick);
        continue
      }
      for(let i=0;i<pending.length;i++){
        const s=pending[i];
        if(s.owner!==owner||s.target!==target||e.tick<s.at)continue;
        const point=victim?.pos??s.pos;
        if(!s.speed&&s.at!==e.tick)continue;
        if(s.speed){
          const remaining=Math.hypot(s.point.x-point.x,s.point.y-point.y);
          const reach=(Math.max(0,e.tick-s.sample)+1.5)*ms*s.speed/1000+(victim?.radius??55);
          if(remaining>reach)continue
        }
        pending.splice(i,1);
        stopFlight(s.flight,f.tick);
        const variants=s.profile[s.material]??s.profile.impact;
        const path=variants[s.index%variants.length];
        const gain=path.startsWith('attacks/')?.16:.105;
        const payout=s.own&&lastGold===e.tick;
        const level=gain*near(point,1950)*(payout?.78:s.own?1:.68);
        // Frost Shot shares the champion attack's impact event. Preserve
        // the existing lane/gold mix and never layer WAV and WEM together.
        const shared=s.profile===profiles.Ashe&&victim?.champion&&!payout&&
          globalThis.RiftSpellAudio?.frost?.(owner,point,level,f.tick);
        if(!shared)clip(path,level);
        break
      }
    }
    for(let i=pending.length-1;i>=0;i--){
      const s=pending[i];
      if(!s.speed||s.gone||!f.units.some(u=>key(u.id)===s.target&&u.hp>0)){
        stopFlight(s.flight,f.tick);pending.splice(i,1)
      }
    }
    previous=f.units
  }
  function toggle(button){
    chosen=true;
    enabled=!enabled;
    button.textContent=enabled?'音效開':'音效關';
    button.setAttribute('aria-pressed',enabled);
    if(!enabled)reset();
    else globalThis.RiftSpellAudio?.unlock()
  }
  // Start only in direct response to entering a game. Muting the HUD also
  // mutes warnings and survives further restarts and seat changes.
  function enter(button){
    if(!chosen)toggle(button);
    else if(enabled)globalThis.RiftSpellAudio?.unlock()
  }
  function clip(path,volume,priority=false){
    if(volume<=.001)return;
    if(playing.size>=8){
      const quietest=[...playing].filter(a=>!a.priority).sort((a,b)=>a.volume-b.volume)[0];
      if(!quietest||!priority&&quietest.volume>=volume)return;
      quietest.pause();playing.delete(quietest)
    }
    const a=new Audio(root+path);a.volume=volume;
    a.priority=priority;a.playbackRate=rate;
    playing.add(a);
    a.onended=a.onerror=()=>playing.delete(a);play(a);
    return a
  }
  function reset(){
    globalThis.RiftSpellAudio?.reset();
    for(const a of playing)a.pause();
    playing.clear();
    lastGold=-Infinity;
    pending.length=0;previous=[];
    frozen=false;rate=1
  }
  function frame(f,focus,paused=false,speed=1,world=[]){
    if(!enabled)return;
    globalThis.RiftSpellAudio?.frame(f,focus,paused,speed);
    const nextRate=Math.max(.5,Math.min(4,speed));
    if(rate!==nextRate){
      rate=nextRate;
      for(const a of playing)a.playbackRate=rate
    }
    if(frozen!==paused){
      frozen=paused;
      for(const a of playing){
        if(paused)a.pause();
        else if(!a.ended)play(a)
      }
    }
    if(paused)return;
    fadeFlights(f.tick);
    for(const event of world){
      const age=(f.tick-event.tick)*RiftContent.tick_ms;
      if(age<0||age>180)continue;
      const distance=event.personal?0:Math.hypot(event.pos.x-focus.x,event.pos.y-focus.y);
      if(distance>=2100)continue;
      clip('world/'+event.name+'.wav',event.level*(1-distance/2100),event.personal)
    }
    if(f.events.length)reward(f);
    attacks(f,focus);
    if(!f.events.length)return;
    for(const e of f.events){
      if((f.tick-e.tick)*RiftContent.tick_ms>50||!e.source||playing.size>=6)continue;
      const u=f.units.find(v=>v.id.slot===e.source.slot&&v.id.generation===e.source.generation);
      if(!u)continue;
      if(e.kind==='BasicRelease'&&globalThis.RiftAttackSounds?.[u.champion])continue;
      const d=Math.hypot(u.pos.x-focus.x,u.pos.y-focus.y);
      if(d>2050)continue;
      const name=u.champion?.toLowerCase(),slot=e.kind?.Release??e.kind?.Channel;
      if(slot&&globalThis.RiftSpellAudio?.handles(u.champion))continue;
      let family='';
      if(e.kind===(u.champion?'BasicRelease':'Basic'))family=name==='ahri'?'ahri-attack':u.monster==='Baron'?'baron-basic':name+'-aa';
      if(slot)family=name==='ahri'?'ahri-'+ahri[slot]:name==='lux'&&slot==='Q'?'lux-binding':name==='ashe'&&slot==='E'?'hawkshot-cast':name+'-'+slot.toLowerCase();
      const files=RiftSounds[family];if(!files)continue;
      clip(files[e.id%files.length],.16*(1-d/2050))
    }
  }
  return {prepare,toggle,enter,frame,reset}
})();
