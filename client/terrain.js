// Map logic lives outside the renderer. Same imported source grid in Node and in the browser.
const Ridge=(()=>{
 'use strict';
 const {data,NavGrid}=typeof module!=='undefined'?require('./assets/maps/scene/nav.js'):RiftSource;
 const {layout,meta}=data;
 const raw=typeof Buffer!=='undefined'?Uint8Array.from(Buffer.from(data.nav,'base64')):
  Uint8Array.from(atob(data.nav),c=>c.charCodeAt(0));
 const grid=new NavGrid(meta,raw.buffer);
 const half=layout.half,extent=half*Math.SQRT2,rail=extent;
 // Local lane coordinates have X along the diagonal. Rotation is orthonormal, distances stay 1:1.
 const local=({x,y})=>({x:(x-y)*Math.SQRT1_2,y:(x+y)*Math.SQRT1_2});
 const source=({x,y})=>({x:(x+y)*Math.SQRT1_2,y:(y-x)*Math.SQRT1_2});
 const height=(x,y)=>grid.heightAt(source({x,y}));
 const side=s=>s===1?'red':'blue';
 const spawns=['blue','red'].map(t=>local(grid.reachable(layout.spawns[t],35,t)));
 const home=(spawns[1].x-spawns[0].x)/2;
 const lanes=[-1,0,1],keys=['top','mid','bot'];
 const paths=keys.map(key=>layout.lanes.find(p=>p.name===key).points.map(local));
 const structures=[...layout.turrets,...layout.structures].map((v,index)=>{
  const role=v.structure.role;
  return {...local(v.point),team:Number(v.team==='red'),index,role,model:v.kind||'turret',
   lane:v.structure.lane==null?null:keys.indexOf(v.structure.lane)-1,
   tier:['outer-turret','inner-turret','inhibitor-turret','inhibitor','nexus-turret','nexus'].indexOf(role),
   base:role==='nexus',transform:v.transform,stats:v.stats}
 });
 const camps=data.camps.map(c=>({...local(grid.reachable(c,32)),name:c.name,rank:c.rank}));
 const distance=(a,b)=>Math.hypot(a.x-b.x,a.y-b.y);
 function constrain(p,radius=35,team=0){
  const q=source(p),t=side(team);
  if(!grid.walkable(q,radius,t))Object.assign(p,local(grid.reachable(q,radius,t)));
  return p
 }
 function clear(a,b,r=35,s=0){return grid.lineWalkable(source(a),source(b),r,side(s))}
 function path(a,b,r=35,s=0){return grid.findPath(source(a),source(b),r,side(s)).map(local)}
 function steer(u,p){
  const r=u.type==='hero'?35:32;
  if(clear(u,p,r,u.team)){u.path=null;return p}
  if(!u.path?.length||distance(p,u.goal)>60||!clear(u,u.path[0],r,u.team)){
   u.goal={x:p.x,y:p.y};u.path=path(u,p,r,u.team)
  }
  while(u.path.length>1&&clear(u,u.path[1],r,u.team))u.path.shift();
  return u.path[0]||u
 }
 function laneAdvance(u){
  const dir=u.team?-1:1,route=paths[u.lane+1];
  while(route[u.way]&&(distance(u,route[u.way])<120||dir*(u.x-route[u.way].x)>75))u.way+=dir;
  if(route[u.way])return route[u.way];
  return structures.find(q=>q.base&&q.team!==u.team)
 }
 function protectedFort(g,b){
  if(!g.map||b.type!=='tower'||!b.tier)return false;
  if(b.base)return g.forts.some(f=>f.team===b.team&&f.tier===4&&f.hp>0);
  if(b.tier===4)return g.forts.every(f=>f.team!==b.team||f.tier!==3||f.hp>0);
  return g.forts.some(f=>f.team===b.team&&f.lane===b.lane&&f.tier===b.tier-1&&f.hp>0)
 }
 function strength(g,s){return g.forts.reduce((v,b)=>v+(b.team===s?b.hp/b.max:0),0)}
 const mid=structures.find(f=>!f.team&&f.lane===0&&!f.tier);
 return {layout,grid,half,extent,rail,home,spawns,tower:Math.abs(mid.x),lanes,paths,structures,camps,
  local,source,height,clear,path,constrain,steer,laneAdvance,protectedFort,strength}
})();
if(typeof module!=='undefined')module.exports=Ridge;