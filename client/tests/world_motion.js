// Drive the renderer with fractional display ticks, never the arrival clock.
()=>{
  const ms=RiftContent.tick_ms;
  let active,settings,cursor,poster;
  function start(cfg){
    settings=cfg;
    active=cfg.slug==='grub'?WorldReview.grubs(cfg.seed,cfg.stride,cfg.durations):
      cfg.slug==='last-hit'?WorldReview.lastHits(cfg.stride):WorldReview.scenario(cfg.slug,cfg.seed,cfg.stride??1);
    cursor=0;poster=null
  }
  function next(count,images=true){
    const frames=[];
    while(count--){
      const at=Math.max(0,cursor++-settings.pre)*1000/(settings.fps*ms);
      active.feed(at);
      if(cursor===1&&settings.slug.endsWith('-tower')){
        const v=RiftTest.view,fort=v.shown.get(active.result.unit);
        if(v.turretFrame.naturalWidth!==192||!(fort?.hp>0&&fort.hp<=fort.max_hp*.30))
          throw Error(settings.slug+' expected the final plate and the native HUD frame')
      }
      const span=settings.slug==='grub'&&at>=380?960:settings.span;
      if(images)frames.push(WorldReview.picture(1024,576,span).split(',')[1]);
      if(poster==null&&at>=settings.poster)poster=WorldReview.picture(1024,576,settings.span,'image/webp').split(',')[1]
    }
    return frames
  }
  function report(){
    const r=active.report(),names=r.cues.map(c=>c.name),label=r.label;
    const check=(pass,msg)=>{if(!pass)throw Error(label+' '+msg+' ('+names.join(',')+')')};
    if(label==='grub'){
      check(r.count===3&&r.deaths.length===3&&r.stacks===3,'missing grubs');
      check(r.clips.includes('spawn')&&r.clips.includes('idle1')&&r.clips.some(c=>c.startsWith('death')),'incomplete animation');
      check(r.clips.some(c=>c.startsWith('attack'))&&r.mite>r.deaths[2]&&r.small.includes('run'),'missing attack or summon');
      check(!r.cues.some(c=>/dragon-|herald-|crab-/.test(c.asset)),'incorrect sound for Grub');
      check(r.cues.filter(c=>c.asset.startsWith('attacks/ashe-release-')).length===r.shots,'dropped bow sound');
    }else if(label==='last-hit'){
      const coins=r.cues.filter(c=>c.asset?.startsWith('last-hit/'));
      check(r.rewards.length===2&&coins.length===2,'expected two payouts');
      check(coins.every(c=>c.asset==='last-hit/gold.wav'&&c.level===coins[0].level),'shared gold sound');
      for(const [i,coin]of coins.entries()){
        const event=r.rewards[i];
        check(coin.at===event.shown&&coin.at>=event.tick&&event.gold>0,'payout timing');
        check(r.cues.some(c=>c.asset.startsWith('garen-aa-')&&c.at===coin.at&&c.level<coin.level),'melee balance')
      }
    }else if(label.endsWith('-alert')){
      const warnings=r.cues.filter(c=>c.name==='tower-alert'),shots=r.cues.filter(c=>c.name==='tower-launch');
      check(warnings.length===2,'warn once on first lock and again after leaving range');
      check(shots.length===4&&r.maxTier>=3,'missing shots');
      check(r.cues.find(c=>c.name==='tower-hit')?.at>shots[0].at&&shots[0].at>warnings[0].at,'cue order');
      check(r.used.includes(label.split('-')[0]+'_sight'),'aiming beam')
    }else if(label.endsWith('-tower')){
      const side=label.split('-')[0];
      check(r.maxPieces===(side==='red'?17:16),'piece count');
      check(r.death!=null&&r.used.includes(side+'_explode')&&r.used.includes(side+'_break'),'destruction');
      check(names.filter(s=>s==='tower-'+side+'-fall').length===1,'death replayed');
      check(names.filter(s=>s==='tower-shatter').length===1,'shatter');
      check(RiftTest.view.forts[r.site].hp===0,'fort still alive')
    }else if(label==='crab'){
      check(r.monster==='FirstScuttle'&&r.used.includes('crab_wake')&&r.used.includes('crab_dash'),'movement');
      check(names.includes('crab-death')&&r.used.includes('shrine_ally'),'death/shrine');
      check(r.fallen==='entry_448a6eb4'&&r.deathSeconds>.73,'hide pose')
    }else{
      check(r.rig===RiftWildRigs[r.monster].key,'wrong rig');
      check(r.clips.includes('attack1')&&r.fallen==='death'&&r.deathSeconds>1.5,'incomplete poses');
      if(label==='herald'){
        check(r.clips.includes('attack2')&&r.used.includes('herald_slam')&&names.includes('herald-hit'),'fist impact')
      }else check(names.includes(r.monster.toLowerCase()+'-attack'),'elemental strike');
      check(names.includes((label==='elder'?'dragon':label)+'-death'),'death sound')
    }
    check(RiftTest.view.renderer.getContext().isContextLost()===false,'WebGL lost');
    return {r,poster}
  }
  window.motionProbe={start,next,report}
}
