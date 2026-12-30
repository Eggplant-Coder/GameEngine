'use strict';
const {dist,reach,near,blocked,predict}=require('../shared');
module.exports={
  build:[1054,3111,3190,3068,3075,4401],learn:'QEW',focus:'QWE',escortOffset:145,
  hook(c,u){
    const {m,b,units,eval:ev}=c,s=this.kit[1].stats,d=dist(m,u);
    if(!m.can.cast[0]||!ev?.canEngage||!ev.allies||d<350||d>s.missile_range[0]-30)return;
    const point=predict(u,this.kit[1].cast+d/s.speed[0],this.dt);
    if(dist(m,point)>s.missile_range[0]||b.risky(point,60)||blocked(m,u,point,units,s.radius[0],1))return;
    return this.spell(c,'Q',point,'rocket-grab');
  },
  peel(c,u){
    const {m,b,threat}=c;
    if(threat<=reach(m,u)){
      if(m.can.cast[2]&&!m.attackBuff)return this.spell(c,'E',m,'power-fist');
      if(m.attackBuff==='E'&&m.can.attack)return this.hit(c,u,'knock-up');
    }
    if(m.can.cast[3]&&threat<this.kit[4].stats.radius[0]&&
        (u.shield>0||u.pose||near(b.enemies,m,550).length>=2||threat<300))
      return this.spell(c,'R',m,'static-field');
  },
  duel(c,u,commit,{d,range,cast}){
    const interrupt=this.peel(c,u);
    if(interrupt)return interrupt;
    const grab=this.hook(c,u);
    if(grab)return grab;
    if(commit&&d>range&&d<530&&c.m.can.cast[1]&&c.eval.allies)return cast('W',c.m,'accelerate');
  },
  disengage(c){
    if(c.m.can.cast[1])return this.spell(c,'W',c.m,'speed-out');
  },
  towerSpell(c,f,d){
    if(c.m.can.cast[2]&&d<reach(c.m,f)&&c.m.attackWait>5)return this.spell(c,'E',c.m,'siege');
  },
};
