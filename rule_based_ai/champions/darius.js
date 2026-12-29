'use strict';
const {near,hold,step}=require('../shared');
module.exports={
  build:[1055,3047,3071,6631,3053,3075],learn:'QWE',
  duel(c,u,commit,{d,pct,range,cast,aim,reset}){
    const {m,now,hp}=c;
    const [q,w,e,r]=m.can.cast;
    const base=this.base.ad+(m.level-1)*this.base.ad_up;
    const dmg=(125*m.rank[3]+.75*Math.max(0,m.ad-base))*(1+.2*Math.min(5,u.marked));
    if(r&&d<526&&u.hp+u.shield<=dmg+15)return cast('R',u,'execute');
    if(w&&reset&&d<range+23&&now-this.lastW>1)return cast('W',m,'reset');
    if(q&&d<451&&(d>240||!m.can.attack)&&now-this.lastQ>1){
      this.edgeUntil=now+.76;
      return cast('Q',m,'outer-blade');
    }
    if(e&&d>range+35&&d<518&&(commit||pct<hp||u.marked>=2))return cast('E',aim(.23));
  },
  farm(c,u,push,{d,mob,cast}){
    const {m,b}=c;
    const [q,w]=m.can.cast;
    if(q&&d<445&&(mob||near(b.creeps,m,450).length>=3))return cast('Q',m);
    if(w&&d<298&&m.attackWait>6&&u.hp<m.ad*1.35)return cast('W',m);
  },
  mobileCast(m){
    return m.pose==='Q'&&m.can.locomotion;
  },
  continueSpell(c){
    const {m,b,now,enemy,threat}=c;
    // Decimate has a mobile windup exposed only as a pose. Do not queue
    // E or R until it actually ends, even if the HUD reports them ready.
    if(m.pose==='Q'||!m.can.locomotion){
      if(m.can.locomotion&&enemy&&now<(this.edgeUntil??0)&&threat<550){
        const dest=step(enemy,m,345);
        if(!b.risky(dest,60))return this.walk(c,dest,'outer-blade',35);
      }
      return this.use('casting',hold);
    }
  },
};
