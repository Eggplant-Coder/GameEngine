// Real roster trials, on the same 60 Hz display timeline as the local videos.
// Store only event timings. Playback reuses the Client banks and attack WAVs.
async cfg=>{
  const v=RiftTest.view, audio=RiftSpellAudio, logs=[], played=[], basics=[], ms=RiftContent.tick_ms;
  LocalSound.reset();
  LocalSound.enter(document.querySelector('#audio'));
  const session=cfg.five?FiveReview.trial(cfg.seat,cfg.key):RosterReview.start(cfg.seat,cfg.key);
  const {scene}=session;
  const owner=RiftSpellCues.key(scene.initial.me.id);
  const native=HTMLMediaElement.prototype.play;
  let videoTime=0,firstTick=scene.initial.tick;
  const settle=async()=>{
    await Promise.resolve();
    if(!audio.stats().pending)return;
    const until=performance.now()+4000;
    while(audio.stats().pending&&performance.now()<until)await new Promise(resolve=>setTimeout(resolve,3));
    if(audio.stats().pending)throw Error('Stalled decode '+cfg.slug);
  };
  audio.observe(c=>{
    const incoming=scene.label==='Kassadin.P'&&c.owner===RiftSpellCues.key(scene.initial.units.find(u=>u.seat===scene.foe)?.id);
    if((c.owner!==owner&&!incoming)||videoTime<0)return;
    if(c.op==='started'){
      played.push([c.event,c.id,c.volume]);
      return
    }
    const {owner:who,pos,hero,tick,trigger,...cue}=c;
    if(incoming){cue.caster='Lux';cue.external=true}
    if(c.op==='play')cue.gain=+Math.max(0,1-Math.hypot(pos.x-v.focus.x,pos.y-v.focus.y)/2250).toFixed(4);
    logs.push([videoTime,cue]);
  });
  HTMLMediaElement.prototype.play=function(){
    const path=this.src.split('/assets/audio/')[1];
    if(path&&videoTime>=0)basics.push({time:videoTime,level:this.volume,path,voice:this});
    return native.call(this)
  };
  try{
    await settle();
    async function step(at,stamp){
      videoTime=stamp;
      const sample=at===0?v.frame:session.feed(at);
      const frame=sample.frame??sample;
      LocalSound.frame(frame,v.focus,false,1,v.arenaFX?.cues);
      await settle()
    }
    await step(0,-1);
    for(let n=1;n<cfg.start;n+=cfg.five?1:4)await step(n,-1);
    for(let j=0;j<cfg.frames;j++){
      const t=cfg.start+Math.max(0,j-cfg.pre)*1000/(60*ms);
      await step(t,Math.round(j*1000/60))
    }
    for(const {time,path,level,voice}of basics){
      const stop=voice.flightStop;
      const fade=stop?{after:Math.max(0,Math.round((stop.tick-firstTick-cfg.start)*ms+cfg.pre/60*1000-time)),ms:stop.ms}:null;
      logs.push([time,{op:'basic',path,level:+level.toFixed(5),...(fade&&{fade})}])
    }
    logs.sort((a,b)=>a[0]-b[0]);
    return {hero:scene.champ??scene.hero,slot:scene.slot,logs,played}
  }finally{
    audio.observe(null);
    HTMLMediaElement.prototype.play=native;
    LocalSound.reset()
  }
}
