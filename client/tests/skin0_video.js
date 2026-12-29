// Offline evidence only. Step actual Fixture orders, then sample the normal
// DisplayTick renderer at 60 Hz. No prepainted effects or reference images.
async () => {
  const shots=[["阿璃","Q","去程與折返",3,150,-1150,220,-100,220,[[8,-510,220]],[[22,3,-1110,-80]]],["阿璃","E","斜向飛行",3,86,-1120,450,-340,-355,[],[]],["阿璃","E","命中與魅惑",3,148,-1180,35,-400,340,[[8,-400,340]],[]],["拉克絲","Q","穿透與定身",8,202,-1190,220,140,220,[[2,-550,220],[3,-93,220]],[]],["拉克絲","W","雙光點與回程護盾",8,266,-1170,220,80,220,[[7,-560,220]],[[22,8,-1170,-25]]],["拉克絲","E","落地與二次施放",8,190,-1170,220,-390,220,[[2,145,220]],[[36,2,-332,220],[73,8]]]];
  function setup(w,shot){
   const [,,label,seat,,x,y,tx,ty,seats,moves]=shot,slot=shot[1];
   w.start(7001,null,{map:'Fixture'});w.submit(seat,{Learn:slot});
   for(const [who,px,py] of [[seat,x,y],...seats])w.submit(who,{Move:{x:px,y:py}});
   w.run(395);
   const cast=()=>w.submit(seat,{Cast:{slot,point:{x:tx,y:ty},target:null}});
   const step=n=>{
     if(n===12)cast();
     for(const [k,id,px,py]of moves)if(n===12+k)px==null?cast():w.submit(id,{Move:{x:px,y:py}});
     w.run(1);
     return w.delta(seat)
   };
   return {step,seat,label,x,y,tx,ty}
  }
  const ms=RiftContent.tick_ms,v=RiftTest.view;
  const w=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm),c=>c.charCodeAt(0)));
  await v.prepareBattle(RiftTest.ui.lineup);
  const panel=document.createElement('canvas'),g=panel.getContext('2d',{alpha:false});
  const width=panel.width=1600,height=panel.height=900;
  const text=(s,x,y,size,color,weight=600,align='left')=>{
    g.fillStyle=color;g.font=weight+' '+size+'px "Segoe UI","Microsoft JhengHei",sans-serif';
    g.textAlign=align;g.fillText(s,x,y)
  };
  const stats=[];
  for(const [i,shot] of shots.entries()){
    v.sceneReset();v.motion.buffer=1.25;
    const {step,seat,label,x,y,tx,ty}=setup(w,shot);
    const initial=w.delta(seat),start=initial.tick;
    v.frameIn(initial,start*ms,true);
    // The first presentation resets the camera to the controlled hero.
    // Establish the review camera after that reset and before frame zero.
    v.render((start+v.motion.buffer)*ms,1/60,null,false,false);
    v.locked=false;
    v.focus={x:x+(tx-x)*.47,y:(y+ty)*.5+(i===0||i===4?-71:0)};
    const n=shot[4],native=v.fx.native;
    let steps=0,peak=0,controls=0,shields=0,back=false,field=false,burst=false;
    const batch=native.get(seat===3?'Ahri':'Lux').batch;
    for(let j=0;j<n;j++){
      const tick=start+j/60*1000/ms;
      while(w.tick<Math.ceil(tick)){
        const f=step(steps++);v.frameIn(f,w.tick*ms)
      }
      v.render((tick+v.motion.buffer)*ms,1/60,null,false,false);
      const visible=v.frame;
      if(Math.abs(tick-visible.tick)>.001||batch.dropped||v.renderer.getContext().isContextLost())
        throw Error('invalid display frame '+i+'/'+j);
      const p=visible.projectiles[0];
      const inside=(p,dy,margin)=>{
        const q=v.actorPoint(p.x,p.y,dy);
        return Math.abs(q.x-v.w/2)<width/2-margin&&Math.abs(q.y-v.h/2)<382-margin
      };
      if(v.locked||p&&!inside(p.pos,110,58))throw Error('missile outside review camera '+i+'/'+j);
      if(i===5&&v.fx.fields){
        const zone=visible.areas.find(a=>a.kind>=10);
        for(const d of [-1,1])for(const axis of ['x','y']){
          const pt={...zone.center};pt[axis]+=d*zone.radius;
          if(!inside(pt,7,4))throw Error('cropped area '+j)
        }
      }
      const returning=p&&v.fx.history.returning(p);
      if(returning)back=true;
      if(v.fx.fields)field=true;
      if(v.fx.bursts.length)burst=true;
      controls=Math.max(controls,native.controls.size);
      shields=Math.max(shields,native.shields.size);
      peak=Math.max(peak,batch.n);
      g.fillStyle='#0c1721';g.fillRect(0,0,width,height);
      for(const src of [v.world,v.glass])
        g.drawImage(src,(v.w-width)/2,(v.h-764)/2,width,764,0,82,width,764);
      text('0'+(i+1)+' / 06',34,51,22,'#88a4b9');
      text(shot[0]+'   '+shot[1],171,54,33,'#f3dcaa',700);
      text(label,359,53,25,'#e1edf6');
      text('CLIENT    /    1×',width-34,51,22,'#8cdbcf',600,'right');
      let state='施放前';
      if(visible.units.find(a=>a.seat===seat)?.cast_pose)state='施法';
      else if(p)state=returning?'回程':(shot[1]==='Q'&&seat===3||shot[1]==='W')?'去程':'飛行';
      else if(v.fx.fields)state='持續區域';
      else if(v.fx.bursts.length)state='引爆';
      else if(native.shields.size)state='護盾持續';
      else if(native.controls.size)state=seat===3?'魅惑':'定身';
      else if(steps>21)state='結束';
      else if(steps>12)state='施法';
      if(p&&native.controls.size&&seat===8)state+='  ·  定身';
      if(p&&native.shields.size)state+='  ·  護盾';
      g.fillStyle='#293f50';g.fillRect(0,846,width,4);
      g.fillStyle='#88d9d1';g.fillRect(0,846,width*(j+1)/n,4);
      text(state,34,882,20,'#d9e9f0');
      text('Tick '+Math.floor(visible.tick)+'    /    60 fps',width-34,882,18,'#9cbacd',500,'right');
      await window.captureFrame(panel.toDataURL('image/jpeg',.953).split(',')[1])
    }
    if(!peak||(i===0&&!back)||(i===2&&!controls)||(i===3&&controls!==2)||
        (i===4&&(!back||shields<2))||(i===5&&(!field||!burst)))
      throw Error('missing visible phase '+JSON.stringify({i,peak,back,controls,shields,field,burst}));
    stats.push({label,n,peak,back,controls,shields,field,burst})
  }
  return stats
}
