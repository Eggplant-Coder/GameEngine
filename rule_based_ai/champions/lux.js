'use strict';
const {dist,health,blocked}=require('../shared');
module.exports={
  build:[1056,6655,3020,3089,3135,3157],learn:'EQW',
  duel(c,u,commit,{d,pct,cast,aim,line}){
    const {m}=c;
    const [q,,e,r]=m.can.cast;
    if(r&&d<3010&&(u.immobile||u.hp<180+72*m.rank[3]||pct<.26)&&d>275)return cast('R',aim(1),'beam');
    if(q&&d<1220){
      const binding=line('Q',70,1200,2);
      if(binding)return binding;
    }
    if(e&&!this.burstAt&&d<1090)return this.zone(c,aim(.25,1200));
  },
  farm(c,u,push,{d,mob,cast,multi}){
    const {m}=c;
    const [q,,e]=m.can.cast;
    if(e&&!this.burstAt&&multi&&d<1050)return this.zone(c,u);
    if(q&&mob&&d<1060)return cast('Q');
  },
  zone(c,p){
    const d=dist(c.m,p);
    this.burstAt=c.now+.27+Math.min(d,1100)/1200;
    return this.spell(c,'E',p,'singularity');
  },
  disengage(c){
    const {m,enemy}=c;
    const [q]=m.can.cast;
    if(enemy&&!m.towerFocus&&q&&!blocked(m,enemy,enemy,c.units,70,2))
      return this.spell(c,'Q',enemy,'disengage');
  },
  protect(c,needy){
    const {m,now,hp,enemy,threat}=c;
    if(m.can.cast[1]&&threat<1080&&(hp<.65&&now-this.lastDamage<1.2||needy&&health(needy)<.55))
      return this.spell(c,'W',needy||enemy,'barrier');
  },
  continueSpell(c){
    const {m,now}=c;
    if(this.burstAt&&now>=this.burstAt){
      if(m.can.cast[2]){this.burstAt=0;return this.spell(c,'E',m,'detonate')}
      if(now>this.burstAt+1.1)this.burstAt=0;
    }
  },
  roamSpell(c,target,d){
    const {m}=c;
    if(m.can.cast[3]&&d>1250&&d<2980&&
       (target.immobile||health(target)<.25))return this.heroSpell(c,target,true);
  },
};
