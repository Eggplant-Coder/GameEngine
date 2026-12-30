'use strict';
const {dist,health,near,best,blocked}=require('../shared');
module.exports={
  build:[1056,3158,3190,6653,3157,3089],learn:'QWE',
  duel(c,u,commit,{d,cast,aim,line,lethal}){
    const {m,hp,allies}=c;
    const [q,w,,r]=m.can.cast;
    if(r&&d<545&&(allies.length||lethal)&&hp>.33)return cast('R',m,'tether');
    if(q&&d<1220){
      const bind=line('Q',70,1200);
      if(bind)return bind;
    }
    if(w&&d<885&&(u.immobile||d<560||lethal||m.mana>m.max_mana*.61)&&
      (u.immobile||lethal||m.mana>145||!m.rank[2]))return cast('W',aim(.25));
  },
  farm(c,u,push,{d,mob,cast,cluster}){
    const {m}=c;
    const [q,w]=m.can.cast;
    if(w&&d<880&&(mob||push&&cluster.length>=3))return cast('W');
    if(q&&mob&&d<1100)return cast('Q');
  },
  blockShot(c,p,along){
    const {m}=c;
    if(m.can.cast[2]&&along<p.speed*.21)return this.spell(c,'E',m,'black-shield');
  },
  disengage(c){
    const {m,enemy}=c;
    const [q]=m.can.cast;
    if(enemy&&!m.towerFocus&&q&&!blocked(m,enemy,enemy,c.units,70,1))
      return this.spell(c,'Q',enemy,'disengage');
  },
  peel(c,enemy){
    const {m,units,threat}=c;
    if(m.can.cast[0]&&threat<1220&&!blocked(m,enemy,enemy,units,70,1))
      return this.spell(c,'Q',enemy,'peel-bind');
    if(m.can.cast[1]&&threat<885&&(enemy.immobile||threat<450))
      return this.spell(c,'W',enemy,'peel-zone');
  },
  protect(c,needy){
    const {m,enemy,allies,shots}=c;
    if(m.can.cast[2]){
      const adc=c.b.byRole.bot;
      const engage=adc&&dist(m,adc)<750&&c.foes.some(v=>
        ['Leona','Vi','Darius'].includes(v.champion)&&!v.immobile&&dist(v,adc)<485);
      if(engage)return this.spell(c,'E',adc,'pre-shield');
      const save=best([m,...near(allies,m,755)].filter(u=>dist(enemy,u)<880&&(
        u.immobile||health(u)<.56||shots.some(p=>{
          const dx=u.x-p.x,dy=u.y-p.y,a=dx*p.dx+dy*p.dy;
          return a>0&&a<p.speed*.42&&Math.abs(dy*p.dx-dx*p.dy)<p.radius+u.radius;
        }))),u=>health(u)-(u.role==='bot' ? .23 : 0));
      if(save)return this.spell(c,'E',save,'black-shield');
    }
  },
};
