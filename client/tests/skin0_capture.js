// Test-only camera. Cast true WASM spells, render the normal Client at 4K
// and retain an unscaled crop around each visible effect for comparison.
async cases=>{
  const view=RiftTest.view,ms=RiftContent.tick_ms;
  await view.prepareBattle(RiftTest.ui.lineup);
  const fx=view.fx;
  if(!fx.native?.get('Ahri')||!fx.native.get('Lux'))throw Error('Missing base skin');
  const wasm=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm),c=>c.charCodeAt(0)));
  const result=[];
  const check=(ok,msg)=>{if(!ok)throw Error(msg)};
  for(const scenario of cases){
    const {seat,slot,n,angle=0,mode='flight',width,height,label}=scenario;
    view.sceneReset();view.motion.buffer=1.25;
    wasm.start(7001,null,{map:'Fixture'});wasm.submit(seat,{Learn:slot});
    const other=(seat+5)%10;
    const withFoe=mode==='root';
    wasm.submit(seat,{Move:{x:withFoe?-350:-1050,y:220}});
    if(withFoe)wasm.submit(other,{Move:{x:440,y:220}});
    wasm.run(withFoe?300:360);
    const f=wasm.delta(seat);
    const target=withFoe?f.units.find(v=>v.seat===other):null;
    const p=f.me.pos,theta=angle*Math.PI/180,d=(seat===8&&slot==='E')?770:1090;
    const point=target?.pos??{x:p.x+d*Math.cos(theta),y:p.y+d*Math.sin(theta)};
    view.frameIn(f,wasm.tick*ms,true);
    const paint=()=>view.render((wasm.tick+view.motion.buffer)*ms,1/60,null,false,false);
    paint();
    view.locked=false;
    view.focus={x:p.x+310,y:p.y+(seat===8?360:180)+Math.sin(theta)*600};
    paint();
    wasm.submit(seat,{Cast:{slot,point,target:null}});
    for(let k=1;k<=n;k++){
      wasm.run(1);
      const t=wasm.delta(seat);
      view.frameIn(t,wasm.tick*ms);
      if(k===n||k<11||k%2===0||t.events.length)paint()
    }
    const vf=view.frame,q=vf.projectiles[0],zone=vf.areas.find(z=>z.kind>=10);
    const anchor=mode==='root'?vf.units.find(v=>v.seat===other)?.pos:q?.pos??zone?.center;
    check(anchor,label+' no visible anchor');
    const ctr=view.actorPoint(anchor.x,anchor.y,mode==='root'?115:zone?5:slot==='Q'&&seat===3?110:121);
    if(mode==='root')check(fx.native.controls.has(other)&&q,'no simultaneous root and missile');
    if(mode==='field')check(zone&&fx.fields===1&&!q,'no persistent area');
    if(mode==='shield'){
      check(fx.native.shields.has(seat)&&q,'no simultaneous shield and wand');
      const hero=view.actorPoint(p.x,p.y,114);
      ctr.x=(ctr.x+hero.x)/2;ctr.y=(ctr.y+hero.y)/2
    }
    const srcX=Math.round(ctr.x-width*(scenario.ax??.5));
    const srcY=Math.round(ctr.y-height*(scenario.ay??.5));
    check(srcX>=0&&srcY>=0&&srcX+width<=view.w&&srcY+height<=view.h,label+' clipped capture');
    const sheet=document.createElement('canvas'),ctx=sheet.getContext('2d');
    sheet.width=width;sheet.height=height;
    for(const canvas of [view.world,view.glass])ctx.drawImage(canvas,srcX,srcY,width,height,0,0,width,height);
    const state=q&&fx.history.info(q);
    if(scenario.back!=null)check(scenario.back===state?.inbound,label+' incorrect phase');
    const b=fx.native.get(seat===3?'Ahri':'Lux').batch;
    check(b.n>0&&b.count&&b.dropped===0&&b.buf.array.subarray(0,b.n*b.buf.stride).every(Number.isFinite),label+' invalid draw');
    result.push({screen:sheet.toDataURL('image/png'),tick:vf.tick,triangles:b.count/3,
      phase:state?.inbound?'return':zone?'area':'out',vertices:b.n})
  }
  return result
}
