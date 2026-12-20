// Optional inspection of the rendered frame. All geometry is in CSS pixels,
// just like the pointer and View.hit. Never send anything to the simulation.
const RiftSelection=(()=>{
 const tau=2*Math.PI;
 const minion=r=>RiftContent.unit_groups[r.u.kind]==='Minion';

 function outline(view,r){
   const points=[];
   if(!r.pick){
     const center=view.pickCenter(r);
     for(let i=0;i<96;i++){
       const t=i*tau/96;
       points.push({x:center.x+r.r*Math.cos(t),y:center.y+Math.max(r.h*.62,r.r)*Math.sin(t)})
     }
     return points
   }
   // Silhouette of the finite upright cylinder. The two tangent generators
   // join the near arc of the base to the far arc of the top.
   const radius=r.pick.selection_radius,eye=view.camera.position;
   const dx=eye.x-r.x,dz=eye.z-r.y,d=Math.hypot(dx,dz);
   const angle=Math.atan2(dz,dx),half=d>radius?Math.acos(radius/d):0;
   function arc(height,from,length){
     const steps=Math.ceil(length*96/tau);
     for(let i=0;i<=steps;i++){
       const a=from+length*i/steps;
       points.push(view.project(r.x+radius*Math.cos(a),r.y+radius*Math.sin(a),height))
     }
   }
   if(half>0)arc(r.base,angle-half,2*half);
   arc(r.base+r.pickHeight,angle+half,tau-2*half);
   return points
 }

 // Inside the rival silhouette, exclude just the portion nearer its center.
 // This also works when a larger circle contains a smaller one.
 function rivalRegion(points,center,rival){
   const dx=rival.x-center.x,dy=rival.y-center.y;
   const midX=(center.x+rival.x)/2,midY=(center.y+rival.y)/2;
   const side=p=>(p.x-midX)*dx+(p.y-midY)*dy;
   const out=[];
   let a=points.at(-1),da=side(a);
   for(const b of points){
     const db=side(b);
     if((da>=0)!==(db>=0)){
       const t=da/(da-db);
       out.push({x:a.x+t*(b.x-a.x),y:a.y+t*(b.y-a.y)})
     }
     if(db>=0)out.push(b);
     a=b;da=db
   }
   return out
 }

 function polygon(c,points){
   c.moveTo(points[0].x,points[0].y);
   for(let i=1;i<points.length;i++)c.lineTo(points[i].x,points[i].y);
   c.closePath()
 }
 function draw(view,target){
   const c=view.ctx,records=view.records;
   const selected=target&&records.find(r=>r.u===target);
   const shapes=new Map();
   const shape=r=>{
     if(!shapes.has(r))shapes.set(r,outline(view,r));
     return shapes.get(r)
   };
   c.save();
   for(const r of records){
     if(!minion(r))continue;
     const ally=r.u.team===view.team;
     c.beginPath();polygon(c,shape(r));
     c.setLineDash(ally?[5,4]:[]);
     c.lineWidth=ally&&r.u===view.hover?2.5:1.5;
     c.strokeStyle=ally?'#71e1ffcc':'#ff9982ed';
     c.stroke()
   }
   c.setLineDash([]);
   if(selected){
     const center=view.pickCenter(selected);
     c.save();
     c.beginPath();polygon(c,shape(selected));c.clip();
     for(const r of records){
       if(r===selected||!r.u.attackable||!r.u.hp)continue;
       const rival=view.pickCenter(r);
       // The winner of an exact center tie is constant throughout the overlap.
       if(rival.x===center.x&&rival.y===center.y&&target.id.slot<r.u.id.slot)continue;
       const cut=rivalRegion(shape(r),center,rival);
       if(cut.length<3)continue;
       c.beginPath();c.rect(0,0,view.w,view.h);polygon(c,cut);c.clip('evenodd')
     }
     c.fillStyle='#ffda644f';c.fillRect(0,0,view.w,view.h);
     c.restore();
     c.translate(center.x,center.y);c.rotate(Math.PI/4);
     c.strokeStyle='#291e06';c.lineWidth=2;c.fillStyle='#ffda64';
     c.fillRect(-4,-4,8,8);c.strokeRect(-4,-4,8,8)
   }
   c.restore()
 }
 return {draw,outline}
})();
