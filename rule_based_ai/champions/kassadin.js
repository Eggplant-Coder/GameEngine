'use strict';
const {dist,reach,near,step}=require('../shared');
module.exports={
  build:[1056,6655,3020,3157,3089,3135],learn:'QWE',focus:'EQW',
  duel(c,u,commit,{d,range,cast,aim,reset}){
    const {m,b,hp}=c,[q,w,e,r]=m.can.cast;
    if(m.attackBuff==='W'&&d<range+this.kit[2].stats.range_bonus[0])return this.hit(c,u,'nether-blade');
    if(w&&d<range+this.kit[2].stats.range_bonus[0]&&(reset||m.mana<m.max_mana*.42))return cast('W',m);
    if(q&&d<this.kit[1].stats.range[0])return cast('Q');
    if(e&&d<this.kit[3].stats.radius[0])return cast('E',aim(this.kit[3].cast));
    const blink=this.kit[4],cost=blink.cost.by_stack.cost_by_stack;
    const n=Math.min(m.stacks||0,cost.length-1),reserve=cost[Math.min(n+1,cost.length-1)];
    if(r&&commit&&hp>.52&&d>range+50&&d<blink.stats.range[0]+blink.stats.radius[0]-65&&m.mana>=cost[n]+reserve){
      const landing=step(m,u,Math.min(blink.stats.range[0],d-115));
      if(!b.risky(landing,100)&&near(b.enemies,landing,720).length<=1+c.eval.allies)
        return cast('R',landing,'rift-in');
    }
  },
  escapeDash(c,retreat){
    if(c.m.can.cast[3]&&c.m.can.locomotion){
      const p=step(c.m,retreat,Math.min(this.kit[4].stats.range[0],dist(c.m,retreat)));
      if(!c.b.risky(p,40))return this.spell(c,'R',p,'rift-out');
    }
  },
  farm(c,u,push,{d,cast,cluster,mob}){
    const {m}=c;
    if(m.can.cast[1]&&d<reach(m,u)+this.kit[2].stats.range_bonus[0]&&m.attackWait>4)return cast('W',m);
    if(m.can.cast[0]&&d<this.kit[1].stats.range[0]&&(mob||d>reach(m,u)&&u.hp<m.ad*1.45))return cast('Q');
    if(m.can.cast[2]&&d<this.kit[3].stats.radius[0]&&(mob||push&&cluster.length>=3))return cast('E');
  },
};
