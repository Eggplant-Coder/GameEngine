// Capture and assert the real local frames sent to the same WebGL player
// used by the interactive practice page.
globalThis.FiveReview=(()=>{
 const v=RiftTest.view,ms=RiftContent.tick_ms;
 const w=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm),c=>c.charCodeAt(0)));
 const check=(ok,msg)=>{if(!ok)throw Error(msg)};
 // These are selected effect systems, not overall geometry counts. An idle
 // blade, basic attack or nearby spell must not let a missing effect pass.
 const expected=[
  ['p_lifesteal','q_buf q_wpn_trail q_tar','w_glowy_hands w_tar w_runes','e_warning e_spiritfire e_tick_tar','r_transform r_aura r_handglow'],
  ['p_shred_hit p_shred_maintain','q_beam q_mis q_fly q_tar','w_despairpool_tar w_tar','e_tantrum_cas e_tantrum_tar','r_cursebandages_cas r_cursebandages_tar'],
  ['idle_blade','q_shield q_mis q_tar','w_buf w_tar','e_cas e_tar','r_vanish r_appear'],
  ['p_cas_shield p_shield_01','q_mis q_mis_return','w_overdrive_01 w_buf','e_buf e_tar_1','r_tar_passive r_cas r_tar'],
  ['q_powerup','q_mis q_tar','w_cas_green w_missile_child w_aoe_explosion','e_warning_green e_cage_green','r_charge r_mis r_tar']
 ];
 function verify(scene,r){
   const {label,i,j,slot,initial,d}=scene;
   check(r.peak>0,label+' empty batch');
   for(const name of expected[i][j].split(' '))check(r.used.includes(name),label+' missing '+name);
   if(j>0&&label!=='Amumu.W')check(r.orders.some(o=>o[1]===slot),label+' never released');
   if(RiftFive.missiles.includes(label))check(r.projectiles&&r.hits,label+' incomplete missile');
   const first=r.contacts[0]?.tick;
   const later=(name,t)=>r.started[name]!=null&&r.started[name]>=t-1&&r.started[name]<=t+2;
   const cases={
     'Nasus.P':()=>r.damageTaken>50&&r.heal>3&&later('p_lifesteal',first),
     'Nasus.Q':()=>r.hits&&r.armed&&later('q_tar',first),
     'Nasus.W':()=>r.slow>120&&!r.hits,
     'Nasus.E':()=>r.hits>1&&r.fields.includes(52)&&r.started.e_warning<first,
     'Nasus.R':()=>r.hits&&r.avatar&&r.maxRadius>80&&r.life>0&&r.fields.includes(53),
     'Amumu.P':()=>r.mark&&r.contacts.some((h,n)=>h.tick===r.contacts[n-1]?.tick&&h.value>0),
     'Amumu.Q':()=>r.dash&&r.stun&&r.travel>d*.8,
     'Amumu.W':()=>r.hits>=2&&r.fields.includes(55)&&r.endedPool,
     'Amumu.E':()=>r.hits&&later('e_tantrum_tar',first),
     'Amumu.R':()=>r.mark&&r.stun&&later('r_cursebandages_tar',first),
     // Rank 1 Light Binding from a zero-AP opponent. Resistances apply
     // multiplicatively with the passive, no new magic shield is expected.
     'Kassadin.P':()=>!r.shield&&Math.abs(r.damageTaken-80*.9/(1+initial.me.mr/100))<.001,
     'Kassadin.Q':()=>r.shield>0&&r.started.q_shield<r.started.q_mis&&later('q_tar',first),
     'Kassadin.W':()=>r.armed&&r.hits>=2&&later('w_tar',first)&&r.clips.includes('spell2')&&r.clips.includes('attack1'),
     'Kassadin.E':()=>r.hits&&r.slow,
     'Kassadin.R':()=>r.hits&&r.stacks&&r.travel>d*.93,
     'Blitzcrank.P':()=>r.shield>0&&r.damageTaken>r.shield&&r.endedShield,
     'Blitzcrank.Q':()=>r.stun&&r.pull>d*.76&&later('q_mis_return',first),
     'Blitzcrank.W':()=>r.haste&&r.travel>200&&r.selfSlow,
     'Blitzcrank.E':()=>r.hits&&r.armed&&r.stun&&r.lift>120,
     'Blitzcrank.R':()=>r.mark&&r.silence&&r.contacts.length===3&&later('r_tar_passive',r.contacts[1].tick)&&later('r_tar',r.contacts[2].tick),
     'Veigar.P':()=>r.ap===1&&later('q_powerup',first),
     'Veigar.Q':()=>r.ap===2&&new Set(r.contacts.map(x=>x.target)).size===2,
     'Veigar.W':()=>r.fields.includes(67)&&r.started.w_cas_green<r.started.w_missile_child&&later('w_aoe_explosion',first),
     'Veigar.E':()=>r.fields.includes(68)&&r.stun&&r.started.e_warning_green<r.started.e_cage_green&&r.started.e_cage_green<first,
     'Veigar.R':()=>r.started.r_charge<r.started.r_mis&&later('r_tar',first)
   };
   check(cases[label](),label+' failed phase check '+JSON.stringify(r))
 }

 async function warm(){
   check(w.description.champions.length===RiftContent.champions.length,'live roster mismatch');
   // The recorded scenarios use Lux as a magic damage source. Their
   // roster can differ from both the level-six exercise and the lobby.
   const lineup=FiveScenes.roster.map(name=>RiftHUD.champions.find(h=>h.key===name.toLowerCase()));
   check(lineup.every(Boolean),'missing hero in the visual scenarios');
   await v.prepareBattle(lineup);
   check(v.fx.extra?.packs.size===5,'five native packs required');
 }
 function trial(i,j,angle){
   v.sceneReset();v.motion.buffer=1.25;v.motion.speed=1;
   const scene=FiveScenes.trial(w,i,j,angle);
   const tick0=w.tick,{a,b,d,initial,hero,label,foe}=scene;
   const draw=tick=>v.render((tick+v.motion.buffer)*ms,1/60,null,false,false);
   v.frameIn(initial,tick0*ms,true);draw(tick0);
   v.locked=false;
   const wide=['Amumu.R','Blitzcrank.R','Nasus.R','Nasus.E','Veigar.E','Veigar.W'];
   const middle=['Nasus.R','Amumu.R','Blitzcrank.R','Amumu.W','Amumu.E'].includes(label)?.14:
     label==='Veigar.E'?.72:['Nasus.E','Veigar.W'].includes(label)?.61:.49;
   const height=label==='Veigar.W'?209:label==='Veigar.E'?25:76;
   v.focus={x:a.x+(b.x-a.x)*middle,y:a.y+(b.y-a.y)*middle-height};
   const width=(wide.includes(label)?(label==='Blitzcrank.R'?1427:1320):Math.max(810,d*.81+484))*v.world.width/1920;
   const paths=new Set(),clips=new Set(),orders=[],samples=[];
   const pack=v.fx.extra.packs.get(hero),mesh=pack.b;
   const result={label,orders,samples,hits:0,projectiles:0,shield:0,stacks:0,ap:0,heal:0,mark:0,damageTaken:0,slow:0,
     stun:0,life:0,maxRadius:0,dash:false,travel:0,pull:0,peak:0,fields:[],used:[],clips:[],
     started:{},contacts:[],silence:0,haste:0,selfSlow:0,lift:0};
   let lastHp=initial.me.hp;
   function feed(t){
     while(scene.n<Math.ceil(t)){
       const f=scene.step(),u=f.units.find(x=>x.seat===i),target=f.units.find(x=>x.seat===foe);
       check(u,label+' no caster');
       for(const ev of f.events){
         if(ev.source?.slot===i&&ev.kind?.Release)orders.push([scene.n,ev.kind.Release]);
         if(ev.kind?.Rejected)throw Error(label+' rejected '+ev.kind.Rejected);
         if(ev.kind==='Hit'){
           if(ev.source?.slot===i){
             result.hits++;
             result.contacts.push({tick:scene.n,target:ev.target.slot,value:ev.value})
           }
           if(ev.target?.slot===i)result.damageTaken+=ev.value;
         }
       }
       for(const z of f.areas)if(z.kind>=10&&!result.fields.includes(z.kind))result.fields.push(z.kind);
       result.heal=Math.max(result.heal,u.hp-lastHp);lastHp=u.hp;
       result.shield=Math.max(result.shield,u.effects.shield,u.effects.magic_shield);
       if(result.shield&&!u.effects.shield&&!u.effects.magic_shield)result.endedShield=true;
       if(u.attack_buff)result.armed=u.attack_buff;
       result.haste=Math.max(result.haste,u.effects.haste-f.tick);
       result.selfSlow=Math.max(result.selfSlow,u.effects.slowed-f.tick);
       result.dash||=u.dash;
       result.ap=Math.max(result.ap,f.me.ap-initial.me.ap);
       result.stacks=Math.max(result.stacks,f.me.stacks);
       result.maxRadius=Math.max(result.maxRadius,u.radius);
       result.life=Math.max(result.life,u.max_hp-initial.me.max_hp);
       result.travel=Math.max(result.travel,Math.hypot(u.pos.x-a.x,u.pos.y-a.y));
       if(target){
         result.silence=Math.max(result.silence,target.effects.silenced-f.tick);
         result.slow=Math.max(result.slow,target.effects.slowed-f.tick);
         result.stun=Math.max(result.stun,target.effects.stunned-f.tick);
         result.pull=Math.max(result.pull,d-Math.hypot(target.pos.x-a.x,target.pos.y-a.y));
         result.mark=Math.max(result.mark,target.marked);
       }
       result.projectiles=Math.max(result.projectiles,f.projectiles.filter(x=>x.owner?.slot===i).length);
       v.frameIn(f,w.tick*ms)
     }
     const slice=draw(t+tick0),f=slice.frame;
     const actor=v.actors.get(i);
     clips.add(actor?.current?.getClip().name??'-');
     for(const k of pack.used){
       paths.add(k);
       result.started[k]??=+t.toFixed(3)
     }
     if(actor?.avatar){
       const active=actor.avatar.mat.map===actor.avatar.active;
       check(active===(v.shown.get(i).radius>80),label+' incorrect avatar');
       if(active)result.avatar=true
     }
     if(label==='Blitzcrank.E')result.lift=Math.max(result.lift,v.fx.extra.lift(foe,f.tick));
     if(label==='Amumu.W'&&t>=50&&!pack.used.has('w_despairpool_tar'))result.endedPool=true;
     for(const bolt of f.projectiles)if(bolt.owner?.slot===i&&bolt.kind?.Spell)
       check(v.fx.drawn.has(bolt),label+' missile not drawn');
     result.peak=Math.max(result.peak,mesh.n);
     check(!mesh.dropped,label+' batch overflow');
     if(scene.frames.includes(t)){
       check(mesh.buf.array.subarray(0,mesh.n*mesh.buf.stride).every(Number.isFinite),label+' invalid geometry');
       samples.push({tick:t,clip:actor?.current?.getClip().name,effects:[...pack.used],verts:mesh.n})
     }
     return f
   }
   function report(){
     result.used=[...paths];result.clips=[...clips];
     check(!v.renderer.getContext().isContextLost(),'context lost');
     verify(scene,result);
     return result
   }
   return {scene,feed,report,width}
 }
 function capture(ctx,x,y,w,h,width){
   const height=h*width/w;
   for(const layer of [v.world,v.glass])
     ctx.drawImage(layer,(layer.width-width)/2,(layer.height-height)/2,width,height,x,y,w,h)
 }
 async function board(i,small=false){
   const W=small?408:704,H=small?223:384,gap=9,pad=small?11:22,top=small?49:73,title=small?29:47;
   const box=document.createElement('canvas'),ctx=box.getContext('2d'),hero=RiftFive.heroes[i];
   box.width=3*W+2*gap+2*pad;box.height=top+5*(title+H+gap)+pad;ctx.fillStyle='#091620';ctx.fillRect(0,0,box.width,box.height);
   function text(value,x,y,px,color){ctx.fillStyle=color;ctx.font='600 '+px+'px "Segoe UI","Microsoft JhengHei",sans-serif';ctx.fillText(value,x,y)}
   text(hero.cn+'   /   '+hero.hero,pad,top*.72,small?24:34,'#efd7a6');
   text('P3.3    /    預驗練習場',box.width-(small?200:277),top*.68,small?15:22,'#83cebf');
   const results=[];
   for(let j=0;j<5;j++){
     const ex=trial(i,j),{scene}=ex,sy=top+j*(title+H+gap);
     const sp=hero.spells[j];text(sp.slot+'     '+sp.name+'    '+sp.en,pad,sy+title*.7,small?17:25,'#d9e8ed');
     for(let t=1;t<=scene.frames[2]+15;t++){
       ex.feed(t);const col=scene.frames.indexOf(t);if(col===-1)continue;
       const x=pad+col*(W+gap),y=sy+title;
       capture(ctx,x,y,W,H,ex.width);ctx.fillStyle='#041016d5';ctx.fillRect(x+8,y+H-27,75,22);
       text('T '+t,x+15,y+H-11,14,'#e0eeef')
     }
     results.push(ex.report());await new Promise(requestAnimationFrame)
   }
   return {results,photo:box.toDataURL(small?'image/jpeg':'image/webp',.94)}
 }
 function avatarLifecycle(){
   const verifyBase=()=>{
     const a=v.actors.get(0);
     check(a.avatar.mat.map===a.avatar.base&&a.root.scale.x===a.baseScale,'Nasus still transformed');
     check(!v.fx.extra.packs.get('Nasus').used.has('r_aura'),'Nasus aura survived reset')
   };
   const normal=trial(0,4);
   for(let t=1;t<=20;t++)normal.feed(t);
   const actor=v.actors.get(0);
   check(actor.avatar.mat.map===actor.avatar.active,'Nasus did not transform');
   const end=[...v.fx.extra.fields.values()].find(a=>a.spec.hero==='Nasus'&&a.spec.slot==='R').area.until;
   for(let t=21;t<=end+4;t+=3)normal.feed(t);
   verifyBase();
   const repeat=trial(0,4);
   for(let t=1;t<=16;t++)repeat.feed(t);
   const transformed=v.actors.get(0);
   check(transformed.avatar.mat.map===transformed.avatar.active,'Nasus failed to transform again');
   trial(0,1).feed(1);
   verifyBase();
   check(transformed.avatar.mat.map===transformed.avatar.base,'pooled Nasus still has avatar texture')
 }
 return {warm,trial,board,capture,avatarLifecycle}
})();
