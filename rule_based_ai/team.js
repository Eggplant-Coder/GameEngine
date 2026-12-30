'use strict';
const {laneOf,dist,health,near,best,nearest,epic}=require('./shared');
// Per match and per side. The board sees only the same public bodies given
// to each player. It never receives a World, unit handle or opposing HUD.
const {power}=require('./evaluation');
module.exports=class TeamPlan{
  constructor(data,side,seed){
    this.side=side;this.seed=seed;this.data=data;
    this.itemAP=new Map(data.items.map(it=>[it.id,it.stats?.ap||0]));
    this.power=new Map();
    const camp=name=>data.geometry.camps.find(c=>c.id===name).members[0].pos;
    this.pit={dragon:camp('dragon'),north:camp('baron')};
    const monsters=data.jungle.monsters;
    this.monster=Object.fromEntries(monsters.map(m=>[m.kind,m]));
    this.next={dragon:this.monster.Infernal.initial,north:this.monster.Grub.initial};
    this.lastSeen={};this.call=null;this.nextPush=0;this.push=1;
    this.retry={dragon:0,north:0};this.serial=0;
    this.track=[];this.last=-1;this.smitedAt=-1e4;
    this.forts=data.geometry.forts.filter(f=>f.team!==side&&f.role.includes('turret')).map(f=>({...f.pos,lane:f.lane,range:750,radius:88.4,alive:true}));
  }
  observe(tick,units,lanes){
    if(this.last===tick)return;
    const dt=this.data.tick_ms/1000,now=tick*dt;
    this.elapsed=(tick-this.last)*dt;this.last=tick;this.now=now;
    this.friends=[];this.enemies=[];this.mobs=[];this.structures=[];this.ourStructures=[];
    this.power.clear();
    this.wave=[[],[],[]];this.foes=[[],[],[]];this.byRole={};
    for(const u of units){
      const ally=u.team===this.side;
      if(u.champion){
        const ap=(u.items??[]).reduce((sum,key)=>sum+(this.itemAP.get(key)||0),0);
        this.power.set(u,power(u,ap));
        if(ally){this.friends.push(u);this.byRole[u.role]=u}
        else if(u.attackable)this.enemies.push(u);
      }else if(this.data.unit_groups[u.kind]==='Minion'){
        if(ally)this.wave[u.lane].push(u);
        else if(u.attackable)this.foes[u.lane].push(u);
      }else if(this.data.unit_groups[u.kind]==='Structure'){
        if(ally)this.ourStructures.push(u);
        else this.structures.push(u);
      }else if(u.monster&&u.attackable)this.mobs.push(u);
    }
    for(const f of this.forts){
      if(!f.alive)continue;
      const tower=this.structures.find(u=>u.kind==='Turret'&&dist(u,f)<30);
      if(tower){f.range=tower.range;f.radius=tower.radius}
      else if(this.friends.some(u=>dist(u,f)<760)||this.wave.some(w=>w.some(u=>dist(u,f)<490)))f.alive=false;
    }
    this.towers=this.forts.filter(f=>f.alive);
    this.minions=this.wave.flat();this.creeps=this.foes.flat();
    this.front=this.wave.map((group,l)=>group.reduce((x,u)=>Math.max(x,lanes[l].project(u)),0));
    this.pressure=lanes.map((lane,l)=>this.front[l]-lane.length*.5);
    this.trackHp();
    this.rotations(now,lanes);
    this.objectives(now);
  }
  trackHp(){
    // No persistent IDs in the policy. Match nearby creeps in successive
    // public observations and estimate recent incoming damage.
    const prev=this.track, next=[],used=new Set();
    this.loss=new Map();
    for(const u of this.creeps){
      const old=best(prev,r=>{
        if(used.has(r)||r.body.kind!==u.kind||r.body.lane!==u.lane||r.body.hp+5<u.hp)return Infinity;
        const d=dist(u,r.body);
        return d<=95?d+(r.body.hp-u.hp)*.035:Infinity;
      });
      let dps=0;
      if(old&&this.elapsed<=.4){
        used.add(old);
        const loss=Math.max(0,old.body.hp-u.hp);
        dps=old.dps*Math.exp(-this.elapsed/.72)+Math.min(loss,85)/.72;
      }
      next.push({body:u,dps});this.loss.set(u,dps);
    }
    this.track=next;
  }
  risky(p,margin=0){
    return this.towers.find(t=>dist(p,t)<t.range+t.radius+(p.radius??65)+margin);
  }
  cover(t){
    return this.minions.filter(u=>dist(t,u)<t.range+t.radius+u.radius-8);
  }
  // Read the previous decision's replies to avoid same-tick seat bias.
  reply(call,role,message){
    if(this.call===call&&call.invited.includes(role))call.inbox[role]=message;
  }
  review(call,now){
    Object.assign(call.replies,call.inbox);
    call.inbox={};
    const helpers=[],arrived=[];
    for(const [role,u] of Object.entries(this.byRole)){
      if(role==='jungle'||health(u)<.31)continue;
      const d=dist(u,call.pit),answer=call.replies[role];
      if(d<1200)arrived.push(role);
      if(!answer||answer.plan==='stay'||now-answer.sent>3.5)continue;
      const eta=Math.max(0,d-920)/Math.max(260,answer.speed)+Math.max(0,answer.leave-now);
      helpers.push({role,eta});
    }
    call.promised=helpers;
    call.arrived=arrived;
    call.eta=helpers.length?Math.min(...helpers.map(u=>u.eta)):Infinity;
  }
  objectives(now){
    const jg=this.byRole.jungle;
    for(const key of ['dragon','north']){
      const pit=this.pit[key],current=this.mobs.filter(u=>epic(u)&&dist(pit,u)<1600);
      if(current.length){
        const u=current[0];
        this.lastSeen[key]={time:now,kind:u.monster,hp:health(u)};
        if(now+60<this.next[key])this.next[key]=now;
      }else if(this.lastSeen[key]&&this.friends.some(u=>dist(pit,u)<590)){
        const last=this.lastSeen[key];
        if(now-last.time>.65){
          this.next[key]=key==='dragon'?now+this.monster[last.kind].respawn:
            last.kind==='Grub'?this.monster.Herald.initial:last.kind==='Herald'?this.monster.Baron.initial:now+this.monster.Baron.respawn;
          delete this.lastSeen[key];
          if(this.call?.key===key)this.call=null;
        }
      }
    }
    if(this.call){
      const {key,pit,until,started}=this.call;
      this.review(this.call,now);
      const allied=near(this.friends,pit,1900),enemy=near(this.enemies,pit,1700);
      const noHelp=now-started>3.5&&!this.call.promised.length&&!this.call.arrived.length;
      const finishing=this.lastSeen[key]?.hp<.26&&jg&&dist(jg,pit)<1000;
      const lost=!jg||health(jg)<.2||now>=until||!finishing&&(
        noHelp||enemy.length>allied.length+1&&now>started+7);
      const empty=now>this.next[key]+2&&allied.some(u=>dist(u,pit)<370)&&!this.lastSeen[key];
      if(lost||empty){
        this.retry[key]=now+(empty?65:noHelp?32:37);this.call=null;
      }
    }
    if(this.call||!jg||health(jg)<.56||this.defend||this.crisis||this.closing||now-this.smitedAt<6)return;
    for(const key of ['dragon','north']){
      const pit=this.pit[key],spawn=this.next[key];
      if(now<this.retry[key]||now<spawn-16||dist(jg,pit)>7050)continue;
      if(this.breach!==null&&this.pressure[this.breach]<350&&
         !this.mobs.some(u=>epic(u)&&dist(u,pit)<1200&&health(u)<.5))continue;
      const baron=key==='north'&&now>=this.monster.Baron.initial-18;
      const eligible=key==='dragon'?['mid','support','bot']:baron?['top','mid','support','bot']:['top','mid'];
      const callers=eligible.filter(role=>{
        const u=this.byRole[role];
        if(!u||health(u)<.44||dist(u,pit)>7200)return false;
        const lane=laneOf[role];
        const siege=this.foes[lane].some(m=>this.ourStructures.some(f=>f.kind==='Turret'&&dist(m,f)<880));
        if(role==='bot'&&health(u)<.75&&this.foes[lane].length>=3)return false;
        return !siege||role==='support';
      });
      const enemy=near(this.enemies,pit,2050);
      const seen=this.lastSeen[key];
      const stolenWindow=seen&&seen.hp<.9&&dist(pit,jg)<2400;
      if(callers.length<(baron?3:1)&&!stolenWindow||enemy.length>callers.length+1)continue;
      this.call={id:++this.serial,key,pit,invited:callers,started:now,spawn,
        inbox:{},replies:{},promised:[],arrived:[],eta:Infinity,baron,
        until:Math.max(spawn,now)+(baron?68:52)};
      return;
    }
  }
  // With an exposed Nexus turret, send a nearby straggler to intercept
  // the wave. Keep the assignment briefly across vision gaps rather than
  // marching back to the opposite side every time a minion disappears.
  intercept(now,base){
    this.breach=null;
    if(!base||now<660||this.ourStructures.filter(t=>t.kind==='Turret'&&t.lane===null).length>=2){
      this.guard=null;return;
    }
    const open=[0,1,2].filter(l=>!this.ourStructures.some(u=>u.kind==='Inhibitor'&&u.lane===l));
    if(open.length)this.breach=best(open,l=>this.pressure[l]-(l===1?400:0));
    const nearBase=u=>dist(u,base);
    const vulnerable=open.flatMap(l=>this.foes[l].filter(u=>nearBase(u)<5700));
    if(this.guard&&(now>this.guard.until||!this.byRole[this.guard.role]))this.guard=null;
    if(!vulnerable.length)return;
    const target=best(vulnerable,nearBase);
    if(vulnerable.length<3&&target.kind!=='Super'&&nearBase(target)>3400)return;
    const candidates=this.friends.filter(u=>nearBase(u)<6100&&health(u)>.36);
    const helper=best(candidates,u=>nearBase(u)+dist(u,target)*.45+
      (u.role==='support'?1850:0)-(this.guard?.role===u.role?3000:0));
    if(!helper)return;
    this.guard={role:helper.role,lane:target.lane,point:{x:target.x,y:target.y},until:now+10};
  }
  rotations(now,lanes){
    const base=this.ourStructures.find(u=>u.kind==='Nexus');
    this.intercept(now,base);
    const threats=base?[...this.enemies,...this.creeps].filter(u=>dist(u,base)<2100):[];
    this.defend=threats.length&&base?nearest(threats,base):null;
    const invaders=base?near(this.enemies,base,3250):[];
    const exposed=base&&this.ourStructures.filter(t=>t.kind==='Turret'&&t.lane===null).length<2;
    // A big wave plus a visible enemy group can cross an open lane in
    // less time than it takes to finish a second objective and recall.
    if(base&&now>=660){
      // Even two surviving Nexus turrets can fall in the same push.
      for(const l of [0,1,2]){
        if(this.ourStructures.some(u=>u.kind==='Inhibitor'&&u.lane===l))continue;
        const wave=near(this.foes[l],base,7350);
        if(wave.length<4)continue;
        const escort=this.enemies.filter(u=>dist(u,base)<7900&&wave.some(v=>dist(u,v)<1750));
        if(escort.length>=3){
          this.alarm={lane:l,count:escort.length,until:now+12};
          break;
        }
      }
    }
    if(this.alarm&&(this.alarm.until<=now||
      this.ourStructures.some(t=>t.kind==='Inhibitor'&&t.lane===this.alarm.lane)))this.alarm=null;
    this.crisis=Boolean(this.alarm||exposed&&invaders.length>=2||base&&threats.some(t=>dist(base,t)<1420)&&
      (threats.some(t=>t.champion)||threats.length>=4));
    if(this.crisis){
      if(invaders.length)this.defend=nearest(invaders,base);
      const count=Math.max(invaders.length,this.alarm?.count||0);
      const atHome=near(this.friends,base,3650).length;
      if(now>=(this.recallAfter||0)&&atHome<count){
        // Stagger the reinforcements and give them time to finish recall.
        // Committed attackers already hitting the Nexus keep their orders.
        const options=this.friends.filter(u=>dist(base,u)>6200&&health(u)>.42&&
          !this.structures.some(f=>f.kind==='Nexus'&&f.attackable&&dist(f,u)<1120));
        const rank={mid:0,bot:1,jungle:2,support:3,top:4};
        options.sort((a,b)=>rank[a.role]-rank[b.role]);
        this.reinforcements=options.slice(0,Math.min(2,count-atHome)).map(u=>u.role);
        this.recallAfter=now+21;this.recallUntil=now+12;
      }
    }
    const enemyBase=this.data.geometry.forts.find(t=>t.role==='nexus'&&t.team!==this.side).pos;
    this.closing=now>600&&this.minions.some(u=>dist(u,enemyBase)<2200)&&
      this.friends.some(u=>dist(u,enemyBase)<2200);
    if((this.closing||this.crisis)&&this.call){this.retry[this.call.key]=now+25;this.call=null}
    if(now<this.nextPush)return;
    this.nextPush=now+36;
    const score=l=>{
      const forts=this.towers.filter(t=>t.lane===l);
      const progress=this.front[l]/lanes[l].length;
      const closest=best(forts,t=>lanes[l].project(t));
      const wave=closest&&this.cover(closest).length;
      return (l===1?530:0)+progress*2350-forts.length*600+Math.min(wave||0,3)*145;
    };
    this.push=best([0,1,2],l=>-score(l));
  }
  opportunity(m,lanes,range,includeMid){
    const choices=[];
    for(const u of this.enemies){
      const d=dist(m,u);
      if(d>range||this.risky(u,60))continue;
      // Mid can cover a nearby jungle fight without committing to a
      // cross-map walk. Require visible allies in actual contact range.
      if(!includeMid&&d>1300&&d<4900&&dist(u,lanes[1].at(lanes[1].project(u)))>900){
        const jg=this.byRole.jungle;
        if(jg&&health(jg)>.24&&dist(jg,u)<950&&near(this.enemies,u,1200).length<=2){
          const lane=dist(u,this.pit.north)<dist(u,this.pit.dragon)?0:2;
          choices.push({lane,targetRole:u.role,champion:u.champion,point:{x:u.x,y:u.y},score:2400-d*.25,river:true});
        }
      }
      for(const l of includeMid?[0,1,2]:[0,2]){
        const lane=lanes[l],s=lane.project(u);
        if(dist(lane.at(s),u)>1350||s>lane.length*.585)continue;
        const helpers=near(this.friends,u,1700).filter(a=>a.role!==m.role&&health(a)>.26);
        if(!helpers.length||near(this.enemies,u,1400).length>helpers.length+1)continue;
        const exposed=lane.length*.5-s;
        if(exposed< -600&&health(u)>.6)continue;
        const score=exposed*.45+(1-health(u))*1920+helpers.length*330-d*.21+
          (u.immobile?320:0)+(helpers.some(a=>dist(a,u)<700)?210:0);
        choices.push({lane:l,targetRole:u.role,champion:u.champion,point:lane.at(s+330),score});
      }
    }
    return best(choices,c=>-c.score);
  }
};
