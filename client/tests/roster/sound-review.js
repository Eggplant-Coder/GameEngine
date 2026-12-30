// The local clip is still a silent capture. Play only the events which
// crossed its display timeline, with the same WEMs as an offline match.
(()=>{
  const player=document.getElementById('local'),toggle=document.getElementById('listen');
  const sound=RiftSpellAudio,extra=new Map(),tip=document.getElementById('audio-note');
  let active=false,ready=false,clip,cursor=0,at=-1,raf=0;
  function stop(){
    cancelAnimationFrame(raf);
    raf=0;at=-1;cursor=0;
    sound.reset();
    for(const track of extra.keys())track.pause();
    extra.clear()
  }
  function select(){
    stop();
    const slug=player.src.split('/').pop().replace('.mp4','');
    clip=RiftSkillReview[slug];
    tip.textContent=({
      'ashe-p':'冰霜射擊沿用艾希的普攻命中音。',
      'ezreal-p':'每次增加層數時，聽到的是觸發疊層的技能命中音。',
      'morgana-p':'生命回復伴隨原技能音效，沒有額外疊加治療聲。'
    })[slug]||'';
    tip.hidden=!tip.textContent;
    resync()
  }
  function apply(){
    const pause=player.paused||document.hidden;
    sound.transport(pause,player.playbackRate);
    for(const track of extra.keys()){
      track.playbackRate=player.playbackRate;
      if(pause)track.pause();
      else if(track.paused&&!track.ended)track.play().catch(()=>extra.delete(track))
    }
  }
  function resync(){
    if(!active||!ready||!clip)return;
    apply();
    if(!raf&&!player.paused&&!document.hidden)raf=requestAnimationFrame(step)
  }
  function step(){
    raf=0;
    if(!active||!ready||!clip||player.paused||document.hidden)return;
    const now=player.currentTime*1000;
    if(now<at-30||now-at>300&&at>=0){stop();apply()}
    if(at<0){
      while(cursor<clip.logs.length&&clip.logs[cursor][0]<now-85)cursor++
    }
    at=now;
    while(cursor<clip.logs.length&&clip.logs[cursor][0]<=now+6){
      const [start,cue]=clip.logs[cursor++];
      if(cue.op==='basic'){
        const a=new Audio('../../assets/audio/'+cue.path);
        a.volume=cue.level;a.playbackRate=player.playbackRate;
        extra.set(a,{cue,start});a.onended=a.onerror=()=>extra.delete(a);
        a.play().catch(()=>extra.delete(a))
      }else sound.submit({...cue,hero:clip.hero,owner:'review'},cue.gain??1)
    }
    for(const [a,{cue,start}]of extra){
      if(!cue.fade)continue;
      const elapsed=now-start-cue.fade.after;
      if(elapsed>=cue.fade.ms){a.pause();extra.delete(a)}
      else if(elapsed>0)a.volume=cue.level*(1-elapsed/cue.fade.ms)
    }
    raf=requestAnimationFrame(step)
  }
  toggle.onclick=async()=>{
    if(active){
      active=false;stop();
      toggle.setAttribute('aria-pressed','false');toggle.textContent='試聽音效';return
    }
    try{
      toggle.disabled=true;toggle.textContent='載入音效…';
      sound.unlock();
      await sound.prepare(null,true);
      ready=true;active=true;
      toggle.setAttribute('aria-pressed','true');toggle.textContent='音效開';
      document.getElementById('restart').click();
      select()
    }catch(e){
      toggle.textContent='重試音效';tip.hidden=false;
      tip.textContent='無法載入本機技能音效。';console.warn(e)
    }finally{toggle.disabled=false}
  };
  player.addEventListener('loadstart',select);
  player.addEventListener('seeking',stop);
  for(const evt of ['play','playing','pause','seeked','ratechange'])player.addEventListener(evt,resync);
  document.addEventListener('visibilitychange',resync);
  window.addEventListener('pagehide',stop);
  select()
})();
