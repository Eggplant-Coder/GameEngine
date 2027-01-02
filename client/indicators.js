// Reuse ground meshes. All textures use an additive black background.
globalThis.RiftIndicators=class {
  constructor(view){
    this.view=view;
    this.group=new THREE.Group();
    view.scene.add(this.group);
    this.plane=new THREE.PlaneGeometry(1,1);
    this.cones=new Map();
    this.materials={};
    this.used=0
  }
  async load(){
    const T=THREE,loader=new T.TextureLoader();
    await Promise.all(Object.entries(RiftIndicatorTextures).map(async ([name,src])=>{
      const map=await loader.loadAsync(src);
      map.colorSpace=T.SRGBColorSpace;
      if(name==='range'){
        // One quadrant with the origin at the upper left.
        map.wrapS=map.wrapT=T.MirroredRepeatWrapping;
        map.repeat.set(2,2);map.offset.set(-1,0)
      }
      this.view.renderer.initTexture(map);
      this.materials[name]=new T.MeshBasicMaterial({
        map,transparent:true,depthWrite:false,depthTest:false,toneMapped:false,
        blending:T.AdditiveBlending,side:T.DoubleSide,forceSinglePass:true
      })
    }))
  }
  clear(){
    this.minimap=null;
    while(this.used)this.group.children[--this.used].visible=false
  }
  draw(name,origin,angle,offset,width,length,geometry=this.plane){
    const pos=this.used++;
    let mesh=this.group.children[pos];
    if(!mesh){
      mesh=new THREE.Mesh(geometry,this.materials[name]);
      mesh.renderOrder=10000+pos;
      this.group.add(mesh)
    }
    mesh.geometry=geometry;mesh.material=this.materials[name];mesh.visible=true;
    const x=origin.x+offset*Math.cos(angle),y=origin.y+offset*Math.sin(angle);
    mesh.position.set(x,Ridge.grid.heightAt(origin)+8,y);
    mesh.rotation.set(-Math.PI/2,-Math.PI/2-angle,0,'YXZ');
    mesh.scale.set(width,length,1)
  }
  circle(center,radius,name='range'){
    if(radius>0)this.draw(name,center,-Math.PI/2,0,2*radius,2*radius)
  }
  line(origin,angle,length,radius){
    const head=Math.min(2.5*radius,length*.24);
    const body=length-head;
    this.draw('shaft',origin,angle,body/2,2*radius,body);
    this.draw('tip',origin,angle,length-head/2,2*radius,head)
  }
  globalLine(origin,point,angle,def){
    // Global indicators use two independent arrows, never a stretched shaft.
    // The far arrow starts at the cursor, rather than ending there.
    const size=def.arrowSize,width=2*def.line;
    const distance=Math.min(def.length,Math.hypot(point.x-origin.x,point.y-origin.y));
    let tip=origin;
    if(distance>size){
      this.draw('globalBase',origin,angle,size/2,width,size);
      tip={x:origin.x+distance*Math.cos(angle),y:origin.y+distance*Math.sin(angle)}
    }
    this.draw('globalTip',tip,angle,size/2,width,size)
  }
  cone(origin,angle,length,half){
    let geo=this.cones.get(half);
    if(!geo){
      // Remap the original arc in polar coordinates so the rim stays circular.
      geo=new THREE.PlaneGeometry(1,1,48,48);
      const p=geo.attributes.position;
      for(let j=0;j<p.count;j++){
        const x=p.getX(j),y=p.getY(j)+.5;
        const theta=Math.atan2(x,y)*half/Math.atan(.5),r=Math.hypot(x,y)/.98;
        p.setXYZ(j,r*Math.sin(theta),r*Math.cos(theta),0)
      }
      this.cones.set(half,geo)
    }
    this.draw('cone',origin,angle,0,length,length,geo)
  }
  preview(key,skill,rank,a,b,target,aiming,charging){
    // These are visual values from the spell's mClientData. Never substitute
    // them into a Cast order or adjust the actual missile collision profile.
    const def=RiftTargeters[key]??{},frame=this.view.frame;
    const val=k=>{
      const values=skill.stats[k];
      return values?.[Math.min(rank-1,values.length-1)]??0
    };
    const range=def.range??val('range');
    const angle=Math.atan2(b.y-a.y,b.x-a.x);
    if(def.minimap)this.minimap={range:def.minimap,angle,aiming};
    if(range>1&&range<4500&&(!aiming||!def.hideRange))this.circle(a,range);
    if(skill.target==='SelfCast'){
      if(def.radii)this.circle(a,def.radii[0]);
      if(val('inner'))this.circle(a,val('inner'));
      return
    }
    if(!aiming){
      if(def.half)this.circle(a,def.length);
      return
    }
    if(target)this.circle(target.pos,def.radii?.[0]??Math.max(48,target.radius+10),'circle');
    if(skill.target==='Ground'){
      const k=range?Math.min(1,range/Math.max(.001,Math.hypot(a.x-b.x,a.y-b.y))):1;
      const center={x:a.x+(b.x-a.x)*k,y:a.y+(b.y-a.y)*k};
      if(def.radii){
        this.circle(center,def.radii[0],'circle');
        if(def.radii[1])this.circle(center,def.radii[1]);
        if(skill.indicator==='ring'&&val('inner'))this.circle(center,val('inner'))
      }
      return
    }
    if(skill.target!=='Direction')return;
    if(def.global)return this.globalLine(a,b,angle,def);
    const half=(def.half??val('angle')/2)*Math.PI/180;
    let length=def.length||range;
    if(skill.charge&&charging){
      const start=frame.me.charge_start;
      const elapsed=start==null?0:Math.max(0,frame.tick-start)*RiftContent.tick_ms;
      length=range+(length-range)*Math.min(1,elapsed/skill.charge.full_ms)
    }
    if(def.fan){
      const n=val('count'),origin=val('origin'),limit=val('origin_width')/2;
      const dx=Math.cos(angle),dy=Math.sin(angle);
      for(let i=0;i<n;i++){
        const mid=i-(n-1)/2,j=Math.abs(mid)-.5;
        const distance=n%2?Math.abs(mid)*12.5:10+15*Math.min(j,1)+12.5*Math.max(j-1,0);
        const offset=Math.sign(mid)*Math.min(distance,limit);
        const start={x:a.x+dx*origin-dy*offset,y:a.y+dy*origin+dx*offset};
        this.line(start,angle+2*half*mid/(n-1),length,def.line)
      }
    }else if(half)this.cone(a,angle,length,half);
    else if(def.line)this.line(a,angle,length,def.line)
  }
};
