// Same visible world, ten player orders, no synthetic projectiles. Exercise
// dynamic growth, reuse on the next pass, bounds and effect cleanup.
async () => {
  const v=RiftTest.view,ms=RiftContent.tick_ms;
  const check=(ok,msg)=>{if(!ok)throw Error(msg)};
  const w=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm),x=>x.charCodeAt(0)));
  const rows=[];
  for(const hero of ['Ahri','Lux']){
    const member=RiftTest.ui.lineup.find(p=>p.key===hero.toLowerCase());
    await v.prepareBattle(Array(10).fill(member));
    const fx=v.fx.native,pack=fx.get(hero),batch=pack.batch;
    check(fx.packs.size===1,'unexpected champion pack');
    for(const slot of hero==='Ahri'?['Q','E']:['Q','W','E']){
      const peaks={spell:hero+'.'+slot,shots:0,fields:0,back:0,controls:0,shields:0,verts:0,indices:0,drops:0};
      for(let pass=0;pass<2;pass++){
        v.sceneReset();
        const la=batch.buf,li=batch.idx;
        w.start(7001,null,{map:'Fixture',roster:Array(10).fill(hero)});
        const pos=i=>({x:i<5?-425:425,y:(i%5-2)*220});
        for(let i=0;i<10;i++){
          check(w.submit(i,{Learn:slot})===null,'learn failed');
          w.submit(i,{Move:pos(i)})
        }
        w.run(229);
        const feed=(first=false)=>{
          const f=w.delta(3);
          v.frameIn(f,w.tick*ms,first);
          v.render((w.tick+v.motion.buffer)*ms,1/60,null,false,false);
          return f
        };
        const initial=feed(true);
        check(initial.units.filter(u=>u.champion&&u.hp>0).length===10,'expected ten visible champions');
        v.locked=false;v.focus={x:0,y:0};
        const cast=()=>{for(let i=0;i<10;i++)w.submit(i,{Cast:{slot,point:pos((i+5)%10),target:null}})};
        cast();
        for(let k=1;k<=145;k++){
          if(k===41&&hero==='Lux'&&slot==='E')cast();
          w.run(1);const f=feed();
          const active=f.projectiles.filter(p=>p.kind?.Spell?.join('.')===peaks.spell);
          peaks.shots=Math.max(peaks.shots,active.length);
          peaks.back=Math.max(peaks.back,active.filter(p=>v.fx.history.returning(p)).length);
          peaks.fields=Math.max(peaks.fields,v.fx.fields);
          peaks.shields=Math.max(peaks.shields,fx.shields.size);
          peaks.controls=Math.max(peaks.controls,fx.controls.size);
          peaks.verts=Math.max(peaks.verts,batch.n);
          peaks.indices=Math.max(peaks.indices,batch.count);
          peaks.drops+=batch.dropped;
          check(batch.n<=batch.buf.count&&batch.count<=batch.idx.count,'draw past capacity');
          check(active.every(p=>v.fx.drawn.has(p)),'dropped missile');
          if(k===16||k===36||k===61)check(batch.buf.array.subarray(0,batch.n*batch.buf.stride).every(Number.isFinite),'bad VFX data');
          if(k%25===0)await new Promise(requestAnimationFrame)
        }
        check(!batch.count&&!fx.shields.size&&!fx.controls.size&&!v.fx.history.size&&!v.fx.bursts.length,
          'stale effects '+JSON.stringify(peaks));
        check(la===batch.buf&&li===batch.idx,'buffers grew after loading '+peaks.spell);
        check(!v.renderer.getContext().isContextLost(),'context lost')
      }
      check(peaks.shots===10&&peaks.verts&&peaks.drops===0,JSON.stringify(peaks));
      if(peaks.spell==='Ahri.Q'||peaks.spell==='Lux.W')check(peaks.back===10,JSON.stringify(peaks));
      if(peaks.spell==='Lux.W')check(peaks.shields===10,JSON.stringify(peaks));
      if(peaks.spell==='Lux.E')check(peaks.fields===10,JSON.stringify(peaks));
      if(peaks.spell==='Ahri.E'||peaks.spell==='Lux.Q')check(peaks.controls===10,JSON.stringify(peaks));
      rows.push(peaks)
    }
  }
  return rows
}
