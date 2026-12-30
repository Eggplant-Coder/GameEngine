'use strict';
const {dist,reach,near,step,best,blocked}=require('../shared');
module.exports={
  build:[1055,3006,3078,6672,3036,3072],learn:'QEW',
  duel(c,u,commit,{d,pct,range,cast,aim,line,lethal,reset}){
    const {m,b,now}=c;
    const [q,w,,r]=m.can.cast;
    if(r&&d<2550&&(u.immobile&&pct<.76||pct<.26&&d>range))return cast('R',aim(1,2000),'barrage');
    if(r&&d>range&&near(b.enemies,u,270).length>=2&&c.threat>690)
      return cast('R',aim(1,2000),'barrage');
    if(w&&d<1120&&(q||d<range))return cast('W',aim(.25,1700));
    if(q&&d<1170&&(reset||d>range||now-this.lastW<1||lethal))return line('Q',60,2000);
  },
  farm(c,u,push,{d,mob,cast}){
    const {m,units}=c;
    const [q,w]=m.can.cast;
    if(q&&d<1140&&!blocked(m,u,u,units,60,1)&&(mob||d>reach(m,u)||m.attackWait>6||u.hp<m.ad*1.4))
      return cast('Q');
    if(w&&mob&&d<1100)return cast('W');
  },
  escapeDash(c,retreat){
    const {m}=c;
    const [,,e]=m.can.cast;
    if(e&&m.can.locomotion)return this.spell(c,'E',retreat,'blink-out');
  },
  protect(c,needy){
    const {m,now,hp}=c;
    // Keep a marksman out of point-blank control. Leave room to
    // continue attacking after the blink instead of recalling at once.
    if(m.can.cast[2]&&m.can.locomotion&&hp>.3){
      const diver=best(c.foes.filter(v=>v.range<350&&dist(m,v)<385),v=>dist(m,v));
      if(diver&&!diver.immobile&&now-this.lastE>1){
        const p=step(m,diver,-395);
        if(!c.b.risky(p,100)&&near(c.foes,p,410).length===0)
          return this.spell(c,'E',p,'kite-blink');
      }
    }
  },
  kite(c,u,commit,pct,range){
    const {threat:d}=c;
    if(u.range<350&&!u.immobile&&pct>.3&&d>range-25)return null;
  },
  towerSpell(c,f,d){
    const {m}=c;
    if(m.can.cast[1]&&d<1090)return this.spell(c,'W',f,'mark-tower');
  },
};
