// One deterministic player per vacant seat. The decision layer only receives
// visible bodies, its own HUD and static map/content data. It returns one
// coordinate-based player action per decision. All orders execute in Rust.
globalThis.LanePlayer=(()=>{
  const dist=(a,b)=>Math.hypot(a.x-b.x,a.y-b.y);
  const clamp=(n,a,b)=>Math.min(b,Math.max(a,n));
  const hold={op:'Hold'};
  const point=(op,p)=>({op,point:[clamp(p.x,-7425,7425),clamp(p.y,-7425,7425)]});
  const click=p=>point('RightClick',p);
  const back=(p,from,n)=>{
    const scale=n/Math.max(1,dist(p,from));
    return {x:p.x+(p.x-from.x)*scale,y:p.y+(p.y-from.y)*scale}
  };
  function nearest(items,p,score=u=>dist(p,u)){
    let best=null,d=Infinity;
    for(const u of items){
      const n=score(u);
      if(n<d||n===d&&best&&(u.x<best.x||u.x===best.x&&u.y<best.y)){best=u;d=n}
    }
    return best
  }
  const builds={
    Ashe:[1055,3006,6672,3153,3036,3072],Ezreal:[1055,3078,3158,6692,3036,3072],
    Garen:[1054,3006,6631,3071,3053,3075],Darius:[1055,3047,3071,6631,3053,3075],
    MasterYi:[1103,3006,3153,6672,3072,3053],Vi:[1103,3047,6692,3071,3053,3075],
    Ahri:[1056,6655,3020,3089,3135,3157],Lux:[1056,6655,3020,3089,3135,3157],
    Leona:[1054,3047,3190,3068,3075,4401],Morgana:[1056,6653,3158,3190,3157,3089]
  };
  const skills={Ashe:'WQE',Garen:'QEW',Darius:'QWE',MasterYi:'QEW',Vi:'QEW',
    Ahri:'QEW',Lux:'EQW',Morgana:'QWE',Leona:'EQW',Ezreal:'QEW'};

  // A lane's progress is measured along its polyline, not by straight-line
  // distance to the Nexus. Reproject after recalls, deaths and lane changes.
  class Lane {
    constructor(points){
      this.points=points;
      this.s=[0];
      for(let i=1;i<points.length;i++)this.s.push(this.s[i-1]+dist(points[i-1],points[i]));
      this.length=this.s.at(-1)
    }
    at(s){
      if(s>=this.length)return this.points.at(-1);
      const i=this.s.findIndex(n=>n>Math.max(0,s)),a=this.points[i-1],b=this.points[i];
      const f=(Math.max(0,s)-this.s[i-1])/(this.s[i]-this.s[i-1]);
      return {x:a.x+(b.x-a.x)*f,y:a.y+(b.y-a.y)*f}
    }
    project(p){
      let closest=Infinity,progress=0;
      for(let i=1;i<this.points.length;i++){
        const a=this.points[i-1],b=this.points[i],dx=b.x-a.x,dy=b.y-a.y;
        const f=clamp(((p.x-a.x)*dx+(p.y-a.y)*dy)/(dx*dx+dy*dy),0,1);
        const d=(a.x+dx*f-p.x)**2+(a.y+dy*f-p.y)**2;
        if(d<closest){closest=d;progress=this.s[i-1]+f*(this.s[i]-this.s[i-1])}
      }
      return progress
    }
  }

  return class LanePlayer {
    constructor(data,team,role){
      this.team=team;this.role=role;
      this.lane={top:0,mid:1,jungle:1,bot:2,support:2}[role];
      this.data=data;
      this.dt=data.tick_ms/1000;
      if(!(this.dt>0))throw Error('Missing controller clock');
      this.items=new Map(data.items.map(i=>[i.id,i]));
      const blue=team==='Blue',map=data.geometry;
      this.home=map.spawns[blue?0:1];
      this.nexus=map.forts.find(q=>q.team!==team&&q.role==='nexus').pos;
      this.lanes=map.paths.map(ps=>new Lane([this.home,...(blue?ps:ps.slice().reverse()),this.nexus]));
      const prefix=blue?'order-':'chaos-';
      this.route=['blue','gromp','wolves','raptors','red','krugs'].map(key=>
        map.camps.find(c=>c.id===prefix+key).members[0].pos);
      this.camp=0;this.arrived=null;this.lastWard=-Infinity;this.recover=false;
      this.dragon=map.camps.find(c=>c.id==='dragon').members[0].pos;
      this.dragonCheck=this.ticks(5*60);this.raidUntil=0;
      this.nextClear=this.ticks(4*60);
      this.lastDamage=-Infinity;this.previousHP=0;this.evadeUntil=0;this.burstAt=0;
      this.lastShop=0;this.meditateUntil=0
    }
    // Reserve consumed components on a copy just like a normal shop quote.
    ticks(seconds){return Math.ceil(seconds/this.dt)}
    shop(m){
      const plan=builds[m.champion].slice();
      if(this.role==='jungle')plan[0]=1103;
      else if(plan[0]===1103)plan[0]=1055;
      const missing=plan.find(id=>!m.items.includes(id)&&!(id===1103&&m.treats>=35));
      if(!missing)return null;
      const inventory=m.items.slice(),options=[],free=inventory.includes(0);
      const cost=id=>{
        const def=this.items.get(id);
        const before=inventory.filter(Boolean).length;
        let price=def.cost;
        for(const piece of def.recipe){
          const index=inventory.indexOf(piece);
          if(index>=0){inventory[index]=0;price-=this.items.get(piece).cost}
          else price+=cost(piece)-this.items.get(piece).cost
        }
        // A sibling recipe may have reserved a component. Only this subtree's
        // consumed slots can make room for this purchase in a full inventory.
        const consumes=inventory.filter(Boolean).length<before;
        if(m.gold>=price&&(free||consumes))options.push(id);
        return price
      };
      cost(missing);
      return options.length?{op:'Buy',item:options.at(-1)}:null
    }
    move(m,p,op='Move'){
      if(!m.can.locomotion||m.moveGoal&&dist(p,m.moveGoal)<180)return hold;
      return point(op,p)
    }
    attack(m,u){
      if(m.attackTarget===u||!m.can.attack&&!m.can.locomotion)return hold;
      return click(u)
    }
    dodge(m,shots,tick){
      if(tick<this.evadeUntil)return hold;
      if(!m.can.locomotion)return null;
      for(const p of shots){
        const dx=m.x-p.x,dy=m.y-p.y,along=dx*p.dx+dy*p.dy;
        if(along<30||along>p.speed*.46)continue;
        const side=dy*p.dx-dx*p.dy,reach=m.radius+p.radius;
        if(Math.abs(side)>=reach)continue;
        const n=(side<0?-1:1)*Math.min(260,reach+65-Math.abs(side));
        this.evadeUntil=tick+this.ticks(.25);
        return point('Move',{x:m.x-p.dy*n,y:m.y+p.dx*n})
      }
      return null
    }
    cast(m,target,allies,tick){
      const [q,w,e,r]=m.can.cast,d=dist(m,target),hero=target.kind==='Hero';
      const hp=target.hp/target.max_hp,own=m.hp/m.max_hp;
      const skill=(op,travel=0)=>{
        const ticks=target.immobile?0:Math.min(.467,travel)/this.dt;
        return point(op,{x:target.x+ticks*target.moving.x,y:target.y+ticks*target.moving.y})
      };
      switch(m.champion){
        case 'Ashe':
          if(r&&hero&&d>300&&d<1400&&(hp<.65||own<.55))return skill('R',d/1500);
          if(q&&d<680)return point('Q',m);
          if(w&&d<1080)return skill('W',.25+d/2000);
          break;
        case 'Garen':
          if(r&&hero&&d<505&&target.hp<145+100*(m.rank[3]-1)+.25*(target.max_hp-target.hp))return point('R',target);
          if(w&&hero&&d<420&&own<.88)return point('W',m);
          if(q&&!m.empowered&&d<540)return point('Q',m);
          if(e&&!m.spinning&&!m.empowered&&d<315)return point('E',m);
          break;
        case 'Darius':
          if(m.pose==='Q'||!m.can.locomotion)return null;
          if(r&&hero&&d<585&&(hp<.22||target.marked>=4&&hp<.45))return point('R',target);
          if(e&&hero&&d>285&&d<515)return skill('E',.18);
          if(w&&d<275&&!m.can.attack)return point('W',m);
          if(q&&d<450)return point('Q',m);
          break;
        case 'MasterYi':
          if(r&&hero&&d<810)return point('R',m);
          if(q&&d<660)return point('Q',target);
          if(e&&d<275)return point('E',m);
          break;
        case 'Vi':
          if(r&&hero&&d>285&&d<780)return point('R',target);
          if(q&&d>305&&d<710)return skill('Q',.25);
          if(e&&d<280&&!m.can.attack)return point('E',target);
          break;
        case 'Ahri':
          if(e&&hero&&d<930)return skill('E',.25+d/1550);
          if(q&&d<860)return skill('Q',.25+d/1550);
          if(w&&d<545)return point('W',target);
          if(r&&m.can.locomotion&&hero&&hp<.33&&own>.55&&d>540&&d<850)return point('R',target);
          break;
        case 'Lux':
          if(r&&hero&&d<2400&&(target.immobile||hp<.25))return skill('R',.46);
          if(q&&hero&&d<1160)return skill('Q',.25+d/1200);
          if(e&&d<1020){
            this.burstAt=tick+this.ticks(.30+d/1300);
            return skill('E',.25+d/1300)
          }
          if(w&&hero&&own<.62)return point('W',target);
          break;
        case 'Ezreal':
          if(r&&hero&&d<2300&&hp<.23)return skill('R',.46);
          if(w&&hero&&d<1100)return skill('W',.25+d/1700);
          if(q&&d<1120)return skill('Q',.25+d/2000);
          break;
        case 'Leona':
          if(r&&hero&&d<1100&&allies.length)return skill('R',.36);
          if(w&&hero&&d<650)return point('W',m);
          if(e&&m.can.locomotion&&hero&&d>210&&d<820&&allies.length)return skill('E',.28);
          if(q&&d<265)return point('Q',m);
          break;
        case 'Morgana':{
          const help=nearest(allies.filter(u=>u.hp/u.max_hp<.55&&dist(m,u)<750),m);
          if(e&&hero&&(help||own<.62))return point('E',help||m);
          if(r&&hero&&d<540)return point('R',m);
          if(q&&hero&&d<1150)return skill('Q',.25+d/1200);
          if(w&&d<880)return skill('W',.23);
          break
        }
      }
      return null
    }
    jungle(m,units,tick){
      // The pit location is public. Go check it, but only engage visible monsters.
      if(tick>=this.dragonCheck&&m.level>=6&&m.hp>.72*m.max_hp&&m.can.smite){
        this.dragonCheck=tick+this.ticks(90);this.raidUntil=tick+this.ticks(36)
      }
      const raid=tick<this.raidUntil;
      if(!raid&&this.camp>=this.route.length){
        if(tick<this.nextClear||tick>this.ticks(14*60))return null;
        this.camp=0;this.arrived=null;this.nextClear=tick+this.ticks(210)
      }
      const home=raid?this.dragon:this.route[this.camp],near=dist(m,home)<410;
      const mobs=units.filter(u=>u.monster&&u.attackable&&dist(home,u)<760);
      const monster=nearest(mobs,m,u=>-u.max_hp+dist(m,u)*.4);
      if(monster){
        this.arrived=tick;
        const secure=m.treats>=35?1400:m.treats>=15?1000:this.data.jungle.smite_damage;
        if(m.can.smite&&dist(m,monster)<this.data.jungle.smite_range&&monster.hp<=secure&&
           monster.max_hp>650&&!['Chick','Pup','MiniKrug'].includes(monster.monster))
          return point('D',monster);
        return this.cast(m,monster,[],tick)||this.attack(m,monster)
      }
      if(!near){this.arrived=null;return this.move(m,home)}
      this.arrived??=tick;
      if(tick<this.ticks(55)||tick-this.arrived<this.ticks(.5))return hold;
      if(raid){this.raidUntil=0;this.arrived=null;return null}
      this.camp++;this.arrived=null;
      return this.camp<this.route.length?this.move(m,this.route[this.camp]):null
    }
    decide({me:m,tick,units,projectiles}){
      if(m.can.shop){
        this.lastShop=tick;
        const buy=this.shop(m);
        if(buy)return buy
      }
      const order=skills[m.champion];
      for(const slot of 'R'+order){
        const k='QWER'.indexOf(slot);
        if(m.can.learn[k]&&(m.level>3||!m.rank[k]))return {op:'Learn',slot}
      }
      if(m.hp<=0||m.stunned||m.casting||m.dashing||m.recalling||m.windup)return hold;
      if(m.champion==='MasterYi'&&!m.can.locomotion&&!m.can.attack)return hold;
      const pct=m.hp/m.max_hp;
      if(m.hp<this.previousHP)this.lastDamage=tick;
      this.previousHP=m.hp;
      if(m.can.shop&&pct<.88)return hold;
      const friends=units.filter(u=>u.team===this.team&&u.champion&&dist(m,u)>1&&dist(m,u)<1050);
      const enemies=units.filter(u=>u.attackable&&u.champion&&dist(m,u)<1450);
      const enemy=nearest(enemies,m,u=>dist(m,u)+u.hp/u.max_hp*230);
      const threat=enemy?dist(m,enemy):Infinity;
      if(tick<this.meditateUntil&&threat>430)return hold;
      if(m.champion==='MasterYi'&&pct<.48&&m.can.cast[1]&&threat>750&&tick-this.lastDamage>this.ticks(.75)){
        this.meditateUntil=tick+this.ticks(3.5);
        return point('W',m)
      }
      const laneIndex=tick>=this.ticks(14*60)?1:this.lane;
      const lane=this.lanes[laneIndex],s=lane.project(m);
      const retreat=lane.at(s-1250);
      if(m.charging!==null){
        const wait=this.ticks(clamp(((enemy?threat:480)-200)/475*1.25,.233,1.233));
        return m.can.cast[0]&&m.charging>=wait?point('Q',pct<.25?retreat:enemy||this.route[this.camp]||lane.at(s+600)):hold
      }
      if(m.champion==='Lux'&&this.burstAt){
        if(tick>=this.burstAt){
          this.burstAt=0;
          if(m.can.cast[2])return point('E',m)
        }else if(m.can.cast[2])return hold
      }
      if(m.can.heal&&(pct<.33||friends.some(u=>dist(u,m)<650&&u.hp/u.max_hp<.22)))return point('Heal',m);
      if(m.can.locomotion&&enemy){
        const slot=m.items.findIndex((id,i)=>m.itemReady[i]&&(
          id===3157&&pct<.2&&threat<620||
          id===3190&&(pct<.4||friends.some(u=>u.hp/u.max_hp<.42&&dist(m,u)<550))||
          (id===6631||id===3077)&&threat<365));
        if(slot>=0)return {...point('UseItem',enemy),slot}
      }
      if(m.towerFocus||pct<.21&&threat<480){
        if(m.can.flash&&pct<.23)return point('Flash',retreat);
        if(m.can.locomotion&&m.champion==='Ezreal'&&m.can.cast[2])return point('E',retreat);
        if(m.can.locomotion&&m.champion==='Ahri'&&m.can.cast[3])return point('R',retreat);
        return this.move(m,retreat)
      }
      if(pct>.8||m.can.shop)this.recover=false;
      else if(pct<.26||m.gold>2300&&threat>950&&tick-this.lastShop>this.ticks(90)&&this.shop(m))this.recover=true;
      if(this.recover){
        if(m.can.recall&&threat>1000&&tick-this.lastDamage>this.ticks(2.417))return {op:'Recall'};
        return this.move(m,retreat)
      }
      const dodge=this.dodge(m,projectiles,tick);
      if(dodge)return dodge;
      if(this.role==='jungle'&&tick<this.ticks(17*60)&&threat>570){
        const play=this.jungle(m,units,tick);
        if(play)return play
      }
      const minion=u=>this.data.unit_groups[u.kind]==='Minion';
      const wave=units.filter(u=>minion(u)&&u.team===this.team&&u.lane===laneIndex);
      const front=wave.reduce((n,u)=>Math.max(n,lane.project(u)),0);
      const targets=units.filter(u=>u.attackable&&dist(m,u)<1400);
      const tower=nearest(targets.filter(u=>u.kind==='Turret'),m);
      const fortified=p=>tower&&dist(p,tower)<tower.range+tower.radius+130;
      const tanked=tower&&wave.some(u=>dist(u,tower)<tower.range+tower.radius+u.radius);
      if(fortified(m)&&!tanked)return this.move(m,retreat);
      if(threat<750&&enemies.length>friends.length+1&&pct<.72)return this.move(m,retreat);
      const creeps=targets.filter(u=>minion(u)||u.kind==='Summon');
      const reach=u=>m.range+m.radius+u.radius;
      const killable=creeps.filter(u=>dist(m,u)<=reach(u)&&u.hp+u.shield<=m.ad*100/(100+Math.max(0,u.armor)));
      const last=nearest(killable,m,u=>u.hp);
      const carry=friends.some(u=>['Ashe','Ezreal'].includes(u.champion));
      if(last&&m.can.attack&&!(this.role==='support'&&carry))return this.attack(m,last);
      const structure=nearest(targets.filter(u=>this.data.unit_groups[u.kind]==='Structure'),m,
        u=>dist(m,u)-(u.kind==='Nexus'?1500:0));
      if(structure&&(!tower||tanked)&&dist(m,structure)<1150&&
        (structure.kind==='Nexus'||threat>520||fortified(enemy)))return this.attack(m,structure);
      if(enemy&&!fortified(enemy)&&threat<1250){
        const spell=this.cast(m,enemy,friends,tick);
        if(spell)return spell;
        if(threat<=reach(enemy)){
          if(m.range>=450&&m.attackWait>this.ticks(.2)&&threat<reach(enemy)*.77)
            return this.move(m,back(m,enemy,160));
          return this.attack(m,enemy)
        }
        if(threat<550&&(enemy.hp/enemy.max_hp<pct||friends.length))return this.attack(m,enemy)
      }
      const creep=nearest(creeps,m,u=>dist(m,u)+Math.min(300,u.hp*.35));
      if(creep&&(!fortified(creep)||tanked)){
        if(this.role!=='support'||!carry||enemies.length){
          if(m.mana>m.max_mana*.62&&creeps.length>=3&&this.role!=='support'){
            const spell=this.cast(m,creep,friends,tick);
            if(spell)return spell
          }
          return this.attack(m,creep)
        }
      }
      if(m.can.ward&&tick>this.ticks(45)&&tick-this.lastWard>this.ticks(90)&&Math.abs(s-lane.length/2)<1300){
        this.lastWard=tick;
        return point('Ward',back(m,lane.at(s-500),410))
      }
      if(m.champion==='Ashe'&&m.can.cast[2]&&s>lane.length*.38&&tick>this.ticks(75))
        return point('E',lane.at(s+3400));
      // Move with the wave, avoiding a blind walk into a tower between waves.
      const limit=Math.max(lane.length*.44,front-(m.range>400?260:50));
      const goal=lane.at(Math.min(s+1550,limit));
      if(dist(m,goal)<90)return m.moveGoal||m.attackTarget?{op:'Stop'}:hold;
      return this.move(m,goal)
    }
  };
})();
