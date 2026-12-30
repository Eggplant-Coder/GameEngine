'use strict';
const {dist,near,ranked,damageAmount,magicDamage,step,predict}=require('../shared');
module.exports={
  build:[1056,6655,3020,3089,3135,3157],learn:'QEW',focus:'QWE',
  estimate(m,index,u){
    const a=damageAmount(this.kit[index+1]),rank=m.rank[index];
    let base=ranked(a.by_rank,rank)+ranked(a.ap_by_rank,rank)*m.ap;
    if(a.missing_hp_multiplier)base*=Math.min(a.missing_hp_cap,1+a.missing_hp_multiplier*(1-u.hp/u.max_hp));
    return magicDamage(base,u);
  },
  // Rank directions by the first two contacts, including intervening bodies.
  // Never count a low-health third minion behind two healthy blockers.
  farmPriority(c,creeps){
    const {m,units}=c;
    if(!m.can.cast[0]||!creeps.length||c.eval?.unsafe)return;
    const s=this.kit[1].stats,range=s.range[0],r=s.radius[0];
    const targets=units.filter(u=>u.attackable&&['Hero','Melee','Caster','Siege','Super','Monster','Summon'].includes(u.kind)&&dist(m,u)<=range+u.radius);
    let aim,score=0;
    for(const u of creeps){
      const length=dist(m,u);
      if(length>range||length<1)continue;
      const dx=(u.x-m.x)/length,dy=(u.y-m.y)/length;
      const hits=[];
      for(const v of targets){
        const x=v.x-m.x,y=v.y-m.y,d=x*dx+y*dy,h=(r+v.radius)**2-(y*dx-x*dy)**2;
        if(h>=0&&d>=0&&d-Math.sqrt(h)<=range)hits.push([Math.max(0,d-Math.sqrt(h)),v]);
      }
      hits.sort((a,b)=>a[0]-b[0]);
      let n=0;
      for(const [,v] of hits.slice(0,s.contacts[0])){
        if(!creeps.includes(v))continue;
        const hp=this.forecast(c,v).expected;
        if(hp>0&&hp<=this.estimate(m,0,v))n+=v.kind==='Siege'||v.kind==='Super'?1.8:1;
      }
      if(n>score){score=n;aim=u}
    }
    if(aim)return this.spell(c,'Q',aim,score>=2?'double-stack':'stack');
  },
  cage(c,u){
    const {m}=c,s=this.kit[3].stats;
    if(!m.can.cast[2]||u.immobile)return;
    const shape=this.kit[3].effects[0].basic_effects[0].CreateArea.shape.Ring;
    const edge=(s.radius[0]+s.inner[0])/2;
    const aim=predict(u,this.kit[3].cast+shape.delay_ms/1000,this.dt);
    const center=step(aim,m,edge);
    if(dist(m,center)<=s.range[0])return this.spell(c,'E',center,'cage-edge');
  },
  duel(c,u,commit,{d,cast,line,aim}){
    const {m}=c,[q,w,,r]=m.can.cast;
    if(r&&d<=this.kit[4].stats.range[0]&&u.hp+u.shield<=this.estimate(m,3,u))return cast('R',u,'burst');
    const cage=this.cage(c,u);
    if(cage)return cage;
    if(w&&d<this.kit[2].stats.range[0]&&(u.immobile||near(c.b.enemies,u,300).length>=2))
      return cast('W',aim(1.2),'dark-matter');
    const s=this.kit[1].stats;
    if(q&&d<s.range[0])return line('Q',s.radius[0],s.speed[0],s.contacts[0]);
  },
  disengage(c){
    if(c.enemy&&!c.m.towerFocus)return this.cage(c,c.enemy);
  },
  farm(c,u,push,{d,cast,mob,cluster}){
    if(c.m.can.cast[1]&&d<this.kit[2].stats.range[0]&&(mob||push&&cluster.length>=3))return cast('W');
    if(mob&&c.m.can.cast[0]&&d<this.kit[1].stats.range[0])return cast('Q');
  }
};
