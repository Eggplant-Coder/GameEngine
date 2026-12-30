'use strict';
const {dist,reach,near,best,ranked,damageAmount}=require('../shared');
module.exports={
  build:[1054,3047,3078,3053,4401,3075],learn:'QEW',focus:'QWE',
  farmPriority(c,wave){
    const {m}=c,armed=m.attackBuff==='Q';
    if((!armed&&!m.can.cast[0])||c.eval?.unsafe)return;
    const q=this.kit[1],damage=damageAmount(q);
    const bonus=ranked(damage.by_rank,m.rank[0])+damage.flat_per_stack*m.stacks;
    const target=best(wave,u=>{
      if(dist(m,u)>reach(m,u)+q.stats.range_bonus[0])return Infinity;
      const {expected}=this.forecast(c,u);
      const total=(m.ad+bonus)*100/(100+Math.max(0,u.armor));
      if(expected>total||expected<=0)return Infinity;
      return expected/total-(['Siege','Super'].includes(u.kind)?2:0);
    });
    if(!target)return;
    return armed?this.hit(c,target,'siphon-last-hit'):this.spell(c,'Q',m,'arm-siphon');
  },
  duel(c,u,commit,{d,range,cast,reset}){
    const {m,b,hp}=c,[q,w,e,r]=m.can.cast;
    if(r&&d<450&&(hp<.72||near(b.enemies,m,520).length>=2))return cast('R',m,'fury');
    if(m.attackBuff==='Q'&&d<=range+this.kit[1].stats.range_bonus[0])return this.hit(c,u,'siphon');
    if(q&&d<=range+this.kit[1].stats.range_bonus[0]&&(reset||m.can.attack))return cast('Q',m);
    if(w&&!u.immobile&&d<=this.kit[2].stats.range[0]&&(commit||d<480))return cast('W');
    if(e&&d<=this.kit[3].stats.range[0]&&(commit||u.immobile||m.mana>m.max_mana*.52))return cast('E');
  },
  disengage(c){
    if(c.enemy&&c.m.can.cast[1]&&c.threat<=this.kit[2].stats.range[0]&&!c.enemy.immobile)
      return this.spell(c,'W',c.enemy,'wither-peel');
  },
  farm(c,u,push,{mob,d,cluster,cast}){
    const {m}=c;
    if(mob&&m.can.cast[0]&&d<=reach(m,u)+this.kit[1].stats.range_bonus[0])return cast('Q',m);
    if(m.can.cast[2]&&d<=this.kit[3].stats.range[0]&&(mob||push&&cluster.length>=4&&m.mana>m.max_mana*.55))
      return cast('E');
  },
  towerSpell(c,f,d){
    if(c.m.can.cast[0]&&d<=reach(c.m,f)+this.kit[1].stats.range_bonus[0])
      return this.spell(c,'Q',c.m,'siege');
  },
};
