// Seat order is top, jungle, mid, bot, support on each side. Each bit
// exchanges the two champions at that role without advancing the world RNG.
globalThis.pairedRoster=function pairedRoster(seed){
  // Fold all 32 seed bits into five. Each aligned block of 32 seeds
  // enumerates all 32 lineups once (see python/rift.py).
  let x=seed>>>0;
  x^=x>>>16;
  x^=x>>>8;
  x^=x>>>5;
  const mask=(x*13)&31;
  return Array.from({length:10},(_,seat)=>
    mask&(1<<(seat%5))? (seat+5)%10 : seat);
};

// Normal offline matches sample without replacement. Keep pairedRoster stable
// for recorded benchmarks, native parity and callers specifying teams=paired.
globalThis.RiftDraft=(()=>{
  const poolByRole={
    top:['garen','darius','nasus'], jungle:['masteryi','vi','amumu'],
    mid:['ahri','lux','kassadin','veigar'], bot:['ashe','ezreal'],
    support:['leona','morgana','blitzcrank']
  };
  const labels={top:'上路',jungle:'打野',mid:'中路',bot:'下路',support:'輔助'};
  const pools=RiftContent.seat_roles.map(r=>Object.freeze(poolByRole[r]));
  const roles=RiftContent.seat_roles.map(r=>labels[r]);
  function deal(seed,seat,champion,previous=[]){
    if(!Number.isInteger(seat)||seat<0||seat>=10||
       (champion!==undefined&&!pools[seat%5].includes(champion)))
      throw Error('無效的英雄或席位');
    const picked=Array(10).fill(null);
    let state=seed>>>0;
    function draw(options){
      state=(state+0x9e3779b9)>>>0;
      let z=Math.imul(state^(state>>>16),0x21f0aaad);
      z=Math.imul(z^(z>>>15),0x735a2d97);
      return options[((z^(z>>>15))>>>0)%options.length];
    }
    // On the first visit even the highlighted seat is drawn from its pool.
    picked[seat]=champion??draw(pools[seat%5]);
    // A manual replacement retains the other lanes. Clicking an opponent
    // already in this role trades their champion for the former pick.
    const opposite=(seat+5)%10;
    for(let i=0;i<10;i++){
      if(i===seat)continue;
      const choices=pools[i%5].filter(k=>!picked.includes(k));
      const keep=i===opposite&&previous[i]===picked[seat]?previous[seat]:previous[i];
      picked[i]=choices.includes(keep)?keep:draw(choices);
    }
    return picked;
  }
  return {deal,pools:Object.freeze(pools),roles:Object.freeze(roles)};
})();
