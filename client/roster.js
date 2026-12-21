// Seat order is bot, top, jungle, mid, support on each side. Each bit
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
