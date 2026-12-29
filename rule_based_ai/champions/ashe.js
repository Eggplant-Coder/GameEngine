'use strict';
const {dist,reach}=require('../shared');
module.exports={
  build:[1055,3006,6672,3153,3036,3072],learn:'WQE',
  duel(c,u,commit,{d,range,cast,aim,lethal,reset}){
    const {m,hp,allies}=c;
    const [q,w,,r]=m.can.cast;
    if(r&&d<1830&&(d<610&&hp<.68||u.immobile||lethal||commit&&allies.some(a=>dist(a,u)<770)))
      return cast('R',aim(.25,1500),'arrow');
    if(q&&d<range+15&&reset)return cast('Q',m);
    if(w&&d<1130&&(d<780||lethal||m.mana>135))return cast('W',aim(.25,2000));
  },
  farm(c,u,push,{d,mob,cast,cluster}){
    const {m}=c;
    const [q,w]=m.can.cast;
    if(q&&d<725&&m.attackWait>5)return cast('Q',m);
    if(w&&d<1050&&(mob||cluster.length>=3&&push))return cast('W');
  },
  disengage(c){
    const {m,enemy}=c;
    const [,w]=m.can.cast;
    if(!enemy||m.towerFocus)return;
    if(w)return this.spell(c,'W',enemy,'disengage');
  },
  towerSpell(c,f,d){
    const {m}=c;
    if(m.can.cast[0]&&d<reach(m,f)&&m.attackWait>4)return this.spell(c,'Q',m,'siege');
  },
  scout(c,pit){
    const {m,now}=c;
    if(m.can.cast[2]&&now-this.lastE>52)return this.spell(c,'E',pit,'scout');
  },
};
