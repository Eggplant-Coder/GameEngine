'use strict';
const {dist,near,blocked}=require('../shared');
module.exports={
  build:[1054,3047,3068,6653,4401,3075],learn:'WEQ',focus:'EQW',
  encounterRange(c){
    return c.m.can.cast[0]&&c.eval?.canEngage?this.kit[1].stats.range[0]:735;
  },
  maintain(c){
    const {m,b,now}=c;
    if(!m.can.cast[1])return;
    const w=this.kit[2],radius=w.effects[0].basic_effects[0].CreateArea.radius;
    const combat=b.enemies.some(u=>dist(m,u)<radius);
    const jungle=b.mobs.some(u=>dist(m,u)<radius&&
      (m.attackTarget===u||this.site&&dist(this.site.pos,u)<1200||b.call&&dist(b.call.pit,u)<1500));
    if(combat||jungle)this.auraContact=now;
    // Observe the actual zone. Interrupted or rejected casts never toggle a local flag.
    const drain=w.cost.per_second;
    if(m.aura){
      if(m.mana<drain*2||now-(this.auraContact??-Infinity)>.75)return this.spell(c,'W',m,'despair-off');
    }else if((combat||jungle)&&m.mana>drain*4){
      return this.spell(c,'W',m,'despair-on');
    }
  },
  duel(c,u,commit,{d,cast,line}){
    const {m,b,hp}=c,[q,,e,r]=m.can.cast;
    const qStats=this.kit[1].stats;
    if(r&&near(b.enemies,m,this.kit[4].stats.radius[0]).length>=2)return cast('R',m,'curse');
    if(e&&d<=this.kit[3].stats.radius[0])return cast('E',m,'tantrum');
    if(q&&commit&&hp>.46&&d>300&&d<qStats.range[0]-35)
      return line('Q',qStats.radius[0],qStats.speed[0]);
  },
  campSpell(c,mob,objective,mode){
    const {m,units}=c,d=dist(m,mob),s=this.kit[1].stats;
    if(m.can.cast[2]&&d<=this.kit[3].stats.radius[0])return this.spell(c,'E',m,mode);
    if(!objective&&m.can.cast[0]&&!c.eval?.unsafe&&m.mana>125&&d>440&&d<s.range[0]-100
      &&!blocked(m,mob,mob,units,s.radius[0],1))return this.spell(c,'Q',mob,mode);
  },
  farm(c,u,push,{cast}){
    if(c.m.can.cast[2]&&near(c.b.creeps,c.m,this.kit[3].stats.radius[0]).length>=2)return cast('E',c.m);
  },
};
