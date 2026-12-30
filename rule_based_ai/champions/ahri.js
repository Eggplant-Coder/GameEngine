'use strict';
const {dist,health,near,step,best}=require('../shared');
module.exports={
  build:[1056,6655,3020,3089,3135,3157],learn:'QWE',focus:'QWE',
  duel(c,u,commit,{d,pct,cast,aim,line}){
    const {m,b,hp}=c;
    const [q,w,e,r]=m.can.cast;
    if(e&&d<962&&(d<790||commit||u.immobile)){
      const charm=line('E',60,1550);
      if(charm)return charm;
    }
    if(q&&d<900)return cast('Q',this.orbLine(c,aim(.25,1550)));
    if(w&&d<540)return cast('W',m);
    if(r&&commit&&hp>.54&&(pct<.55||u.immobile)&&d>425&&d<935&&m.can.locomotion){
      const dest=step(m,u,Math.min(490,d-340));
      const side={x:dest.x+(u.y-m.y)*.21,y:dest.y-(u.x-m.x)*.21};
      if(!b.risky(side,120))return cast('R',side,'dash-in');
    }
  },
  farm(c,u,push,{d,mob,cast,cluster,multi}){
    const {m}=c;
    const [q,w]=m.can.cast;
    if(q&&d<884&&multi)return cast('Q',mob?u:this.orbLine(c,u));
    if(w&&d<510&&(mob||cluster.some(x=>health(x)<.2)))return cast('W',m);
  },
  // Both passes of Ahri's orb can hit several targets. Look along each
  // candidate line and prefer simultaneous waveclear and champion contact.
  orbLine(c,primary){
    const {m,b,enemy}=c;
    const creeps=near(b.foes[c.l],m,945);
    const candidates=[primary,...creeps];
    if(enemy&&dist(m,enemy)<930)candidates.push(enemy);
    return best(candidates,p=>{
      const d=dist(m,p);
      if(d<5)return Infinity;
      const dx=(p.x-m.x)/d,dy=(p.y-m.y)/d;
      function touches(v){
        const x=v.x-m.x,y=v.y-m.y,s=dx*x+dy*y;
        return s>0&&s<930&&Math.abs(dy*x-dx*y)<118;
      }
      let score=touches(primary) ? .8 : 0;
      if(enemy&&touches(enemy))score+=2;
      for(const v of creeps)if(touches(v))score+=1+(v.hp<75+42*m.rank[0] ? .7 : 0);
      return -score;
    })||primary;
  },
  escapeDash(c,retreat){
    const {m}=c;
    const [,,,r]=m.can.cast;
    if(r&&m.can.locomotion)return this.spell(c,'R',retreat,'dash-out');
  },
  disengage(c){
    const {m,enemy}=c;
    const [,w]=m.can.cast;
    if(!enemy||m.towerFocus)return;
    if(w)return this.spell(c,'W',m,'disengage');
  },
  kite(c,u,commit,pct,range){
    const {m,b,now,threat:d}=c;
    if(u.champion==='Lux'&&d<800&&!u.immobile&&!commit&&pct>.32&&now-this.lastQ<2.4){
      const juke=step(m,u,-170);
      juke.x+=(u.y-m.y)*.32;juke.y-=(u.x-m.x)*.32;
      if(!b.risky(juke,55))return this.walk(c,juke,'orb-kite',60);
    }
  },
  roamSpell(c,target,d){
    const {m,b}=c;
    if(m.can.cast[3]&&m.can.locomotion&&c.hp>.6&&d>740&&d<1130&&
       b.friends.some(u=>dist(u,target)<950)){
      const dest=step(m,target,480);
      if(!b.risky(dest,120))return this.spell(c,'R',dest,'flank');
    }
  },
};
