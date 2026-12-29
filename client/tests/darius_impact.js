// A separate real cast on a surviving Garen. Test camera only. Capture
// the WebGL layer before the HUD is composited by the browser.
async () => {
  const v=RiftTest.view,ms=RiftContent.tick_ms;
  const w=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm),c=>c.charCodeAt(0)));
  const check=(ok,msg)=>{if(!ok)throw Error(msg)};
  const A={x:-214,y:138},B={x:-424,y:367};
  const level=(seat,action)=>w.check({op:'practice',route:w.route,seat,action});
  w.start(7923,null,{practice:true,map:'Rift'});
  for(let i=1;i<6;i++)level(6,'LevelUp');
  for(let i=1;i<10;i++)level(1,'LevelUp');
  level(6,{Teleport:A});level(1,{Teleport:B});
  w.submit(6,{Learn:'R'});w.run(3);
  const source=w.delta(6),enemy=source.units.find(u=>u.seat===1);
  const g=v.fx.roster.packs.get('Darius');
  const zoom=v.camera.zoom,oldLock=v.locked;
  const render=(frame,reset=false)=>{
    v.frameIn(frame,w.tick*ms,reset);
    return v.render((w.tick+v.motion.buffer)*ms,1/60,null,false,false)
  };
  try{
    v.sceneReset();render(source,true);
    v.focus={x:B.x+47,y:B.y-135};v.locked=false;
    v.camera.zoom=2.2;v.camera.updateProjectionMatrix();
    w.submit(6,{Cast:{slot:'R',target:enemy.id,point:B}});
    let hit,still,stones=0,bleeds=0;
    const samples=[];
    const orig=g.b.quad;
    g.b.quad=function(e,...args){
      if(e.name==='rocky_debris'||e.name==='rocky_debris_02')stones++;
      return orig.call(this,e,...args)
    };
    try{
      for(let j=1;j<=67;j++){
        w.run(1);
        const frame=w.delta(6);
        const events=frame.events.filter(e=>e.source?.slot===6&&e.target?.slot===1);
        const cast=events.find(e=>e.kind?.Release==='R');
        const impact=events.find(e=>e.kind==='Hit');
        if(cast){
          check(hit==null&&impact?.tick===cast.tick,'expected one confirmed R strike');
          hit=cast.tick
        }else if(impact)bleeds++;
        stones=0;
        const {frame:f}=render(frame);
        const age=Math.round(f.tick-hit);
        if(hit==null)check(!stones&&!g.used.has('r_tar_03'),'impact before damage');
        if(bleeds)check(!stones&&!g.used.has('r_tar_02'),'bleeding replayed the axe slam');
        if(age===4){
          check(stones>=8&&g.used.has('r_tar_02')&&g.used.has('r_tar_03')&&g.used.has('r_tar_04'),'missing stone, rim or debris');
          const canvas=document.createElement('canvas');
          canvas.width=1200;canvas.height=800;
          const size=v.world.width*.625;
          canvas.getContext('2d').drawImage(v.world,(v.world.width-size)/2,(v.world.height-size*2/3)/2,size,size*2/3,0,0,1200,800);
          still=canvas.toDataURL('image/webp',.97)
        }
        if([4,19,47].includes(age))samples.push({age,stones,ground:g.used.has('r_tar_03')});
        if(age===19)check(!stones&&g.used.has('r_tar_03'),'decal must outlive the rocks');
        if(age===47)check(!stones&&!g.used.has('r_tar_03'),'expired R still visible')
      }
    }finally{delete g.b.quad}
    check(still&&samples.length===3&&bleeds>0,'missing landing or follow-up bleed');
    return {still,samples,hit,bleeds}
  }finally{
    v.camera.zoom=zoom;v.camera.updateProjectionMatrix();
    v.locked=oldLock;v.sceneReset()
  }
}
