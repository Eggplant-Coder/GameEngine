// Mirror lobbies intentionally exceed what normal champion selection permits.
// All ten spell releases come from the real local simulator.
async () => {
  const view=RiftTest.view,ms=RiftContent.tick_ms,players=RiftTest.ui.lineup;
  const w=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm),x=>x.charCodeAt(0)));
  const rows=[],check=(ok,msg)=>{if(!ok)throw Error(msg)};
  function group(w,i,slot){
   const champion=RosterScenes.rows[i][0];
   w.start(7001,null,{practice:true,map:'Rift',roster:Array(10).fill(champion)});
   const tool=(seat,action)=>w.check({op:'practice',route:w.route,seat,action});
   const spell=RiftContent.abilities[i].spells['PQWER'.indexOf(slot)];
   const gap=RosterScenes.rows[i][2]['PQWER'.indexOf(slot)];
   const pos=n=>({x:-350+(n<5?-.5:.5)*gap,y:200+(n%5-2)*221});
   for(let j=0;j<10;j++){
     for(let k=1;k<6;k++)tool(j,'LevelUp');
     tool(j,{Teleport:pos(j)});
     w.submit(j,{Learn:slot});
   }
   w.run(3);
   const initial=w.delta(1);
   const cast=()=>{for(let j=0;j<10;j++){
    const n=(j+5)%10;
    const dst=spell.target==='Enemy'?n:spell.target==='Ally'?j:null;
    const target=dst==null?null:initial.units.find(u=>u.seat===dst).id;
    w.submit(j,{Cast:{slot,point:pos(n),target}})
   }};
   return {champion,initial,cast}
  }
  try{
    for(const [i,slot] of [[0,"W"],[0,"R"],[1,"R"],[2,"W"],[3,"W"],[4,"R"],[5,"R"],[6,"Q"],[6,"W"],[6,"R"],[7,"Q"],[7,"R"],[8,"R"],[9,"Q"],[9,"W"],[9,"R"]]){
      const {champion,initial,cast}=group(w,i,slot);
      const hero=players.find(r=>r.key===champion.toLowerCase()),spell=champion+'.'+slot;
      view.sceneReset();
      await view.prepareBattle(Array(10).fill(hero));
      const fx=view.fx.roster,pack=fx.packs.get(champion);
      check(fx.packs.size===1&&pack,'unexpected lineup '+spell);
      const render=(frame,reset=false)=>{
        view.frameIn(frame,w.tick*ms,reset);
        return view.render((w.tick+view.motion.buffer)*ms,1/60,null,false,false).frame
      };
      render(initial,true);
      view.locked=false;view.focus={x:-350,y:200};
      const confirmed=new Set(),batch=pack.b;
      const row={spell,vertices:0,shots:0,drops:0};
      cast();
      for(let n=1;n<=129;n++){
        if(n===28&&spell==='Vi.Q')cast();
        if(n===15&&spell==='Darius.W'){
          for(let j=0;j<10;j++)w.submit(j,{Attack:initial.units.find(u=>u.seat===(j+5)%10).id})
        }
        w.run(1);
        const frame=render(w.delta(1));
        if(spell==='Darius.R'||spell==='Darius.W'){
          const hits=fx.pulses.filter(p=>p.hero===champion&&p.slot===slot);
          row.impacts=Math.max(row.impacts??0,new Set(hits.map(p=>p.source)).size)
        }
        for(const e of frame.events){
          if(e.kind?.Release===slot||e.kind?.Channel===slot)confirmed.add(e.source.slot);
          check(e.kind!=='Rejected','rejected '+spell)
        }
        const active=frame.projectiles.filter(p=>p.owner?.slot<10);
        check(active.every(p=>view.fx.drawn.has(p)),spell+' missing projectile');
        row.vertices=Math.max(row.vertices,batch.n);
        row.shots=Math.max(row.shots,active.length);
        row.drops+=batch.dropped;
        check(batch.n<=batch.buf.count&&batch.count<=batch.idx.count,'draw past capacity '+spell);
        if(n%8===0)check(batch.buf.array.subarray(0,batch.n*batch.buf.stride).every(Number.isFinite),'bad vertices '+spell);
        if(n%32===0)await new Promise(requestAnimationFrame)
      }
      check(confirmed.size===10&&row.vertices>0&&row.drops===0,'release or budget '+JSON.stringify(row));
      if(spell==='Ashe.W')check(row.shots===70,'volley count');
      if(spell==='Ahri.W')check(row.shots===30,'fox fire count');
      if(spell==='Darius.R'||spell==='Darius.W')check(row.impacts===10,'missing '+spell+' contact');
      check(!view.renderer.getContext().isContextLost(),'context lost');
      view.sceneReset();
      check(!fx.actors.size&&!fx.marks.size&&!fx.pendingHits.length&&!fx.pulses.length&&!fx.zones.size&&!batch.count,'reset '+spell);
      rows.push(row)
    }
  }finally{
    view.sceneReset();await view.prepareBattle(players)
  }
  return rows
}
