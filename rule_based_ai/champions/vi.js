'use strict';
const {clamp,dist,reach,hold,point,predict}=require('../shared');
module.exports={
  build:[1055,3047,6692,3071,3053,3075],learn:'WEQ',focus:'QEW',
  duel(c,u,commit,{d,range,cast,aim,lethal,reset}){
    const {m,now,allies}=c;
    const [q,,e,r]=m.can.cast;
    if(!m.can.locomotion)return null;
    if(r&&commit&&d<776&&d>290&&(allies.length||lethal)&&!u.immobile)return cast('R');
    if(q&&commit&&d<708&&d>285){
      this.chargeTarget=u;
      return cast('Q',aim(.3));
    }
    if(e&&d<range+42&&reset&&now-this.lastE>.72)return cast('E',m,'reset');
  },
  continueSpell(c){
    const {m,hp,enemy,threat}=c;
    if(m.charging!==null){
      const disengage=c.eval?.unsafe||c.eval?.shouldRetreat||hp<.26;
      const target=disengage?this.escapePoint(c):enemy&&threat<860?enemy:this.chargeTarget||this.escapePoint(c);
      const wait=this.ticks(clamp((dist(m,target)-200)/475*1.25,.21,1.25));
      const aim=target.moving?predict(target,.22,this.dt):target;
      return this.use('charge',m.can.cast[0]&&m.charging>=wait?point('Q',aim):hold);
    }
  },
  interceptSpell(c,closest){
    const {m}=c;
    if(m.can.cast[2]&&m.attackWait>8&&dist(m,closest)<260&&c.now-this.lastE>.8)
      return this.spell(c,'E',m,'intercept');
  },
  campSpell(c,mob,objective,mode){
    const {m,now}=c;
    const [q,,e]=m.can.cast;
    const d=dist(m,mob);
    if(e&&d<reach(m,mob)+30&&m.attackWait>this.ticks(.38)&&now-this.lastE>1)
      return this.spell(c,'E',m,mode);
    if(q&&m.can.locomotion&&d>365&&d<610&&mob.hp>350&&!objective){
      this.chargeTarget=mob;
      return this.spell(c,'Q',mob,mode);
    }
  },
};
