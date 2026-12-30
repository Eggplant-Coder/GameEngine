'use strict';
const {dist,reach,health,step}=require('./shared');

// Relative estimates, not a simulation of damage. Opponents contribute only
// public stats, visible shields and AP on their scoreboard items.
function power(u,ap=0){
  const durability=(u.hp+(u.shield||0))*(1+Math.max(-50,(u.armor+(u.mr??u.armor))*.5)/100);
  const offense=Math.max(1,u.ad*(u.attackSpeed??.7)+ap*.26);
  return Math.sqrt(durability*offense)*(1+.018*(u.level??1));
}

// A conservative straight-line arrival estimate. No query for an unseen enemy,
// path through fog, enemy readiness or hidden player orders.
function supportWeight(u,p){
  if(!u.hp||u.stunned||u.recalling)return 0;
  const d=dist(u,p);
  const gap=Math.max(0,d-u.range-u.radius-(p.radius||0));
  if(!gap)return 1;
  if(u.immobile)return 0;
  const eta=gap/Math.max(u.ms??330,1);
  if(eta>=3)return 0;
  const movingAway=(u.moving?.x||0)*(p.x-u.x)+(u.moving?.y||0)*(p.y-u.y)<-d;
  return (eta<=.5 ? .9 : eta<=1 ? .75 : eta<=2 ? .4 : .4*(3-eta))*(movingAway ? .35 : 1);
}

function evaluate(c,previous=null){
  const {m,b,enemy:u,now}=c;
  if(!u)return null;
  const d=dist(m,u),range=reach(m,u);
  // Evaluate the place we would occupy when striking, including enemies
  // behind the target. A distant ally following us is not already there.
  const at=d<=range?m:{...step(m,u,d-range+15),radius:m.radius};
  const strength=v=>b.power?.get(v)??power(v);
  const ready=m.can.cast.filter(Boolean).length;
  let allyPower=power(m,m.ap)*(1+.035*ready),enemyPower=strength(u);
  let allies=0,enemies=1,highest=u.level??m.level;
  for(const a of b.friends){
    if(a.role===m.role)continue;
    const w=supportWeight(a,u);
    if(w>=.4&&health(a)>.3)allies++;
    allyPower+=strength(a)*w;
  }
  for(const other of b.enemies){
    if(other===u)continue;
    const w=supportWeight(other,at);
    if(w>=.4){
      enemies++;
      highest=Math.max(highest,other.level??m.level);
    }
    enemyPower+=strength(other)*w;
  }
  const ratio=allyPower/Math.max(1,enemyPower);
  const levelGap=highest-m.level;
  const outnumbered=enemies>=allies+3;
  const behind=levelGap>=2&&enemies>allies;
  const underTower=!!b.risky(m,35);
  const towerRisk=underTower||!!b.risky(at,35)||!!b.risky(u,25);
  const target=u.role,prior=previous&&now-previous.now<=.6&&previous.target===target?previous:null;
  const hp=health(m);
  // A retreat can end by opening distance; it does not freeze an entire lane.
  const threshold=prior?.canEngage ? .95 : prior?.shouldRetreat ? 1.3 : 1.25;
  const crowded=outnumbered||behind&&enemies>=2||ratio<.75&&enemies>allies+1;
  const unsafe=crowded||ratio<.65&&behind;
  const shouldRetreat=!!m.towerFocus||d<Math.max(900,u.range+u.radius+m.radius+240)
    &&(unsafe||ratio<.75&&hp<.65||!!prior?.shouldRetreat&&ratio<.95);
  const canEngage=!shouldRetreat&&!unsafe&&!towerRisk&&hp>.42&&ratio>=threshold;
  const canTrade=!shouldRetreat&&!unsafe&&!towerRisk&&ratio>=.95;
  const canPoke=!underTower&&!m.towerFocus&&!shouldRetreat;
  const canCounterAttack=canPoke&&d<=range;
  const reasons=[];
  if(outnumbered)reasons.push('OUTNUMBERED');
  if(behind)reasons.push('LEVEL_DISADVANTAGE');
  if(!allies)reasons.push('NO_BACKUP');
  if(towerRisk)reasons.push('TOWER');
  if(ratio<.75)reasons.push('LOW_POWER');
  return {now,target,allyPower,enemyPower,ratio,allies,enemies,levelGap,underTower,towerRisk,
    unsafe,shouldRetreat,canEngage,canTrade,canPoke,canCounterAttack,reasons};
}

// Evaluate the first part of a movement, not a distant final waypoint.
// Covers pushing, last hits, sticking to a target and moving toward a mission.
function exposes(c,goal){
  if(!c.eval||!c.foes.length)return false;
  const {m,enemy,foes}=c;
  const dest=step(m,goal,Math.min(540,dist(m,goal)));
  // Losing a hypothetical fight at the enemy's location need not stop
  // a safe walk to a nearby teammate at the edge of vision.
  const gap=dist(dest,enemy);
  const danger=Math.max(1100,reach(enemy,m)+400);
  if(c.eval.unsafe&&gap<danger&&gap+25<dist(m,enemy))return true;
  const advancing=foes.filter(e=>dist(dest,e)<950&&dist(dest,e)+40<dist(m,e));
  return advancing.length>=3+c.eval.allies;
}
module.exports={power,supportWeight,evaluate,exposes};
