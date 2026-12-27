const fs=require('fs'),vm=require('vm'),assert=require('node:assert/strict');
// Overlapping pick volumes must skip unit kinds excluded by the selected skill.
require('../play/data.js');
require('../play/three.js');
const View=vm.runInNewContext(fs.readFileSync('client/view.js','utf8')+'\nRiftView',{THREE,RiftContent});
const debug=vm.runInNewContext(fs.readFileSync('client/selection.js','utf8')+'\nRiftSelection',{RiftContent});
assert.notEqual(View.entityKey({slot:42,generation:1}),View.entityKey({slot:42,generation:2}));
const skills=RiftContent.abilities.flatMap(k=>k.spells);
const make=(kind,team,x)=>({u:{hp:500,kind,team,attackable:team!=='Blue'},p:{x,y:135},r:25,h:100});
const nm=make('Melee','Red',100),hero=make('Hero','Red',111),own=make('Hero','Blue',112),ally=make('Melee','Blue',101),monster=make('Monster','Neutral',100);
const hit=(records,skill,mode='enemy')=>View.prototype.hit.call({team:'Blue',records},100,100,mode,skill?skills.find(s=>s.name===skill).target_kinds:null);
for(const s of ['Demacian Justice','Noxian Guillotine','Cease and Desist']){
 assert.equal(hit([nm,hero],s),hero.u);
 assert.equal(hit([nm],s),null);
}
assert.equal(hit([nm,hero],'Alpha Strike'),nm.u);
assert.equal(hit([monster],'Alpha Strike'),monster.u);
assert.equal(hit([ally,own,hero],'Black Shield','ally'),own.u);
assert.equal(hit([ally,hero],'Black Shield','ally'),null);
const shield=skills.find(s=>s.name==='Black Shield');
const tolerance=shield.stats.forgiveness_radius[0];
assert.equal(tolerance,175);
const nearAlly=(records,r)=>View.prototype.forgivenAlly.call(
  {team:'Blue',records},{x:100,y:100},shield.target_kinds,r);
const atEdge={...own,x:275,y:100};
const nearer={...make('Hero','Blue',103),x:170,y:100};
assert.equal(nearAlly([atEdge],tolerance),own.u);
assert.equal(nearAlly([{...atEdge,x:276}],tolerance),null);
assert.equal(nearAlly([atEdge],undefined),null);
assert.equal(nearAlly([atEdge,{...hero,x:101,y:100},{...ally,x:102,y:100},nearer],tolerance),nearer.u);
assert.equal(hit([nm,hero]),nm.u);
const allowed=(kind,kinds)=>!!View.prototype.hit.call({team:'Blue',records:[make(kind,'Red',100)]},100,100,'enemy',kinds);
for(const k of ['Melee','Caster','Siege','Super']){
 assert.equal(allowed(k,['Minion']),true);
 assert.equal(allowed(k,['Siege']),k==='Siege');
 assert.equal(allowed(k,['Structure']),false);
}
for(const k of ['Turret','Inhibitor','Nexus']){
 assert.equal(allowed(k,['Structure']),true);
 assert.equal(allowed(k,['Minion']),false);
}
for(const k of ['Ward','Hero','Summon','Monster'])assert.equal(allowed(k,['Minion','Structure']),false);

// Use the same Three camera and projection as the player, without a WebGL context.
const v=Object.assign(Object.create(View.prototype),{
 team:'Blue',ray:new THREE.Raycaster(),ndc:new THREE.Vector2(),vec:new THREE.Vector3(),
 clipMatrix:new THREE.Matrix4(),frustum:new THREE.Frustum()
});
const rec=(kind,slot,x,y,base,champion=null,team='Red',radius=48)=>{
 const u={id:{slot,generation:1},kind,team,attackable:team==='Red',hp:1,champion,radius};
 return v.record(u,x,y,base,v.project(x,y,base));
};
const at=(p,mode='enemy',kinds=null)=>v.hit(p.x,p.y,mode,kinds);
const mid=r=>v.project(r.x,r.y,r.base+r.pickHeight/2);
const dimensions=[
 ...['Melee','Caster','Siege','Super','Turret'].map(kind=>{
   const entry=RiftContent.selection.units[kind];
   return [kind,entry.selection_radius,entry.red_selection_height??entry.selection_height];
 }),
 ...RiftContent.champions.map(c=>['Hero',c.selection_radius,RiftContent.selection.champion_heights[c.key],c.key])
];
for(const [width,height,base] of [[1280,720,-70],[1920,1080,0],[2560,1440,0],[3840,2160,97]]){
 v.w=width;v.h=height;v.camera=new THREE.PerspectiveCamera(40,width/height,15,12000);
 v.cam(0,0);
 for(const [kind,radius,tall,champion] of dimensions){
   assert.ok(radius>0&&tall>0);
   // Intentionally use a tiny combat radius and a seat unrelated to the champion.
   const r=rec(kind,77,0,0,base,champion,'Red',1);
   v.records=[r];
   assert.equal(r.pick.selection_radius,radius);
   assert.equal(r.pickHeight,tall);
   assert.equal(r.r,Math.max(10,Math.abs(v.project(26,0,base).x-r.p.x)));
   assert.equal(at(mid(r)),r.u);
   assert.equal(at(v.project(radius-1,0,base+tall/2)),r.u);
   assert.equal(at(v.project(-radius-10,0,base+tall/2)),null);
   assert.equal(at(v.project(0,0,base+tall)),r.u);
   assert.equal(at(v.project(0,0,base+tall+3*radius)),null);
 }
 // Check the silhouette against real cursor rays. Every edge, including
 // the cylinder sides, should be within half a CSS pixel of the hit test.
 for(const [x,y] of [[0,0],[-720,350],[570,-540]]){
   const r=rec('Melee',45,x,y,base);
   v.records=[r];
   const center=mid(r),points=debug.outline(v,r);
   for(let i=0;i<points.length;i++){
     const a=points[i],b=points[(i+1)%points.length];
     const dx=(a.x+b.x)/2-center.x,dy=(a.y+b.y)/2-center.y,d=Math.hypot(dx,dy);
     const shift=n=>({x:center.x+dx*(1+n/d),y:center.y+dy*(1+n/d)});
     assert.equal(at(shift(-.5)),r.u);
     assert.equal(at(shift(.5)),null)
   }
 }
 const m=rec('Melee',48,305,180,base),tower=rec('Turret',22,370,180,base,null,'Red',88.4);
 const c=rec('Hero',19,275,175,base,'Darius','Red',65);
 const blue=rec('Melee',44,305,180,base,null,'Blue');
 assert.equal(blue.pickHeight,RiftContent.selection.units.Melee.selection_height);
 for(const list of [[m,tower,c,blue],[blue,c,tower,m]]){
   v.records=list;
   assert.equal(at(mid(m)),m.u);
   assert.equal(at(mid(c)),c.u);
   assert.equal(at(mid(tower)),tower.u);
   assert.equal(at(mid(m),'enemy',['Hero']),c.u);
   assert.equal(at(mid(m),'ally'),blue.u);
   assert.equal(at(mid(m),'enemy',['Monster']),null);
 }
 const other=rec('Melee',49,305,180,base);
 for(const list of [[m,other],[other,m]]){v.records=list;assert.equal(at(mid(m)),m.u)}
 m.u.hp=0;other.u.attackable=false;
 assert.equal(at(mid(m)),null);
 assert.equal(at(mid(m),'any'),other.u);
}
console.log('Target filters, cylinder projection and debug outlines passed at 720p, 1080p, 1440p and 2160p');
