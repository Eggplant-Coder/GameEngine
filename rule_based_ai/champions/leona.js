'use strict';
const {dist,health,reach}=require('../shared');
module.exports={
  build:[1054,3047,3190,3068,3075,4401],learn:'EQW',focus:'WQE',
  duel(c,u,commit,{d,range,cast,aim}){
    const {m,now,hp,allies}=c;
    const [q,w,e,r]=m.can.cast;
    const backup=allies.some(a=>dist(a,u)<Math.max(675,a.range+260)&&health(a)>.32);
    if(q&&d<range+45&&!u.immobile&&now-this.lastQ>1.5)return cast('Q',m,'stun');
    if(r&&d<1140&&backup&&!u.immobile&&(commit||d<550))return cast('R',aim(.5),'solar');
    if(w&&d<520&&(backup||hp<.76))return cast('W',m,'brace');
    if(e&&m.can.locomotion&&backup&&commit&&d>range&&d<852&&(!u.immobile||d>500))
      return cast('E',aim(.25,2000),'engage');
  },
  peel(c,u){
    const {m,threat,now}=c;
    if(threat<=reach(m,u)){
      if(m.can.cast[0]&&!m.attackBuff&&now-this.lastQ>1.5)return this.spell(c,'Q',m,'peel-stun');
      if(m.can.attack)return this.hit(c,u,'peel-auto');
    }
    if(m.can.cast[3]&&!u.immobile&&threat<1100&&!c.eval.canEngage)
      return this.spell(c,'R',u,'peel-solar');
  },
  farm(c,u,push,{d,mob,cast}){
    const {m}=c;
    const [q]=m.can.cast;
    if(q&&d<290&&m.attackWait>6&&mob)return cast('Q',m);
  },
  escortOffset:170,
  disengage(c){
    const {m}=c;
    const [,w]=m.can.cast;
    if(w)return this.spell(c,'W',m,'brace');
  },
  towerSpell(c,f,d){
    const {m,now}=c;
    if(m.can.cast[0]&&!m.empowered&&d<reach(m,f)&&m.attackWait>5&&now-this.lastQ>1.2)
      return this.spell(c,'Q',m,'siege');
  },
};
