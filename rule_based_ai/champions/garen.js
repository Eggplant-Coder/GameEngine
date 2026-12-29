'use strict';
const {dist,health,reach,near,best}=require('../shared');
module.exports={
  build:[1054,3006,6631,3071,3053,3075],learn:'EQW',focus:'EQW',
  duel(c,u,commit,{d,cast}){
    const {m,now,hp}=c;
    const [q,w,e,r]=m.can.cast;
    const k=m.rank[3]-1;
    if(r&&d<398&&u.hp+u.shield<=[125,200,275][k]+[.25,.30,.35][k]*(u.max_hp-u.hp)+5)return cast('R',u,'execute');
    if(w&&d<425&&(now-this.lastDamage<1||hp<.83))return cast('W',m,'brace');
    if(m.spinning)return null;
    if(e&&d<295&&!m.empowered&&m.level===1&&m.can.attack)return this.hit(c,u,'opening-auto');
    if(q&&!m.empowered&&d<(commit&&e?570:340))return cast('Q',m);
    if(e&&!m.empowered&&d<312)return cast('E',m);
  },
  farm(c,u,push,{d,mob,cast}){
    const {m,b}=c;
    const [q,,e]=m.can.cast;
    if(!m.spinning&&!m.empowered&&e&&d<315&&(mob||near(b.creeps,m,320).length>=3&&c.threat>565))return cast('E',m);
    if(q&&!m.empowered&&!m.spinning&&d<300&&m.attackWait>5&&(mob||u.kind==='Siege'))return cast('Q',m);
  },
  disengage(c){
    const {m}=c;
    const [q,w]=m.can.cast;
    if(w)return this.spell(c,'W',m,'brace');
    if(q&&!m.empowered)return this.spell(c,'Q',m,'disengage');
  },
  busyAttacking(m){return m.spinning},
  followWave(c,creep,creeps){
    if(!c.m.spinning)return;
    const center=best(near(creeps,c.m,440),u=>dist(c.m,u)-near(creeps,u,280).length*190);
    return this.walk(c,center||creep,'spin-wave',65);
  },
  followTarget(c,u,commit,pct){
    if(!c.m.spinning)return;
    const {now,hp,threat:d}=c;
    if(now-this.lastE>2.35&&pct>.34&&hp<pct+.15&&d<380)return this.fallBack(c,'spin-out');
    if(d>125&&d<525&&(hp>.48||commit))return this.walk(c,u,'spin-follow',50);
    if(d<295)return this.stop(c,'spin');
    return null;
  },
  shortTrade(c,pct){
    const {m,now,threat:d}=c;
    if(now-this.lastE>2.7&&!m.empowered&&m.attackWait>0&&pct>.31&&d<405&&!m.can.cast[2])
      return this.fallBack(c,'short-trade');
  },
  chaseRange(m){
    return m.level<4?48:210;
  },
  pursue(m,d){return m.empowered&&d<510},
  towerSpell(c,f,d){
    const {m,now}=c;
    if(m.can.cast[0]&&!m.empowered&&d<reach(m,f)&&m.attackWait>5&&now-this.lastQ>1.2)
      return this.spell(c,'Q',m,'siege');
  },
  laneTrade(c,creeps,allyWave,lethal){
    const {m,b,now,hp,enemy,threat}=c;
    if(enemy&&enemy.champion==='Darius'&&now<715&&!lethal){
      const pack=near(creeps,m,315);
      if(m.spinning&&pack.length>=2&&hp>.42&&now-this.lastE<2.45){
        const center=best(pack,u=>dist(u,enemy)*.35-near(pack,u,250).length*105);
        return this.walk(c,center,'sweep-wave',60);
      }
      if(m.can.cast[2]&&!m.spinning&&!m.empowered&&pack.length>=3&&threat<550)
        return this.spell(c,'E',m,'sweep-wave');
      if(m.level<4&&threat>340&&threat<680&&!m.spinning&&!m.empowered){
        const safe=best(creeps.filter(u=>dist(m,u)<420&&!b.risky(u,60)),u=>u.hp+dist(u,m)*.38);
        if(safe)return this.hit(c,safe,'safe-farm');
        if(!allyWave.length||hp<.52)return this.fallBack(c,'respect');
      }
    }
  },
  canSustain(c){
    const {now,hp,threat}=c;
    return threat>820&&now-this.lastDamage>4&&hp>.21;
  },
  breakTrade(c){
    const {m,b,now,enemy,allies,threat}=c;
    if(now<850&&enemy&&threat<730&&enemy.champion==='Darius'&&!b.risky(m,25)&&!m.spinning&&!m.empowered){
      const execute=m.can.cast[3]&&health(enemy)<.36;
      if(!execute&&!m.can.cast[2]&&now-this.lastE<7.7&&health(enemy)>.25&&allies.length===0){
        if(threat<495)return this.escape(c,'break-trade');
        const free=b.foes[c.l].filter(u=>dist(m,u)<reach(m,u)&&!b.risky(u,20));
        if(free.length&&m.can.attack)return this.hit(c,best(free,u=>u.hp),'safe-farm');
        return this.stop(c,'wait-spin');
      }
    }
  },
};
