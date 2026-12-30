'use strict';
const {dist,health,near,point,step,best,nearest,epic}=require('./shared');
const campNames={blue:'Blue',gromp:'Gromp',wolves:'Wolf',red:'Red',krugs:'AncientKrug',raptors:'Raptor'};
const groups={blue:['Blue'],red:['Red'],gromp:['Gromp'],wolves:['Wolf','Pup'],raptors:['Raptor','Chick'],krugs:['AncientKrug','Krug','MiniKrug']};
module.exports={
  planClear(){
    const blue=this.team==='Blue';
    this.direction=this.rand()<.59?'top→bot':'bot→top';
    const startBlue=(this.direction==='top→bot')===blue;
    const route=startBlue?['blue','gromp','wolves','raptors','red','krugs']:['red','krugs','raptors','wolves','blue','gromp'];
    const prefix=blue?'order-':'chaos-';
    this.camps=route.map(name=>{
      const site=this.data.geometry.camps.find(u=>u.id===prefix+name);
      const def=this.teamPlan.monster[campNames[name]];
      return {name,pos:site.members[0].pos,next:def.initial,respawn:def.respawn,visited:false};
    });
    this.site=this.camps[0];
    this.gankAt=125+this.rand()*42;
    this.gankBias=this.rand()*480-320;
  },
  // Each invite gets one roll per seat. Readiness can change without rerolling.
  answer(c){
    const {m,b,now,hp,l}=c,call=b.call;
    this.response=null;
    if(!call)return;
    if(this.role==='jungle'){this.response='join';return}
    if(!call.invited.includes(this.role))return;
    if(this.invite!==call.id){
      const support=this.role==='support';
      const wave=near(b.foes[l],m,1350);
      const tower=b.structures.find(t=>t.kind==='Turret'&&t.lane===l&&t.attackable&&dist(m,t)<1600);
      const covered=tower&&b.cover(tower).length>=2;
      const plates=covered&&[.9,.75,.55,.30,0].some(p=>health(tower)>p&&health(tower)-p<.08);
      const danger=near(b.enemies,call.pit,1700).length;
      const distance=dist(m,call.pit);
      const base={mid:.74,bot:.56,support:.89,top:.6}[this.role];
      const urgency=(call.baron ? .19 : 0)+(danger ? .14 : 0);
      const travel=distance<2300 ? .14 : distance>5350 ? -.18 : 0;
      const laneValue=support ? 0 : (plates ? .52 : covered ? .32 : 0)+(wave.length>=4 ? .19 : 0);
      const chance=Math.max(.1,Math.min(.97,base+(hp-.72)*.4+urgency+travel-laneValue));
      const draw=this.rand();
      let plan=hp<.4||draw>chance?'stay':'join';
      if(plan==='join'&&!support&&distance>1750&&wave.length>=2&&!danger)plan='push';
      const leave=now+(plan==='push'?Math.min(8,2+wave.length*1.1):0);
      this.invite=call.id;
      this.choice={plan,leave,reason:plates?'plate':covered?'tower':wave.length>=2?'wave':'map'};
    }
    const choice=this.choice;
    if(hp<.33||this.recover||b.guard?.role===this.role)choice.plan='stay';
    if(choice.plan==='push'&&(now>=choice.leave||!b.foes[l].some(u=>dist(m,u)<1100))){
      choice.plan='join';choice.leave=now;
    }
    this.response=choice.plan;
    b.reply(call,this.role,{...choice,speed:this.base.ms,sent:now});
  },
  setMission(c){
    const {m,b,now,hp}=c;
    const call=b.call,old=this.mission;
    if(b.guard?.role===this.role){
      this.mission=null;
      return {type:'intercept',point:b.guard.point,lane:b.guard.lane};
    }
    if(b.defend&&dist(m,this.home)<8500){
      this.mission=null;
      return {type:'defend',point:b.defend};
    }
    if(call&&this.response){
      this.mission=null;
      if(this.response!=='join'||hp<=.32)return null;
      if(this.role==='jungle'&&now<call.spawn-6&&this.busyCamp(c)&&
         this.campMobs(c,this.site).some(u=>u.hp<520))return null;
      const jungler=b.byRole.jungle;
      const behind=this.role!=='jungle'&&jungler&&dist(jungler,call.pit)>dist(m,call.pit)+2400;
      if(behind&&dist(m,call.pit)>1750&&this.role!=='support')return null;
      return {type:'objective',point:call.pit,call};
    }
    if(old){
      let target=b.enemies.find(u=>u.role===old.targetRole);
      if((!target||b.risky(target,15))&&old.type==='roam'){
        const nearby=near(b.enemies,old.point,1350).filter(u=>!b.risky(u,50));
        const other=nearest(nearby,m);
        if(other){target=other;old.champion=other.champion;old.targetRole=other.role}
      }
      if(target&&dist(target,old.point)<2300){
        old.point={x:target.x,y:target.y};old.seen=now;
      }
      const teammates=b.friends.some(u=>u.role!==this.role&&dist(u,old.point)<2250&&health(u)>.2);
      const urgent=old.type==='roam'&&dist(m,old.point)>2250&&b.foes[1].length>=3&&
        b.foes[1].some(u=>b.ourStructures.some(t=>t.kind==='Turret'&&dist(t,u)<820));
      const memory=old.type==='roam'?5.4:4;
      if(now<old.until&&now-old.seen<memory&&teammates&&!urgent&&hp>.34&&!b.risky(old.point,10))return old;
      this.mission=null;
      if(old.type==='roam')this.roamAt=now+73+this.rand()*36;
      else this.gankAt=now+16+this.rand()*18;
    }
    if(this.role==='mid'&&m.level>=3&&now>=this.roamAt&&now<970&&hp>.59&&m.mana>125&&dist(m,this.home)>5000){
      const lane=this.lanes[1],s=lane.project(m);
      const pressure=b.pressure[1],nearby=b.foes[1].filter(u=>dist(u,m)<1450);
      const pushed=pressure>660&&nearby.length<=1||pressure> -240&&!nearby.length&&s>lane.length*.43;
      if(pushed&&c.threat>680&&s>lane.length*.37){
        this.roamAt=now+2;
        const opt=b.opportunity(m,this.lanes,8400,false);
        if(opt&&opt.score> -260&&this.roamWindow(c,opt)){
          this.mission={...opt,type:'roam',seen:now,until:now+Math.min(34,11+dist(m,opt.point)/305)};
          return this.mission;
        }
      }
    }
    if(this.role==='jungle'&&m.level>=3&&now>=this.gankAt&&now<1190&&hp>.51&&!this.busyCamp(c)){
      this.gankAt=now+2.6;
      const opt=b.opportunity(m,this.lanes,4400,true);
      if(opt&&opt.score>this.gankBias+this.rand()*280){
        this.mission={...opt,type:'gank',seen:now,until:now+10+dist(m,opt.point)/305};
        return this.mission;
      }
    }
    return null;
  },
  roamWindow(c,opt){
    const {b,m,now}=c;
    const distance=dist(m,opt.point);
    if(distance<4700||opt.river)return true;
    const target=b.enemies.find(u=>u.role===opt.targetRole);
    if(now>810||!target||distance>7650||health(target)<.26)return false;
    // Walking to a far lane costs about a wave. Leave enough time for
    // a trade before a known objective window opens.
    const next=Math.min(...Object.keys(b.next).map(k=>Math.max(b.next[k]-16,b.retry[k])).filter(t=>t>now));
    return next-now>Math.min(30,distance/325+5);
  },
  missionAction(c,mission){
    if(mission.type==='objective')return this.takeObjective(c,mission.call);
    const {m,enemy,threat,b}=c;
    if(mission.type==='roam'){
      const target=b.enemies.find(u=>u.role===mission.targetRole);
      if(target&&target===enemy&&c.eval?.canEngage&&!b.risky(target,80)){
        const d=dist(m,target);
        const action=this.roamSpell?.(c,target,d);
        if(action!==undefined)return action;
      }
    }
    if(mission.type==='intercept'){
      if(near(c.foes,m,1200).length>c.allies.length+1&&threat<1100&&!b.crisis)return this.fallBack(c,'wait-defense');
      const wave=near(b.foes[mission.lane],m,1300);
      const closest=best(wave,u=>dist(u,this.home)+u.hp*.15);
      if(closest){
        const action=this.interceptSpell?.(c,closest);
        if(action)return action;
        return this.farmSpell(c,closest,true)||this.hit(c,closest,'intercept');
      }
    }
    if(enemy&&threat<1250&&!b.risky(enemy,15)){
      const action=this.fight(c);
      if(action)return action;
    }
    if(mission.type==='defend'&&dist(m,mission.point)<1250){
      if(enemy&&!c.eval?.canTrade&&dist(m,enemy)<1250)return this.withdraw(c,'hold-defense');
      const creep=nearest(near(b.creeps,m,1200),m);
      if(creep)return this.farmSpell(c,creep,true)||this.hit(c,creep,'defend');
    }
    return this.walk(c,mission.point,mission.type);
  },
  smite(c,mob){
    const {m,b,now}=c;
    if(!m.can.smite||this.role!=='jungle'||!mob||dist(m,mob)>this.data.jungle.smite_range+m.radius+mob.radius-12)return null;
    if(['Pup','Chick','MiniKrug','Krug'].includes(mob.monster))return null;
    const amount=m.treats>=35?1400:m.treats>=15?1000:this.data.jungle.smite_damage;
    const next=Math.min(b.next.dragon,b.next.north);
    if(!epic(mob)&&(b.call||next-now<52&&next-now> -30))return null;
    if(mob.hp>amount)return null;
    b.smitedAt=now;
    return this.use('smite',point('D',mob));
  },
  takeObjective(c,call){
    const {m,b,now,enemy,threat}=c;
    const {pit,key}=call;
    const targets=b.mobs.filter(u=>epic(u)&&dist(u,pit)<1550);
    const mob=best(targets,u=>u.hp+dist(m,u)*.22);
    const smite=this.smite(c,mob);
    if(smite)return smite;
    const d=dist(m,pit),help=near(b.friends,pit,1550),risk=near(b.enemies,pit,1550);
    const secure=mob&&mob.hp<Math.max(920,mob.max_hp*.18);
    if(d<1400&&m.can.ward&&!m.eye&&now-this.lastVision>40&&this.role!=='bot'){
      const ward=step(pit,b.pit[key==='dragon'?'north':'dragon'],640);
      if(dist(m,ward)<435&&!secure){
        this.lastVision=now;
        return this.use('river-ward',point('Ward',ward));
      }
    }
    if(enemy&&!b.risky(enemy)&&threat<1160&&(!secure||this.role==='support')){
      const answer=this.fight(c);
      if(answer)return answer;
    }
    if(d>1050&&!mob)return this.walk(c,pit,'rotate-'+key);
    if(!mob){
      if(d>310)return this.walk(c,pit,'scout-'+key);
      return this.stop(c,'wait-'+key);
    }
    if(help.length<risk.length&&!secure&&d<1300)return this.fallBack(c,'yield-pit');
    if(!secure&&mob.hp>mob.max_hp*.94){
      const j=b.byRole.jungle;
      if(this.role!=='jungle'&&(!j||dist(j,pit)>1150)&&d<1000)return this.stop(c,'wait-jungle');
      const minimum=call.baron?3:1;
      if(this.role==='jungle'&&(call.arrived.length<minimum||
        risk.length>=help.length&&call.eta<5&&call.arrived.length<call.promised.length)){
        if(d>520)return this.walk(c,step(pit,this.home,365),'stage-'+key);
        return this.stop(c,'wait-team');
      }
    }
    if(dist(m,mob)>1020)return this.walk(c,mob,'rotate-'+key);
    if(this.role==='support'&&risk.length&&!secure)return this.walk(c,step(pit,risk[0],490),'zone');
    return this.monsterAction(c,mob,true);
  },
  busyCamp(c){
    return this.site&&this.site.started&&this.campMobs(c,this.site).length>0;
  },
  campMobs(c,site){
    return c.b.mobs.filter(u=>groups[site.name].includes(u.monster)&&dist(site.pos,u)<1150);
  },
  clear(c){
    const {m,now}=c;
    let site=this.site;
    if(!site){
      const first=this.camps.find(s=>!s.visited);
      site=first||best(this.camps,s=>{
        const distance=dist(m,s.pos),wait=s.next-now-distance/335;
        if(wait>9)return Infinity;
        return distance+Math.max(0,wait)*430+Math.max(-60,s.next-now)*5-(s.name==='blue'||s.name==='red'?420:0);
      });
      if(!site)return null;
      this.site=site;site.arrived=null;site.started=false;
    }
    this.destination=site.name;
    const mobs=this.campMobs(c,site);
    if(mobs.length){
      if(dist(m,site.pos)>1160)return this.walk(c,site.pos,'path-camp');
      // A resetting camp can out-heal our attacks indefinitely. Only use
      // visible health; give it time to reset while we path elsewhere.
      const total=mobs.reduce((n,u)=>n+u.hp,0);
      if(!site.started||now-site.arrived>2.5||total<site.low-35){
        site.low=total;site.progress=now;
      }
      if(now-site.progress>7.5){
        site.failed=(site.failed||0)+1;
        site.visited=true;site.next=now+(site.failed>1?240:110);site.started=false;
        this.site=null;
        return this.stop(c,'leave-resetting-camp');
      }
      site.started=true;site.arrived=now;
      const mob=best(mobs,u=>dist(u,m)*.35-u.max_hp+(u===m.attackTarget?-200:0));
      return this.smite(c,mob)||this.monsterAction(c,mob,false);
    }
    if(dist(m,site.pos)>340){site.arrived=null;return this.walk(c,site.pos,'path-camp')}
    site.arrived??=now;
    if(now<site.next+.4||now-site.arrived<.55)return this.stop(c,'check-camp');
    site.visited=true;site.next=now+(site.started?site.respawn:43);
    this.site=null;
    return this.stop(c,'camp-done');
  },
  monsterAction(c,mob,objective){
    const mode=objective?'burn-objective':'clear';
    const cast=this.campSpell?this.campSpell(c,mob,objective,mode):objective&&this.farmSpell(c,mob,true);
    if(cast)return cast;
    return this.hit(c,mob,mode);
  }
};
