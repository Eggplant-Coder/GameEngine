'use strict';
const laneOf={top:0,mid:1,jungle:1,bot:2,support:2};
const clamp=(v,a,b)=>Math.min(b,Math.max(a,v));
const dist=(a,b)=>Math.hypot(a.x-b.x,a.y-b.y);
const health=u=>u.hp/u.max_hp;
const reach=(a,b)=>a.range+a.radius+b.radius;
const near=(units,p,r)=>units.filter(u=>dist(u,p)<=r);
const hold=Object.freeze({op:'Hold'});
const point=(op,p)=>({op,point:[clamp(p.x,-7425,7425),clamp(p.y,-7425,7425)]});
function step(a,b,n){
  const k=n/Math.max(1,dist(a,b));
  return {x:a.x+(b.x-a.x)*k,y:a.y+(b.y-a.y)*k};
}
function best(list,score){
  let winner=null,value=Infinity;
  for(const u of list){
    const v=score(u);
    if(v<value){winner=u;value=v}
  }
  return winner;
}
const nearest=(list,p)=>best(list,u=>dist(u,p));
const predict=(u,time,dt)=>{
  const k=u.immobile?0:Math.min(.62,time)/dt;
  return {x:u.x+u.moving.x*k,y:u.y+u.moving.y*k};
};
// Contact count matters. Lux Q passes one body, Morgana Q stops at the first.
function blocked(me,target,aim,units,radius,contacts){
  const dx=aim.x-me.x,dy=aim.y-me.y,len2=dx*dx+dy*dy;
  if(!len2)return false;
  let count=0;
  for(const u of units){
    if(!u.attackable||u===target||!['Hero','Melee','Caster','Siege','Super','Summon','Monster'].includes(u.kind))continue;
    const x=u.x-me.x,y=u.y-me.y,k=(x*dx+y*dy)/len2;
    if(k>=0&&k<1&&(x-k*dx)**2+(y-k*dy)**2<=(radius+u.radius)**2&&++count>=contacts)return true;
  }
  return false;
}
// One stream per seat per game. Only sample on a plan change, never while
// re-evaluating the same movement order. No real time or Math.random().
function rng(seed,team,role){
  let x=(seed^(team==='Blue'?0xb5297a4d:0x68e31da4)^Math.imul(PlayerSeats.roles.indexOf(role)+1,0x1b56c4e9))>>>0;
  return ()=>{
    let t=x=(x+0x6d2b79f5)>>>0;
    t=Math.imul(t^(t>>>15),t|1);
    t^=t+Math.imul(t^(t>>>7),t|61);
    return ((t^(t>>>14))>>>0)/4294967296;
  };
}
const drakes=['Infernal','Mountain','Cloud','Ocean','Hextech','Chemtech','Elder'];
const epic=u=>drakes.includes(u.monster)||['Grub','Herald','Baron'].includes(u.monster);
// The following estimates only rank candidates. Resolution belongs to Rust.
const ranked=(values,rank)=>values[Math.max(0,Math.min(rank-1,values.length-1))];
const damageAmount=spell=>spell.effects.flatMap(e=>e.basic_effects).find(op=>op.Damage).Damage.amount;
const magicDamage=(base,u)=>base*100/(100+Math.max(0,u.mr||0));
module.exports={ranked,damageAmount,magicDamage,laneOf,clamp,dist,health,reach,near,hold,point,step,best,nearest,predict,blocked,rng,drakes,epic};
