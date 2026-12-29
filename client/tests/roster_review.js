// Browser / real WASM trial for all 10 x 5 slots. Sample results never
// alter a Frame. The same driver supplies the review boards and motion reel.
globalThis.RosterReview=(()=>{
 const v=RiftTest.view,ms=RiftContent.tick_ms;
 const w=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm),c=>c.charCodeAt(0)));
 const check=(condition,why)=>{if(!condition)throw Error(why)};
 const layers=[
   ['freeze','q_mis','w_mis','e_mis','r_mis'],
   ['p_heal','q_cas_sword','w_cas','e_spin','r_sword_tar'],
   ['p_trail_1','q_tar','w_buf','e_buff','r_buf'],
   ['p_heal_champion','P4-Ahri','w_mis','P4-Ahri','r_mis_02'],
   ['p_tar_buf_champ','q_tar','w_cas_hit','e_mis_weapon','r_hit_impact'],
   ['p_glow05','q_mis','w_mis','e_mis','r_mis'],
   ['passive_overhead_max_stack','q_ring','w_weapon_01','e_tar','r_tar_03'],
   ['passive_shield','q_mis','armorshred_child','e_shockwave_tar','r_dunktarget_tar'],
   ['p_debuff','P4-Lux','P4-Lux','P4-Lux','r_mis_beam'],
   ['p_heal','q_mis_update','w_tar_update','e_tar_test','r_beam_level_16_update']
 ];
 const warm=async()=>{
   await v.prepareBattle(RiftTest.ui.lineup);
   check(v.fx.roster?.packs.size===10,'incomplete base skin packs');
   check(v.fx.native?.packs.size===2,'missing Ahri or Lux');
 };
 const batches=()=>[...Array.from(v.fx.roster.packs.values(),g=>g.b),...Array.from(v.fx.native.packs.values(),g=>g.batch)];
 function start(i,key,angle,rank=1){
  v.sceneReset();v.motion.buffer=1.25;v.motion.speed=1;
  const scene=RosterScenes.setup(w,i,key,angle,rank),startTick=w.tick;
  const {initial,champ,label,foe,A,B}=scene;
  const result={label,systems:new Set(),clips:new Set(),orders:[],marks:[],hit:0,peak:0,
    shields:0,focus:0,stacks:0,healed:0,returning:false,ground:0,slots:0,events:[],dash:false};
  let lastHp=initial.me.hp,lastMax=initial.me.max_hp;
  const draw=tick=>v.render((tick+v.motion.buffer)*ms,1/60,null,false,false);
  v.frameIn(initial,w.tick*ms,true);draw(w.tick);
  v.locked=false;
  const center=label==='Lux.W'?.59:label==='MasterYi.R'?.38:.5;
  const elevated=['Darius.R','Vi.R','Garen.R','Garen.Q'].includes(label);
  const pool=['Leona.R','Lux.E','Lux.P','Morgana.W','Morgana.P'].includes(label);
  const lift=elevated?(label==='Vi.R'?211:label==='Darius.R'?321:346):pool?-57:label==='Darius.P'?182:label==='Lux.W'?0:91;
  v.focus={x:A.x+(B.x-A.x)*center,y:A.y+(B.y-A.y)*center-lift};
  if(label==='Darius.R')v.focus={x:A.x,y:A.y-178};
  const rec=v.fx.roster.packs.get(champ),batch=rec.b;
  const slams=new Set(),fullSlams=new Set();
  function feed(n){
    const limit=Math.ceil(n);
    while(scene.n<limit){
      const f=scene.step(),e=f.units.find(u=>u.seat===foe),u=f.units.find(u=>u.seat===i);
      for(const ev of f.events){
        if(ev.source?.slot!==i)continue;
        if(ev.kind==='Rejected')throw Error('rejected command '+label+' at '+scene.n);
        if(ev.kind==='Hit')result.hit++;
        if(ev.kind?.Release||ev.kind?.Channel)result.orders.push(ev.kind.Release??ev.kind.Channel);
        result.events.push([scene.n,ev.kind,ev.target?.slot])
      }
      if(e?.marked&&!result.marks.includes(e.marked))result.marks.push(e.marked);
      result.stacks=Math.max(result.stacks,f.me.stacks);
      result.focus=Math.max(result.focus,f.me.focus);
      if(u?.dash)result.dash=true;
      result.shields=Math.max(result.shields,u?.effects.shield||0,u?.effects.magic_shield||0);
      if(lastMax===f.me.max_hp&&f.me.hp-lastHp>.001)result.healed=Math.max(result.healed,f.me.hp-lastHp);
      if(label==='Garen.P')check(f.me.level===initial.me.level,'unexpected level-up in regen test');
      lastHp=f.me.hp;lastMax=f.me.max_hp;
      result.slots=Math.max(result.slots,f.projectiles.length);
      v.frameIn(f,w.tick*ms)
    }
    const slice=draw(startTick+n);
    const actor=v.actors.get(i),f=slice.frame;
    if(label==='Garen.P'&&rec.used.has('p_heal'))result.regenStart??=n;
    if(label==='Ashe.P'){
      const dst=v.shown.get(foe);
      if(dst.effects.slowed>f.tick&&Math.hypot(dst.moving.x,dst.moving.y)>.01&&rec.used.has('freeze'))result.movingFrost=true
    }
    if(label==='Lux.Q'){
      const roots=v.fx.native.controls;
      result.roots=Math.max(result.roots??0,[1,2].filter(id=>roots.get(id)?.kind==='Lux.Q').length)
    }
    if(label==='Morgana.R'){
      const links=[1,2].filter(id=>v.fx.roster.marks.get(id)?.tether?.owner===i);
      result.links=Math.max(result.links??0,links.length);
      if(links.length===1&&links[0]===2&&result.links===2)result.escaped=true;
      if(n===scene.count)result.stunned=[1,2].filter(id=>v.shown.get(id)?.effects.stunned>f.tick)
    }
    if(label==='Vi.R'){
      const victim=v.shown.get(foe),rig=v.actors.get(foe);
      const lift=rig.root.position.y-Ridge.grid.heightAt(victim.pos);
      if(lift>0)check(!v.shown.get(i).dash&&victim.effects.stunned>f.tick,'knockup outside control');
      result.peakLift=Math.max(result.peakLift??0,lift);
      result.lastLift=lift
    }
    result.clips.add(actor?.current?.getClip().name||'-');
    for(const k of rec.used)result.systems.add(k);
    if(label==='Darius.R'){
      for(const p of v.fx.roster.pulses){
        if(p.hero!==champ||p.slot!=='R'||p.source!==i)continue;
        slams.add(p);
        // A lingering floor stain from the first R cannot validate the second.
        if((f.tick-p.start)*ms<250&&['r_tar','r_tar_02','r_tar_03','r_tar_04'].every(k=>rec.used.has(k)))
          fullSlams.add(p.start)
      }
      result.impacts=slams.size;result.fullImpacts=fullSlams.size;
      if(result.orders.length===1&&fullSlams.size===1)result.killImpact=true
    }
    if(champ==='Garen'&&v.garenSpin?.slots?.get(i)?.active)result.systems.add('e_spin');
    const native=v.fx.native.get(champ)?.batch;
    if(native?.count)result.systems.add('P4-'+champ);
    if(champ==='Ezreal'&&f.me.stacks&&actor?.gauntlet?.color.r>1)result.systems.add('p_glow0'+f.me.stacks);
    result.peak=Math.max(result.peak,batch.n+(native?.n||0));
    if(f.projectiles.some(p=>v.fx.history.returning(p)))result.returning=true;
    result.ground=Math.max(result.ground,v.fx.fields);
    for(const b of batches()){
      check(!b.dropped,label+' exceeded geometry capacity');
      if(scene.frames.includes(n))check(b.buf.array.subarray(0,b.n*b.buf.stride).every(Number.isFinite),label+' invalid vertices')
    }
    check(!v.renderer.getContext().isContextLost(),label+' context lost');
    return slice
  }
  function report(){
    const req=label==='MasterYi.R'&&rank>1?'r_buf_lvl'+rank:layers[i][key];
    check(result.systems.has(req),label+' missing '+req);
    if(key&&label!=='Vi.W')check(result.orders.includes(scene.slot),label+' missing confirmed cast');
    if(label==='Vi.W')check(result.marks.includes(2)&&result.hit>=4,'Denting Blows not triggered');
    if(label==='Darius.P')check(result.marks.join('/')==='1/2/3/4/5','incomplete bleed stacks');
    if(label==='Darius.Q')check(result.clips.has('spell1_windup')&&result.clips.has('spell1')&&
      result.hit===1,'missing windup, sweep or single hit');
    if(label==='Darius.W')check(result.clips.has('spell2_idle')&&result.clips.has('spell2')&&
      result.events.some(e=>e[1]==='BasicRelease'),'missing armed pose or empowered strike');
    if(label==='Darius.R')check(result.orders.join('/')==='R/R'&&result.impacts===2&&result.fullImpacts===2&&
      result.killImpact&&result.events.some(e=>e[1]==='Death')&&
      ['r_tar','r_tar_02','r_tar_03','r_tar_04','r_refresh_01'].every(k=>result.systems.has(k)),
      'execution, landing layers or reset missing');
    if(label==='Ahri.R')check(result.orders.join('/')==='R/R/R'&&result.hit===3,'three dashes expected');
    if(label==='Lux.P')check(['ba_mis','ba_tar','p_tar'].every(k=>result.systems.has(k)),'illumination attack missing');
    if(label==='Ashe.Q')check(result.focus>=4&&result.slots>1,'missing focus / flurry');
    if(label==='Ashe.P')check(result.movingFrost,'the active slow must follow a moving target');
    if(label==='Ezreal.P')check(result.stacks===5&&[1,2,3,4,5].every(n=>result.systems.has('p_glow0'+n)),'expected all five stacks');
    if(label==='Ahri.W')check(result.slots===3,'missing fox fires');
    if(['Ahri.R','Ahri.W'].includes(label))check(!result.systems.has('P4-Ahri'),label+' borrowed Q or E impact');
    if(label==='Leona.E')check(result.systems.has('e_tar')&&result.systems.has('e_cas_arrive'),'missing blade strike or arrival');
    if(label==='Leona.W')check(!result.systems.has('w_cas_fail'),'miss played before confirmed W');
    if(label==='Morgana.W'||label==='Morgana.R')check(!result.systems.has('p_heal'),'health rounding triggered a false heal');
    if(label==='MasterYi.P')check(result.stacks===3&&result.hit>=5,'double strike not observed');
    if(['Leona.E','Ahri.R','Vi.Q','Vi.R'].includes(label))check(result.dash,label+' no dash');
    if(['Ahri.P','Garen.P','Morgana.P'].includes(label))check(result.healed>.001,label+' did not heal');
    if(label==='Garen.P')check(result.regenStart>=254&&result.regenStart<=258,'wrong regeneration onset');
    if(label==='Morgana.P')check(result.orders.join('/')==='Q/W'&&result.systems.has('q_tar_buf_update')&&
      result.systems.has('w_tar_update')&&result.healed>5,'expected Q heal and W on the bound target');
    if(['Ahri.Q','Lux.W'].includes(label))check(result.returning,label+' did not return');
    if(label==='Lux.Q')check(result.roots===2&&result.hit===2,'both enemies should be bound');
    if(label==='Morgana.R')check(result.links===2&&result.escaped&&result.stunned?.join()==='2'&&result.hit===3,
      'two tethers must become one confirmed stun');
    if(['Lux.W','Vi.P','Morgana.E'].includes(label))check(result.shields>0,label+' no shield');
    if(['Morgana.W','Lux.E','Leona.R'].includes(label))check(result.ground>0,label+' no zone');
    if(label==='Vi.R'){
      check(result.clips.has('r_run')&&result.clips.has('r_land'),'missing chase or landing');
      check(result.peakLift>180&&Math.abs(result.lastLift)<.01,'target did not rise and land');
      check(result.systems.has('r_fist_r')&&result.systems.has('r_knockback_tar'),'incomplete R effects')
    }
    return {...result,systems:[...result.systems],clips:[...result.clips],frames:scene.frames}
  }
  return {scene,feed,report}
 }
 function frame(ctx,x,y,width,height,cropWidth){
   const sw=cropWidth,sh=height*sw/width;
   for(const source of [v.world,v.glass])
     ctx.drawImage(source,(source.width-sw)/2,(source.height-sh)/2,sw,sh,x,y,width,height)
 }
 async function run({i,small=false,quality=.94}){
   const [hero,cn]=RosterScenes.rows[i],summary=[];
   const width=small?420:704,height=small?215:376,gap=8,pad=small?12:28,title=small?44:84,rowTitle=small?26:52;
   const board=document.createElement('canvas'),ctx=board.getContext('2d');
   board.width=width*3+gap*2+pad*2;board.height=title+5*(rowTitle+height+gap)+pad;
   ctx.fillStyle='#0c1721';ctx.fillRect(0,0,board.width,board.height);
   function text(s,x,y,px,ink){ctx.fillStyle=ink;ctx.font='600 '+px+'px "Segoe UI","Microsoft JhengHei",sans-serif';ctx.fillText(s,x,y)}
   text(cn+'   /   '+hero,pad,title*.72,small?22:36,'#f0d49a');
   text('CLIENT    /    BASE SKIN',board.width-(small?218:351),title*.72,small?15:24,'#92cfc9');
   for(let k=0;k<5;k++){
     const {scene,feed,report}=start(i,k);
     const sy=title+k*(rowTitle+height+gap);
     const {frames,slot,champ,d}=scene;
     text(slot+'     '+RiftContent.abilities[i].spells[k].name,pad,sy+rowTitle*.7,small?16:26,'#e1eef3');
     const sw=crop(scene);
     const steps=new Set([...frames,scene.count]);
     for(let n=1;n<=scene.count;n+=n<frames[0]-20?4:2)steps.add(n);
     for(const n of [...steps].sort((a,b)=>a-b)){
      feed(n);
      const col=frames.indexOf(n);if(col<0)continue;
      const x=pad+col*(width+gap),y=sy+rowTitle;
      frame(ctx,x,y,width,height,sw);
      ctx.fillStyle='rgba(6,18,27,.83)';ctx.fillRect(x+9,y+height-29,72,23);
      text('T '+n,x+18,y+height-12,14,'#e0f1ed')
     }
     summary.push(report());
     await new Promise(requestAnimationFrame)
   }
   return {summary,screen:board.toDataURL(small?'image/jpeg':'image/webp',quality)}
 }
 function crop(scene){
   const limits={'Ezreal.P':1150,'Morgana.P':1150,'Morgana.W':1220,'Lux.P':1150,'Leona.R':1320,'Lux.E':1350,'Garen.Q':1370,'Vi.R':1350,'Garen.R':1410,'Darius.R':1530,'Darius.Q':1140,'Leona.W':1090,'Morgana.R':1150};
   return (limits[scene.label]??Math.max(949,Math.min(1490,scene.d*.92+519)))*v.world.width/1920
 }
 return {warm,start,run,frame,batches,crop}
})();
