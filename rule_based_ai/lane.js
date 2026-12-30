'use strict';
const {dist,health,reach,near,point,step,best}=require('./shared');
module.exports={
  forecast(c,u){
    const {m,b}=c;
    const dmg=m.ad*100/(100+Math.max(0,u.armor));
    const windup=this.base.windup/this.base.base_as;
    const travel=this.base.missile?dist(m,u)/this.base.missile:0;
    const arrival=windup+travel+m.attackWait*this.dt;
    const dps=b.loss.get(u)||0;
    const hp=u.hp+u.shield;
    const expected=hp-Math.min(dps,135)*Math.min(.82,arrival)*.66;
    return {dmg,expected,hp,dps};
  },
  lastHit(c,creeps){
    const {m,b}=c;
    if(this.busyAttacking?.(m))return null;
    let take=null,priority=Infinity,prepare=null;
    for(const u of creeps){
      const gap=dist(m,u)-reach(m,u);
      if(gap>360)continue;
      const {dmg,expected,hp}=this.forecast(c,u);
      const value=expected-(u.kind==='Siege'?200:0);
      if(gap<=0&&m.can.attack&&expected<=dmg&&value<priority){
        take=u;priority=value;
      }else if(gap>0&&hp<dmg*1.65&&(!prepare||u.hp<prepare.hp))prepare=u;
    }
    if(take)return this.hit(c,take,'last-hit');
    if(prepare&&m.attackWait<this.ticks(.38)&&c.threat>(m.range>400?535:440)&&!b.risky(prepare,55)){
      return this.walk(c,step(prepare,m,reach(m,prepare)-45),'line-up',42);
    }
    return null;
  },

  farmSpell(c,u,push){
    if(!this.farm)return null;
    const {m,b}=c;
    const d=dist(m,u),mob=!!u.monster;
    if(!mob&&m.max_mana&&m.mana<Math.max(64,m.max_mana*.22))return null;
    const cluster=near(b.creeps,u,295);
    const cast=(op,p=u)=>this.spell(c,op,p,mob?'burn-objective':'shove');
    const multi=mob||push&&cluster.length>=2||cluster.length>=4;
    return this.farm(c,u,push,{d,mob,cast,cluster,multi})??null;
  },
  siege(c){
    const {b,m,enemy,threat,hp,now}=c;
    const f=best(b.structures.filter(u=>u.attackable&&dist(m,u)<1450),u=>dist(m,u)-(u.kind==='Nexus'?2000:0));
    if(!f||this.busyAttacking?.(m)||now<this.towerExit)return null;
    const tower=f.kind==='Turret'?f:b.risky(f,100);
    if(tower){
      const cover=b.cover(tower);
      if(!cover.length||cover.length===1&&health(cover[0])<.53)return null;
      if(m.range<400&&cover.length<3&&hp<.56&&health(f)>.08)return null;
      if(enemy&&threat<670&&hp<.65&&health(f)>.12)return null;
    }
    if(enemy&&threat<510&&health(f)>.12&&f.kind!=='Nexus')return null;
    const d=dist(m,f);
    if(m.eye&&m.can.ward&&d<1360)return this.use('deploy-herald',point('Ward',step(m,f,270)));
    const cast=this.towerSpell?.(c,f,d);
    if(cast)return cast;
    return this.hit(c,f,'siege');
  },
  escort(c,carry){
    const {m,b,lane}=c;
    const s=lane.project(carry);
    const ahead=this.strategy.escortOffset??30;
    const goal=lane.at(s+ahead);
    const tangent=lane.at(s+ahead+100);
    const offset=this.team==='Blue'?1:-1;
    const side={x:goal.x+(tangent.y-goal.y)*offset*2.15,y:goal.y-(tangent.x-goal.x)*offset*2.15};
    const p=b.risky(side,80)?lane.at(s-135):side;
    if(dist(m,carry)>900&&!b.risky(carry,110))return this.walk(c,carry,'rejoin');
    if(dist(m,p)<165)return this.stop(c,'screen');
    // Already next to our carry, with the desired spot directly behind
    // them. Keep this shoulder instead of pushing into the same body.
    if(dist(m,carry)<190&&dist(carry,p)<230&&
      (m.x-carry.x)*(p.x-carry.x)+(m.y-carry.y)*(p.y-carry.y)<-.5*dist(m,carry)*dist(p,carry))
      return this.stop(c,'screen');
    return this.walk(c,p,'escort',125);
  },
  vision(c){
    const {m,b,now,lane,s}=c;
    if(now<63||now-this.lastVision<72||Math.abs(s-lane.length/2)>1700)return null;
    const pit=b.pit[c.l===0?'north':'dragon'];
    if(m.can.ward&&!m.eye){
      this.lastVision=now;
      return this.use('ward',point('Ward',step(m,pit,355)));
    }
    return this.scout?.(c,pit)??null;
  },
  lanePlay(c){
    const {m,b,l,lane,s,enemy,threat,hp,now}=c;
    const support=this.role==='support',carry=b.byRole.bot;
    const paired=support&&carry&&dist(m,carry)<1900;
    const creeps=near(b.foes[l],m,1340).filter(u=>!b.risky(u,25)||m.range>400&&!b.risky(m,80)&&dist(m,u)<=reach(m,u));
    const allyWave=near(b.wave[l],m,1200);
    const push=now>750||b.call||this.role==='mid'&&now>this.roamAt-9||!enemy||allyWave.length>creeps.length+1||creeps.length>=5;
    const lethal=enemy&&(enemy.hp+enemy.shield<Math.max(m.ad,100)||health(enemy)<.2)&&threat<reach(m,enemy)+85;
    if(!paired&&!lethal){
      const priority=this.farmPriority?.(c,creeps);
      if(priority)return priority;
      const last=this.lastHit(c,creeps);
      if(last)return last;
    }
    const siege=this.siege(c);
    if(siege)return siege;
    const special=this.laneTrade?.(c,creeps,allyWave,lethal);
    if(special)return special;
    if(!paired&&creeps.length>=3&&push&&m.range>400&&threat>550&&!lethal){
      const pack=best(creeps,u=>dist(m,u)-near(creeps,u,290).length*310);
      const waveclear=this.farmSpell(c,pack,true);
      if(waveclear)return waveclear;
    }
    if(enemy&&threat<1420&&!b.risky(m,35)){
      const punish=allyWave.some(u=>u.hp<enemy.ad*1.5&&dist(u,enemy)<reach(enemy,u)+100);
      const heavy=creeps.length>=allyWave.length+3&&hp<.78;
      if(!heavy||punish||lethal||threat<460){
        const fight=this.fight(c);
        if(fight)return fight;
      }
    }
    if(paired)return this.escort(c,carry);
    const creep=best(creeps,u=>Math.max(0,dist(m,u)-reach(m,u))*.85+u.hp*.6-(u.kind==='Siege'?55:0));
    if(creep){
      const follow=this.followWave?.(c,creep,creeps);
      if(follow)return follow;
      const cast=this.farmSpell(c,creep,push);
      if(cast)return cast;
      if(m.range<400&&threat<560&&enemy&&hp+.1<health(enemy)&&dist(m,creep)>reach(m,creep)+50)return this.fallBack(c,'respect');
      const {dmg,expected,hp:life,dps}=this.forecast(c,creep);
      if(dps>9&&life>dmg&&expected<dmg*1.65&&m.attackWait<=4&&dist(m,creep)<=reach(m,creep))
        return this.stop(c,'wait-last-hit');
      return this.hit(c,creep,push?'push':'farm');
    }
    const vision=this.vision(c);
    if(vision)return vision;
    const front=b.front[l];
    let limit=Math.max(lane.length*.455,front-(m.range>400?215:70));
    for(const t of b.towers){
      if(t.lane!==l&&t.lane!==null)continue;
      const x=lane.project(t);
      if(x<s-700||b.cover(t).length>=2)continue;
      limit=Math.min(limit,x-1040);
    }
    if(s>limit+40||dist(m,lane.at(s))>610)return this.walk(c,lane.at(Math.min(s+1600,limit)),'return-lane');
    const goal=lane.at(Math.min(s+1650,limit));
    if(dist(m,goal)<90)return this.stop(c,'hold-wave');
    return this.walk(c,goal,'advance');
  }
};
