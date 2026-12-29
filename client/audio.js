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
  const tones=new Set();
  let chime=null,frozen=false,rate=1;
  function play(a){
    a.play().catch(()=>{
      // A pause can interrupt the initial play() promise before it resolves.
      if(!a.paused||!frozen)playing.delete(a)
    })
  }
  function lastHit(){
    if(!chime||chime.state!=='running')return;
    const t=chime.currentTime,osc=chime.createOscillator(),gain=chime.createGain();
    osc.frequency.setValueAtTime(1360,t);
    osc.frequency.exponentialRampToValueAtTime(1860,t+.075);
    gain.gain.setValueAtTime(0,t);
    gain.gain.linearRampToValueAtTime(.032,t+.005);
    gain.gain.exponentialRampToValueAtTime(.0001,t+.15);
    tones.add(osc);osc.onended=()=>tones.delete(osc);
    osc.connect(gain);gain.connect(chime.destination);osc.start(t);osc.stop(t+.16)
  }
  function toggle(button){
    enabled=!enabled;
    if(enabled&&globalThis.AudioContext){
      chime??=new AudioContext();
      chime.resume().catch(()=>{})
    }else if(chime)chime.suspend().catch(()=>{});
    button.textContent=enabled?'音效開':'音效關';
    button.setAttribute('aria-pressed',enabled);
    if(!enabled)reset()
  }
  function reset(){
    for(const a of playing)a.pause();
    playing.clear();
    for(const osc of tones)osc.disconnect();
    tones.clear();
    if(frozen&&enabled&&chime)chime.resume().catch(()=>{});
    frozen=false;rate=1
  }
  function frame(f,focus,paused=false,speed=1){
    if(!enabled)return;
    const nextRate=Math.max(.5,Math.min(4,speed));
    if(rate!==nextRate){
      rate=nextRate;
      for(const a of playing)a.playbackRate=rate
    }
    if(frozen!==paused){
      frozen=paused;
      if(chime)(paused?chime.suspend():chime.resume()).catch(()=>{});
      for(const a of playing){
        if(paused)a.pause();
        else if(!a.ended)play(a)
      }
    }
    if(paused||!f.events.length)return;
    if(f.events.some(e=>e.kind==='LastHit'&&(f.tick-e.tick)*RiftContent.tick_ms<=167&&
      e.source?.slot===f.me.id.slot&&e.source.generation===f.me.id.generation))lastHit();
    for(const e of f.events){
      if((f.tick-e.tick)*RiftContent.tick_ms>50||!e.source||playing.size>=6)continue;
      const u=f.units.find(v=>v.id.slot===e.source.slot&&v.id.generation===e.source.generation);
      if(!u)continue;
      const d=Math.hypot(u.pos.x-focus.x,u.pos.y-focus.y);
      if(d>2050)continue;
      const name=u.champion?.toLowerCase(),slot=e.kind?.Release??e.kind?.Channel;
      let family='';
      if(e.kind===(u.champion?'BasicRelease':'Basic'))family=name==='ahri'?'ahri-attack':u.monster==='Baron'?'baron-basic':name+'-aa';
      if(slot)family=name==='ahri'?'ahri-'+ahri[slot]:name==='lux'&&slot==='Q'?'lux-binding':name==='ashe'&&slot==='E'?'hawkshot-cast':name+'-'+slot.toLowerCase();
      const files=RiftSounds[family];if(!files)continue;
      const a=new Audio(root+files[e.id%files.length]);a.volume=.16*(1-d/2050);
      a.playbackRate=rate;
      playing.add(a);
      a.onended=a.onerror=()=>playing.delete(a);play(a)
    }
  }
  return {toggle,frame,reset}
})();
