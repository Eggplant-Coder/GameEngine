'use strict';
const {dist,reach,hold}=require('../shared');
module.exports={
  build:[1055,3006,3153,6672,3072,3053],learn:'QEW',
  duel(c,u,commit,{d,range,cast,lethal,reset}){
    const {m}=c;
    const [q,,e,r]=m.can.cast;
    if(r&&commit&&d<860)return cast('R',m);
    if(q&&d<596&&(commit||d<range)&&(d>range||reset||lethal))return cast('Q');
    if(e&&d<range+30)return cast('E',m);
  },
  whileLocked(m){
    if(!m.can.locomotion&&!m.can.attack)return this.use('alpha',hold);
  },
  recoverSpell(c){
    const {m,now,hp,threat}=c;
    if(now<(this.meditateUntil??0)&&threat>480)return this.use('meditate',hold);
    if(hp<.48&&m.can.cast[1]&&threat>855&&!m.can.shop&&now-this.lastDamage>1.4){
      this.meditateUntil=now+3.65;
      return this.spell(c,'W',m,'meditate');
    }
  },
  interceptSpell(c,closest){
    const {m}=c;
    if(m.can.cast[0]&&dist(m,closest)<586)
      return this.spell(c,'Q',closest,'intercept');
  },
  campSpell(c,mob,objective,mode){
    const {m}=c;
    const [q,,e]=m.can.cast;
    const d=dist(m,mob);
    if(q&&d<600&&mob.hp>100)return this.spell(c,'Q',mob,mode);
    if(e&&d<reach(m,mob)&&mob.hp>260)return this.spell(c,'E',m,mode);
  },
};
