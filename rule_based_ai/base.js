'use strict';
const {dist,clamp,laneOf}=require('./shared');
const strategies=require('./champions/index');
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

module.exports=class Base {
  constructor(data,team,role){
    this.team=team;this.role=role;
    this.lane=laneOf[role];
    this.data=data;
    this.dt=data.tick_ms/1000;
    if(!(this.dt>0))throw Error('Missing controller clock');
    this.items=new Map(data.items.map(i=>[i.id,i]));
    const blue=team==='Blue',map=data.geometry;
    this.home=map.spawns[blue?0:1];
    this.nexus=map.forts.find(q=>q.team!==team&&q.role==='nexus').pos;
    this.lanes=map.paths.map(ps=>new Lane([this.home,...(blue?ps:ps.slice().reverse()),this.nexus]));
    this.recover=false;this.previousHP=0;
  }
  // Reserve consumed components on a copy just like a normal shop quote.
  ticks(seconds){return Math.ceil(seconds/this.dt)}
  shop(m){
    const plan=(this.strategy||strategies[m.champion]).build.slice();
    if(this.role==='jungle')plan[0]=1103;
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
};
