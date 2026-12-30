'use strict';
const {dist,health,reach,near,hold,point,step,best,rng}=require('./shared');
const Base=require('./base');
const {evaluate,exposes}=require('./evaluation');
module.exports=class V2Player extends Base{
  constructor(data,team,role,board){
    super(data,team,role);
    this.teamPlan=board;
    this.evaluation=null;
    this.rand=rng(board.seed,team,role);
    this.buyAt=this.budget();this.resetHp=.253+this.rand()*.074;
    this.mission=null;this.roamAt=126+this.rand()*38;
    this.lastQ=this.lastW=this.lastE=this.lastR=this.lastVision=this.lastDamage=this.lastFlash=-1e4;
    this.evading=this.lastReset=this.towerExit=0;
    this.mode='spawn';this.destination='';
    if(role==='jungle')this.planClear();
  }

  budget(){
    const base=this.role==='support'?830:this.role==='jungle'?1050:1080;
    return Math.round(base+this.rand()*500);
  }
  use(mode,action){this.mode=mode;return action}
  stop(c,mode){
    const {m}=c;
    return this.use(mode,(m.attackTarget||m.moveGoal)&&m.can.locomotion?{op:'Stop'}:hold);
  }
  // A valid Move order can oscillate against the Nexus or a camp wall.
  // Track actual displacement, not the moving animation or desired goal.
  detour(c,p){
    const {m,now,b}=c;
    if(this.bypass&&now<this.bypass.until&&dist(m,this.bypass.dest)>85)
      return this.use('detour',m.moveGoal&&dist(m.moveGoal,this.bypass.dest)<55?hold:point('Move',this.bypass.dest));
    this.bypass=null;
    if(!this.anchor||now-this.anchor.last>.55||dist(m,this.anchor)>125){
      this.anchor={x:m.x,y:m.y,start:now,last:now};
      return null;
    }
    this.anchor.last=now;
    if(now-this.anchor.start<1.5)return null;
    this.anchor=null;
    if(this.lastBlock&&dist(m,this.lastBlock)<190&&now-this.lastBlock.time<12&&
       m.can.recall&&now-this.lastDamage>2.5&&c.threat>1000&&!b.risky(m,180)){
      this.lastBlock=null;this.mission=null;
      return this.use('unstick-recall',{op:'Recall'});
    }
    this.lastBlock={x:m.x,y:m.y,time:now};
    const d=Math.max(1,dist(m,p)),dx=(p.x-m.x)/d,dy=(p.y-m.y)/d;
    const base=this.data.geometry.forts.find(f=>f.role==='nexus'&&f.team===this.team).pos;
    const side=(m.x-base.x)*dy-(m.y-base.y)*dx>0?1:-1;
    const k=dist(m,base)<1200?side:(this.turnSide=-(this.turnSide||1));
    const dest={x:m.x+dy*k*565+dx*110,y:m.y-dx*k*565+dy*110};
    if(b.risky(dest,30))return null;
    this.bypass={dest,until:now+1.95};
    return this.use('detour',point('Move',dest));
  }
  // A Move also clears a stale Attack. Hold alone would continue walking
  // toward the last minion or champion after the safety decision changed.
  withdraw(c,mode){
    const {m,enemy,b}=c;
    if(!m.can.locomotion)return this.stop(c,mode);
    const tower=b.risky(m,35);
    const away=tower||enemy;
    const back=this.escapePoint(c);
    let dest=back;
    if(away){
      const candidates=[back,step(m,away,-520),step(m,this.home,520)];
      const distanceToThreat=p=>Math.min(...c.foes.map(e=>dist(e,p)),tower?dist(p,tower)-400:Infinity);
      const score=p=>{
        const next=step(m,p,Math.min(420,dist(m,p)));
        return -distanceToThreat(next)+dist(next,this.home)*.12+(b.risky(next,15)?600:0);
      };
      dest=best(candidates,score);
    }
    return this.use(mode,m.moveGoal&&dist(m.moveGoal,dest)<100?hold:point('Move',dest));
  }
  walk(c,p,mode,epsilon=105){
    const {m}=c;
    if(!m.can.locomotion)return this.use(mode,hold);
    if(exposes(c,p))return this.withdraw(c,'unsafe-path');
    if(dist(m,p)>390){
      const avoid=this.detour(c,p);
      if(avoid)return avoid;
    }
    if(dist(m,p)<Math.min(55,epsilon))return this.stop(c,mode);
    return this.use(mode,m.moveGoal&&dist(m.moveGoal,p)<epsilon?hold:point('Move',p));
  }
  hit(c,u,mode){
    const {m}=c;
    if(dist(m,u)>reach(m,u)&&exposes(c,u))return this.withdraw(c,'unsafe-chase');
    if(m.can.locomotion&&dist(m,u)>reach(m,u)+120){
      const avoid=this.detour(c,u);
      if(avoid)return avoid;
    }
    if(m.attackTarget===u||!m.can.attack&&!m.can.locomotion)return this.use(mode,hold);
    return this.use(mode,point('RightClick',u));
  }
  escapePoint(c){
    const {m,b,lane,s,enemy}=c;
    const tower=b.risky(m,this.recover?330:160);
    if(tower){
      // At the overlap between turrets, escaping just the first one can
      // reverse our order every decision. Clear the entire group together.
      const close=b.towers.filter(t=>dist(m,t)<t.range+t.radius+m.radius+600);
      if(close.length>1){
        const paths=Array.from({length:16},(_,i)=>({
          x:m.x+Math.cos(i*Math.PI/8)*800,y:m.y+Math.sin(i*Math.PI/8)*800
        }));
        return best(paths,p=>{
          const first=step(m,p,120);
          let clearance=Infinity;
          for(const t of close){
            const gain=dist(first,t)-dist(m,t);
            clearance=Math.min(clearance,dist(p,t)-t.radius-t.range+2*gain);
          }
          return -clearance+dist(p,this.home)*.08;
        });
      }
      const p=lane.at(s-1550);
      return dist(p,tower)>1150&&dist(p,m)<2350?p:step(tower,m,1470);
    }
    if(dist(m,lane.at(s))>1280||this.role==='jungle'){
      if(enemy&&dist(enemy,m)<680){
        const p=step(m,enemy,-780);
        if(!b.risky(p,90))return p;
      }
      return step(m,this.home,Math.min(1500,dist(m,this.home)));
    }
    return lane.at(s-1260);
  }
  fallBack(c,mode){return this.walk(c,this.escapePoint(c),mode)}
  reset(c){
    const {m,hp,threat,b,now,l}=c;
    if(m.can.shop){
      if(this.recover||this.outside){this.buyAt=this.budget();this.lastReset=now}
      this.recover=this.outside=false;
      this.mission=null;
      if(hp<.92||m.max_mana&&m.mana<m.max_mana*.77)return this.use('fountain',hold);
      return null;
    }
    this.outside=true;
    const quiet=threat>1110&&now-this.lastDamage>2.6;
    const jungle=this.role==='jungle';
    const oom=m.max_mana>0&&m.mana<49&&m.mana/m.max_mana<.14;
    const sustain=this.canSustain?.(c);
    const low=!sustain&&hp<this.resetHp-(jungle ? .045 : 0);
    const window=jungle?!this.busyCamp(c):b.pressure[l]>220||near(b.foes[l],m,1450).length===0;
    const shop=m.gold>=this.buyAt&&now-this.lastReset>77&&(window||m.gold>this.buyAt+550)&&this.shop(m);
    const prepping=b.guard?.role===this.role||this.response==='join'||b.next.dragon-now<28&&b.next.dragon-now>0&&this.role!=='top'||
      b.structures.some(t=>t.attackable&&dist(t,m)<1280&&b.minions.some(u=>dist(u,t)<870));
    if(low||quiet&&!prepping&&!this.mission&&(shop||oom&&m.gold>460&&window))this.recover=true;
    if(sustain&&hp>.42&&m.gold<this.buyAt)this.recover=false;
    if(!this.recover)return null;
    this.mission=null;
    if(m.can.recall&&quiet&&!b.risky(m,330)&&!b.creeps.some(u=>dist(m,u)<680)&&dist(m,this.home)>2100)
      return this.use('recall',{op:'Recall'});
    if(dist(m,this.home)<2400)return this.walk(c,this.home,'walk-home');
    return this.escape(c,'reset');
  }
  context(obs){
    const {me:m,tick,units,projectiles:shots}=obs;
    const b=this.teamPlan;
    b.observe(tick,units,this.lanes);
    const now=b.now,hp=health(m);
    let l=this.lane;
    if(now>810){
      const split=this.role==='top'&&now<1100&&b.pressure[0]<0;
      l=split?0:b.push;
    }
    // Newly respawned teammates push out the broken inhibitor lane in
    // company. Do not call back the allies who are already sieging.
    if(b.breach!==null&&dist(m,this.home)<4600&&this.role!=='top'){
      this.relief={lane:b.breach,until:now+42};
    }
    if(this.relief&&now<this.relief.until)l=this.relief.lane;
    if(b.alarm&&dist(m,this.nexus)>5600)l=b.alarm.lane;
    const lane=this.lanes[l],s=lane.project(m);
    const allies=b.friends.filter(u=>u.role!==this.role&&dist(m,u)<1275);
    const foes=near(b.enemies,m,1650);
    const carry=b.byRole.bot;
    const enemy=best(foes,u=>dist(m,u)+health(u)*305-(u.immobile?150:0)-
      (this.role==='support'&&carry&&dist(carry,u)<430?230:0));
    const threat=enemy?dist(m,enemy):Infinity;
    return {m,b,now,tick,units,shots,hp,l,lane,s,allies,foes,enemy,threat};
  }
  decide(obs){
    const {me:m,tick}=obs;
    const now=tick*this.dt;
    if(!this.base)this.base=this.data.champions.find(v=>v.key===m.champion.toLowerCase());
    if(m.can.shop){
      const buy=this.shop(m);
      if(buy)return this.use('shop',buy);
    }
    const {learn,focus}=this.strategy;
    const order=m.level<=3?learn:focus||learn;
    for(const slot of 'R'+order){
      const i='QWER'.indexOf(slot);
      if(m.can.learn[i]&&(m.level>3||!m.rank[i]))return this.use('learn',{op:'Learn',slot});
    }
    if(m.hp<this.previousHP)this.lastDamage=now;
    this.previousHP=m.hp;
    if(m.hp<=0||m.stunned||m.dashing||m.recalling||m.windup||m.casting&&!this.mobileCast?.(m))
      return this.use(m.recalling?'recalling':'locked',hold);
    const locked=this.whileLocked?.(m);
    if(locked)return locked;
    const c=this.context(obs);
    this.evaluation=c.eval=evaluate(c,this.evaluation);
    const {b,enemy,allies,foes,threat,hp}=c;
    this.answer(c);
    const pending=this.continueSpell?.(c);
    if(pending)return pending;
    const defense=this.defensive(c);
    if(defense)return defense;
    const tower=b.risky(m,5),cover=tower?b.cover(tower):[];
    if(m.towerFocus)this.towerExit=now+2.4;
    if(m.towerFocus||tower&&(!cover.length||cover.length===1&&health(cover[0])<.43)||now<this.towerExit&&b.risky(m,160))
      return this.escape(c,'exit-tower');
    const recover=this.recoverSpell?.(c);
    if(recover)return recover;
    // With a visible and vulnerable Nexus, complete the siege before
    // spending gold, leaving for an objective or taking a last hit.
    if(b.closing&&!c.eval?.shouldRetreat&&dist(m,this.nexus)<2100){
      const siege=this.siege(c);
      if(siege)return siege;
    }
    const reset=this.reset(c);
    if(reset)return reset;
    const dodge=this.dodgeShot(c);
    if(dodge)return dodge;
    if(c.eval?.shouldRetreat){
      const mode=c.eval.reasons.includes('OUTNUMBERED')?'outnumbered':'losing-fight';
      if(hp<.45)return this.escape(c,mode);
      return this.withdraw(c,mode);
    }
    if(this.role==='support'&&enemy){
      const response=this.screenCarry(c);
      if(response)return response;
    }
    const maintain=this.maintain?.(c);
    if(maintain)return maintain;
    const trade=this.breakTrade?.(c);
    if(trade)return trade;
    if(b.crisis&&now<b.recallUntil&&b.reinforcements.includes(this.role)&&m.can.recall&&now-this.lastDamage>1.5&&
       threat>930&&dist(m,this.home)>5800){
      this.mission=null;
      return this.use('defend-recall',{op:'Recall'});
    }
    if(b.alarm&&dist(m,this.nexus)>5600&&dist(m,this.home)>6200&&threat>970){
      this.mission=null;
      return this.walk(c,c.lane.at(2900),'cover-base');
    }
    const mission=this.setMission(c);
    if(mission)return this.missionAction(c,mission);
    const group=now>800&&allies.length>=2&&b.pressure[c.l]>650;
    if(this.role==='jungle'&&now<1100&&!group){
      if(enemy&&threat<(this.encounterRange?.(c)??735)&&!b.risky(enemy,50)){
        const answer=this.fight(c);
        if(answer)return answer;
      }
      const camp=this.clear(c);
      if(camp)return camp;
    }
    return this.lanePlay(c);
  }
};
