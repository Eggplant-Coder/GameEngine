// Named base-skin systems only. Slot timers are used for presentation after
// a confirmed event, not to predict any hit, displacement or status.
globalThis.RiftReadyCasts=(()=>{
 const {at,pos,move,angle,heading,bone,towards,forward,dir}=RiftSkillBrush;
 const {yaw,clamp,noise,TAU,RAD}=RiftParticles;
 const seconds=RiftContent.tick_ms/1000;
 const id=x=>x==null?null:x.generation===1?x.slot:x.slot+':'+x.generation;
 const elapsed=(t,start)=>start==null?Infinity:Math.max(0,t-start)*seconds;
 const release=(t,state)=>elapsed(t,state?.release);
 const opacity=(t,life)=>clamp(1-t/life);
 const air=(u,h=80)=>at(u.pos,h);
 const live=(v,k)=>{const u=v.shown.get(k);return u?.hp>0?u:null};
 const active=(a,slot,t)=>a.attack?.slot===slot?elapsed(t,a.attack.tick):Infinity;
 const wind=(state,t)=>state?.finish>t&&state.release==null?
   clamp((t-state.start)/(state.finish-state.start)):null;
 const sockets={head:'C_BUFFBONE_GLB_HEAD_LOC|C_Buffbone_Glb_Head_Loc|head|Head',
   hand:'R_Hand|R_hand',left:'L_Hand|L_hand',tip:'Buffbone_Cstm_Weapon_1|BUFFBONE_GLB_WEAPON_1|Weapon'};
 const unitBasis=(d,w,y,z)=>yaw(heading(d),w,y,z);
 // Use the alpha of authored subtractive decals as a darkening mask in the
 // client's single premultiplied draw stream.
 function shade(g,name,i,p,d,opacity,angle=0){
   const e=g.fx[name][i];
   g.b.quad(e,p.x,p.y,p.z,d,d,angle,[0,0,0,opacity],{ground:true,cover:1,disc:true})
 }
 function socketAxes(actor,name){
   const joint=actor.cueBones.get(name);
   if(!joint)return null;
   const m=joint.matrixWorld.elements,out=[];
   for(const j of [0,4,8]){
     const factor=(j===0?-1:1)/Math.max(.001,Math.hypot(m[j],m[j+1],m[j+2]));
     out.push(m[j]*factor,m[j+1]*factor,m[j+2]*factor)
   }
   return out
 }

 // The authored cable and bandage span local Z. Align their ends with
 // the moving hand/head socket and the current observed missile or victim.
 function cable(g,name,a,b,rope){
   const dx=b.x-a.x,dy=b.y-a.y,dz=b.z-a.z;
   const len=Math.hypot(dx,dy,dz);
   if(len<6)return;
   const d=dir(dx,dz),scale=rope?28:g.fx[name][0].size[0],unit=rope?6:20;
   const v=dy/len,c=Math.hypot(dx,dz)/len;
   const basis=[d.dz*scale,0,-d.dx*scale,-d.dx*v*scale,c*scale,-d.dz*v*scale,dx/unit,dy/unit,dz/unit];
   const mid={x:(a.x+b.x)/2,y:(a.y+b.y)/2,z:(a.z+b.z)/2};
   g.model(name,0,mid,basis,1,.34,{cover:1});
 }
 function bandage(g,from,tip,age,flight){
   const n='q_mis',q=angle(tip);
   cable(g,'q_beam',from,tip,true);
   if(!flight)return;
   g.quad(n,3,pos(tip,-72),203,133,q,.76,.36,{ground:true});
   g.quad(n,6,move(tip,-45),148,262,q-Math.PI/2,1.35,.38);
   g.light(n,13,tip,123,1.48,.36,age*4);
   for(const side of [-1,1])
     g.beam(n,13,move(tip,-171,0,side*16),move(tip,-8,0,side*8),48,1.53,.35,3,age*7);
   g.flecks(n,9,tip,age,49,7,1.09,51)
 }
 function hook(g,from,tip,age,back){
   const n=back?'q_mis_return':'q_mis',dirn=heading(tip);
   cable(g,n,from,tip,false);
   if(!back){
     g.trail(n,11,tip,258,53,1,.8);
     g.model(n,6,move(tip,-63),unitBasis(tip,.57,.57,.97),.95,.31,{mult:true,u:age});
     g.quad(n,14,pos(tip,-77),183,116,angle(tip),.91,.37,{ground:true});
     g.light(n,3,tip,145,.63);
     g.flecks(n,16,move(tip,-42),age,57,9,1,45)
   }else{
     g.light(n,3,tip,118,.83);
     g.flecks(n,11,tip,age,47,6,1.1,31)
   }
   // Open claw in flight and closed fist on the pull.
   const i=back?1:2,s=g.fx[n][i].size[0];
   g.model(n,i,back?move(tip,-21):tip,yaw(dirn+(back?Math.PI:0),s,s,s),1.03,.39,{cover:1})
 }
 function flight(state,shot,name,history,t,view){
   const [hero,slot]=name.split('.'),g=state.packs.get(hero),k=id(shot.owner);
   const p=RiftSpellEffects.flight(shot,history.info(shot),t,at(shot.pos).y+91);
   p.path=history.info(shot)?.path;
   const caster=live(view,k),actor=view.actors.get(k);
   const age=p.age,theta=angle(p);
   g.b.foreground=true;g.birthTime=Math.max(.033,age);
   if(hero==='Amumu'||hero==='Blitzcrank'){
     const rope=hero==='Amumu';
     // Spell1 parks the detached R_hand_grab underground. The wrist stays on the arm.
     const src=caster?bone(actor,at(caster.pos),rope?sockets.head:'R_hand',rope?76:107):null;
     if(src){
       if(rope)bandage(g,src,p,age,true);
       else hook(g,src,p,age,false)
     }else if(rope)g.light('q_mis',13,p,88,1);
     else g.model('q_mis',2,p,unitBasis(p,1.7,1.7,1.7),1,.35,{cover:1})
   }else if(hero==='Kassadin'){
     const n='q_mis';
     g.quad(n,2,move(p,-72),158,254,theta-Math.PI/2,1.39,.39);
     g.model(n,0,p,yaw(age*5,4.25,4.25,4.25),1.07,.41,{mult:true,u:age,cull:true});
     g.model(n,0,move(p,-82),yaw(-age*7,2.85,2.85,2.85),1.07,.41,{mult:true,u:-age,cull:true});
     g.light(n,3,p,148,1.26,.44,age*4);g.light(n,4,p,171,.87,.48,-age*4);
     g.light(n,1,p,71,.81)
   }else if(slot==='Q'){
     const n='q_mis';
     g.trail(n,8,p,282,73,1.2);
     for(const i of [13,14,15])g.trail(n,i,p,302,16,.94,i%2?24:-24);
     g.model(n,9,move(p,-12),unitBasis(p,.55,.56,-1.76),.81,.36,{mult:true,u:age*.82});
     g.model(n,17,p,unitBasis(p,.72,.67,1),.61,.35,{mult:true,v:age});
     g.light(n,2,p,183,1.21);
     g.light(n,4,p,156,1.26,.36,theta);
     g.model(n,11,p,yaw(age*10,1.04,1.25,1.04),1.68,.39,{mult:true,v:-age});
     g.light(n,5,p,72,.97,.34,age*4);
     g.light(n,18,p,174,1.03,.33,theta-Math.PI/2);
     g.light(n,21,p,214,1.27,.41,theta-Math.PI/2);
     g.flecks(n,6,p,age,63,12,1.18,41)
   }else{
     const n='r_mis';
     g.trail(n,11,p,382,159,1.48);
     g.trail(n,0,p,318,74,1.62,23);
     g.quad(n,8,pos(p,-76),222,189,theta,.76,.41,{ground:true});
     g.light(n,6,p,347,1.31);
     g.light(n,1,p,380,1.31,.34,theta);
     g.light(n,13,p,289,1.28,.33,age*14);
     g.light(n,12,p,252,1.51,.35,-age*2);
     g.light(n,10,p,114,1.64,.27,age*7);
     for(const i of [17,19])g.light(n,i,p,202,.85,.4,age*3+i);
     g.flecks(n,5,p,age,109,12,1.18,83)
   }
   g.b.foreground=false;g.birthTime=.25
 }
 function field(g,a,t,ally){
   const {area:z,spec}=a,r=z.radius,d=2*r,p=at(z.center,14),age=elapsed(t,a.start),left=(z.until-t)*seconds;
   if(left<=0)return;
   const ramp=clamp((age+.052)/.28)*clamp(left/.26);
   if(spec.hero==='Nasus'&&spec.slot==='E'){
     const n='e_spiritfire',k=ramp;
     g.floor(n,7,p,d*1.25,1.45*k,.38);
     shade(g,n,1,p,d*1.027,1.38*k);
     g.floor(n,0,p,d*1.027,.95*k,.38);
     g.floor(n,6,p,d*1.02,.52*k,.34);
     g.floor(ally?'e_green_ring':'e_red_ring',0,p,d,1.07*k);
     for(const [i,size,h]of [[2,r/107,2.26],[4,r/145,1.98],[3,r/260,1.3]])
       g.model(n,i,p,yaw(age*(i===2?.22:-.37),size,h,size),1.19*k,.39,{mult:true,u:age*.32,v:-age*.59});
     g.flecks(n,11,p,age,r*.94,30,1.3*k,115);
     if(age<.24){
       const w=age/.24;
       g.floor('e_warning',1,p,d,1-w,.34);
       g.model('e_cas_tar',4,p,yaw(w*3,18,3,18),.88*(1-w),.38)
     }else if(age<.71){
       const k=(age-.24)/.47;
       for(const side of [-1,0,1]){
         const top={...p,x:p.x+side*104,y:p.y+266};
         g.quad(n,9,top,705,193,Math.PI/2,1.9*(1-k),.37)
       }
       g.floor(n,5,p,d,1.13*(1-k),.34)
     }
   }else if(spec.hero==='Nasus'){
     const n='r_aura',k=ramp;
     const disk={ground:true,disc:true,mult:true};
     shade(g,n,0,p,d*1.21,2.04*k);
     shade(g,n,4,p,d*.91,.38*k,age*.2);
     g.quad(n,6,p,d*.99,d*.99,age*.2,1.28*k,.41,disk);
     g.quad(n,5,p,d*.97,d*.97,-age*.9,.39*k,.3,disk);
     g.model(n,1,p,yaw(age*2,r/2.75,192,r/2.75),1.12*k,.39,{mult:true,v:age});
     g.model(n,3,pos(p,48),yaw(age*2.65,3.4,2.4,3.4),.68*k,.34);
     g.flecks(n,8,p,age,r*.95,30,2.27*k,135)
   }else if(spec.hero==='Amumu'){
     const n='w_despairpool_tar';
     g.floor(n,1,p,d*1.31,.82*ramp);
     g.floor(n,5,p,d*1.06,.55*ramp,.42,age*.13);
     g.floor(n,2,p,d*.84,.85*ramp,.52,-age*.46);
     for(let j=0;j<3;j++){
       const phase=(age*.66+j/3)%1,x=r/10*phase;
       g.model(n,11,p,yaw(phase,x,1,x),.93*ramp*(1-phase),.27)
     }
     g.model(n,13,p,yaw(age*.32,r/75,1,r/75),1.07*ramp,.38,{mult:true,u:age});
     g.model(n,10,p,yaw(-age*.74,r/2.6,80,r/2.6),1.27*ramp,.46,{mult:true,u:age*.4});
     for(let j=0;j<7;j++){
       const k=(age*1.5+noise(j))%1,rad=r*(.26+.61*noise(j+9)),a=TAU*noise(j+5);
       const spot=move({...p,dx:Math.cos(a),dz:Math.sin(a)},rad);
       g.model(n,0,spot,yaw(a,.34+.36*k,.38,.34+.36*k),ramp*opacity(k,1),.37)
     }
     g.flecks('w_despair_buf',0,pos(p,42),age,58,12,1.04,77)
   }else if(spec.slot==='W'){
     const n=ally?'w_cas_green':'w_cas_red',k=clamp(1-left/1.221);
     g.floor(n,ally?6:7,p,d*1.35,.96);
     g.floor(n,ally?7:10,p,d*1.3,1.81);
     g.floor(n,ally?10:11,p,d*1.17,.95,.44,-k*2);
     g.floor(n,12,p,d*(1-k)*1.36,.83,.37);
     g.flecks(n,0,p,t*seconds,r*.9,22,1.06,182);
     g.flecks(n,2,p,t*seconds,r*.85,22,1.22,292);
     const remaining=Math.max(0,left-seconds);
     for(let i=0;i<16;i++){
       const h=(remaining*485+801*noise(73+i))%641;
       const bit={x:p.x+(noise(i)-.5)*83,y:p.y+h,z:p.z+(noise(21+i)-.5)*82};
       g.quad(n,0,bit,9+11*noise(i),21,age+i,1.28,.3)
     }
     if(remaining<.29){
       const h=Math.min(1160,-remaining*g.fx[n][9].velocity[1]);
       const top=pos(p,26+h),spark='w_missile_child';
       g.quad(n,3,pos(top,240),226,606,0,1.05,.3);
       g.quad(n,ally?8:4,top,192,305,0,1.06,.33);
       g.quad(n,1,pos(top,71),144,336,0,1.4,.28);
       g.quad(n,ally?4:5,pos(top,215),621,3872,0,1.43,.3);
       g.model(spark,2,top,[7,0,0,0,0,7,0,21,0],1.11,.32);
       g.light(spark,1,top,165,1.07,.35,age);
       g.flecks(spark,0,top,age,94,25,1.26,166)
     }
   }else{
     const rule=spec.def.effects[0].basic_effects[0].CreateArea;
     const delay=rule.shape.Ring.delay_ms/1000;
     const active=rule.duration_ms/1000-left;
     const n=ally?'e_cage_green':'e_cage_red',warning=ally?'e_warning_green':'e_warning_red';
     const s=r/397,k=clamp((active+.04)/.19)*clamp(left/.32);
     g.model(warning,0,p,yaw(0,s,1,s),1.19*clamp(left/.32),.38);
     if(active<0){
       g.floor(warning,1,p,d*1.11,.86);
       g.flecks(warning,ally?2:3,p,t*seconds,r,22,.9,68);
       if(ally)g.floor(warning,4,p,d*clamp(1+active/delay),.08,.33,age*1.7);
       return
     }
     const child=n+'_child';
     for(let j=0;j<5;j++){
       const idx=j+(ally?2:9),theta=-g.fx[n][idx].angle[1]*RAD;
       const basis=yaw(theta,s,k,s);
       g.model(n,idx,p,basis,1,.39,{cover:1});
       g.model(child,0,p,basis,.75*k,.37);
       g.model(child,6,p,basis,.42*k,.37);
       const cap={x:p.x-277*basis[0]+199*basis[6],y:p.y+240*k,z:p.z-277*basis[2]+199*basis[8]};
       g.light(child,9,cap,112,4.02*k,.23);
       g.light(child,10,cap,94,2.52*k,.31)
     }
     g.model(n,ally?11:1,p,yaw(age*.32,s,1,s),1.18*k,.39);
     g.model(n,ally?8:2,p,yaw(age*.64,r/11,14*k,r/11),.71*k,.42,{mult:true,u:age*.21});
     g.model(n,ally?9:3,p,yaw(-age*.78,r/11,15*k,r/11),.63*k,.5,{mult:true,v:-age*.17});
     g.floor(n,ally?7:14,p,d*1.09,.61*k,.41,age*.17);
     g.flecks(n,ally?0:7,p,t*seconds,r*.91,25,.83*k,176)
   }
 }
 function body(g,a,u,p,actor,t,v){
   const s=t*seconds,mid=pos(p,90),hand=bone(actor,p,sockets.hand,105),arm=bone(actor,p,sockets.left,100);
   const tip=bone(actor,p,sockets.tip,127);
   const q=release(t,a.Q),w=release(t,a.W),e=release(t,a.E),r=release(t,a.R);
   const q0=wind(a.Q,t),e0=wind(a.E,t),r0=wind(a.R,t);
   if(a.hero==='Nasus'){
     const swing=active(a,'Q',t);
     if(elapsed(t,a.siphon)<.68){
       const k=elapsed(t,a.siphon)/.68;
       g.flecks('p_lifesteal',0,p,s,71,17,2.43*(1-k),189);
       for(const side of [-1,1]){
         const center=move(mid,0,k*61,side*(47-14*k));
         g.quad('p_lifesteal',1,center,101,271,0,1.47*(1-k),.32);
         g.light('p_lifesteal',0,center,53,1.44*(1-k))
       }
     }
     if(u.attack_buff==='Q'||swing<.19){
       const n='q_buf';
       g.model(n,0,tip,yaw(s*3,8,8,8),1.04,.3,{mult:true,v:s*.57});
       g.light(n,1,tip,225,1.46);
       g.light(n,2,hand,144,.81);
       if(q<.28)g.light(n,4,tip,242,opacity(q,.28));
       if(swing<.18)g.model('q_wpn_trail',0,p,yaw(heading(p)-1+swing*7,.63,.73,.72),1.14*opacity(swing,.18),.27)
     }
     if(wind(a.W,t)!=null||w<.23){
       g.light('w_glowy_hands',1,arm,136,1.09);
       g.model('w_glowy_hands',0,arm,yaw(s*4,8,8,8),.87,.45)
     }
     if(e0!=null)g.beam('e_staff_swirl',0,hand,tip,69,e0);
     if(u.radius>g.baseRadius){
       for(const h of [hand,arm]){
         g.model('r_handglow',0,h,yaw(s*2,7.4,7.4,7.4),1.03,.33);
         g.light('r_handglow',1,h,132,.77)
       }
       if(r<.75){
         const k=r/.75;
         g.quad('r_transform',1,{...mid,x:mid.x+112,y:mid.y+346},524,1196,-.28,2.11*(1-k*k),k);
         g.floor('r_transform',4,p,492,1.18*(1-k),.34,-k*2);
         g.burst('r_transform',[5,6,8],mid,k,205,.52);
         g.model('r_transform',0,mid,yaw(s*3,3.1,5.5,3.1),.8*(1-k),.36)
       }
     }
   }else if(a.hero==='Amumu'){
     const head=bone(actor,p,sockets.head,76);
     if(q<1.5&&a.Q.hit!=null){
       const victim=live(v,a.Q.dst);
       if(victim&&u.dash){
         const dst=air(victim);
         bandage(g,head,dst,q,false);
         g.model('q_fly',0,head,yaw(s*7,9,12,9),.98,.36)
       }
     }
     if(e0!=null||e<.52){
       const k=e0!=null?e0*.24:.24+.76*e/.52,n='e_tantrum_cas',fade=1-k*k;
       g.floor(n,9,p,583,.65*fade);
       g.model(n,1,pos(p,54),yaw(-k*9,10+15*k,16,10+15*k),1.12*fade,.36);
       g.model(n,15,pos(p,33),yaw(2-k*6,13+18*k,22,13+18*k),fade,.47);
       g.model(n,0,mid,yaw(heading(p)-k*6,2,1.95,2),.38*fade,.34);
       g.model(n,6,p,yaw(0,3.91*k,2.2,3.91*k),.74*fade,.3);
       for(let j=0;j<9;j++){
         const phi=TAU*j/9+k*3.6;
         const edge=move({...p,dx:Math.sin(phi),dz:Math.cos(phi)},210*k,37);
         g.quad(n,4,edge,194,148,phi,.87*fade,k)
       }
       if(e<.39)g.burst(n,[4,5,8,10,11,13,14],pos(p,27),e/.39,279,1.06)
     }
     if(r0!=null)g.light('r_body_cas',2,mid,244,r0);
     if(r<2.06){
       const n='r_cursebandages_cas',k=r/2.06,expand=.28+.72*clamp(r/.18),fade=opacity(r,.92);
       g.floor(n,21,p,1130,fade);
       g.model(n,16,p,yaw(0,2.15,1,2.15),.95*fade,.33);
       g.floor(n,37,p,1130,.96*(1-k),.43);
       g.floor(n,5,p,1140,1.87*opacity(r,1.19),.41);
       if(r<.3)g.floor(n,39,p,1130,opacity(r,.3),.35);
       g.model(n,26,p,yaw(-k,8.4*expand,1,8.4*expand),1.26*clamp((1-k)*2),.28);
       for(let j=0;j<22;j++){
         const theta=j*TAU/22-k*.34,dir={...p,dx:Math.sin(theta),dz:Math.cos(theta)};
         g.quad(n,23,move(dir,539*expand,22),66,98,theta,clamp((1-k)*1.46),.31)
       }
       g.model(n,38,p,yaw(k*.7,7.46,1,7.46),.56*fade,.31);
       g.model(n,3,p,yaw(-k*2,6.3*expand,1,6.3*expand),1.12*fade,.53);
       g.floor(n,40,p,1116,fade,.35);
       g.light(n,11,mid,241,.53*fade);
       g.flecks(n,17,p,s,548,46,1.4*fade,207);
       if(r<.4)g.burst(n,[1,17,24,32],mid,r/.4,372,.55)
     }
   }else if(a.hero==='Kassadin'){
     const powered=u.attack_buff==='W'||active(a,'W',t)<.2;
     // KassadinBladeFX and NetherBlade bind the blade's origin to the
     // same right-hand socket. The local +Y axis runs down the blade.
     const n=powered?'w_buf':'idle_blade';
     const axes=socketAxes(actor,'BUFFBONE_GLB_WEAPON_1')??forward(p,1);
     const blade={x:tip.x+axes[3]*66,y:tip.y+axes[4]*66,z:tip.z+axes[5]*66};
     g.model(n,0,tip,axes,1,.41,{mult:true,u:s*.72,cover:1});
     g.model(n,powered?5:2,tip,axes,.42,.35);
     if(powered){
       g.model(n,1,tip,axes,1.06,.41,{mult:true,v:-s});
       g.light(n,3,blade,121,.91);g.flecks(n,4,blade,s,85,13,1.21,85)
     }else g.light(n,1,blade,126,.8);
     if(u.effects.magic_shield>0){
       const k=elapsed(t,a.shield);
       g.model('q_shield',0,mid,yaw(s*2.74,108,112,108),1.15,.33,{cull:true});
       g.light('q_shield',4,mid,257,.83,.33,s);
       g.model('q_shield',1,mid,yaw(-s*2,9.1,9.1,9.1),.92,.42,{mult:true,u:s*.51,cull:true});
       g.light('q_shield',4,mid,233,.43,.36,-s);
       if(k<.21)g.light('q_shieldon',2,hand,147,opacity(k,.21))
     }
     if(e0!=null||e<.58){
       const k=e0!=null?e0*.13:.13+.87*e/.58,exp=clamp(.11+k*2.36);
       const phi=heading(a.E.face);
       const origin=pos(a.E.from,-29);
       for(const j of [1,3])g.model('e_cas',j,origin,yaw(phi,exp,.9,exp),
         (1-k*k)*(j===1?1.21:1.81),.34,{mult:true,u:s*.7});
       if(e<.38){
         const x=clamp(e/.24),distance=90+458*x;
         for(let j=-15;j<=15;j++){
           const theta=phi+j*.049,front=move({...origin,dx:Math.sin(theta),dz:Math.cos(theta)},distance-24*noise(j));
           g.model('e_cas',0,front,yaw(theta+Math.PI/2,1.55,2.6,6.9),(1-k)*1.14,.32);
           if(j%5===0)g.beam('e_cas',2,origin,front,57,2.53*(1-k))
         }
       }
       g.model('e_buf',2,hand,yaw(phi,29,29,29),.78*opacity(k,.6),.34)
     }
     if(r<.52){
       const k=r/.52,n='r_appear';
       g.model(n,5,pos(p,19),yaw(-k*2,1.66,1,1.66),1.02*(1-k),.39);
       g.burst(n,[0,1,3,6],mid,k,187,.76);
       const orb=9.85*(1-k*.76);
       g.model(n,2,mid,yaw(s*4,orb,orb,orb),1-k,.42,{mult:true,v:s,cull:true});
       g.light(n,4,mid,245,1.5*(1-k),.38)
     }
   }else if(a.hero==='Blitzcrank'){
     const grip=hand;
     if(q0!=null)g.flecks('q_cas',0,grip,s,73,8,.83,151);
     if(a.Q?.hit!=null&&elapsed(t,a.Q.hit)<.69){
       const victim=live(v,a.Q.dst);
       if(victim&&victim.effects.stunned>t&&Math.hypot(victim.pos.x-p.x,victim.pos.y-p.z)>u.radius+victim.radius+15){
         const dst=air(victim,96);
         hook(g,grip,{...dst,...towards(grip,dst)},q,true)
       }
     }
     if(u.effects.shield>0){
       const k=elapsed(t,a.shield),n='p_shield_01';
       g.model(n,0,mid,yaw(s*1.2,14,14,14),1.18,.39,{cull:true});
       // The grid's U coordinate follows local X. Map it to three
       // perpendicular axes so the lines cross on the round shell.
       const r=13.8;
       const grids=[yaw(-s*.9,r,r,r),[0,r,0,0,0,r,r,0,0],yaw(-s*.9+Math.PI/2,r,r,r)];
       for(const [j,basis] of grids.entries()){
         const e=g.fx[n][j+1],tint=g.b.ramp(e.lookup,.16+.19*clamp(k/.3));
         g.b.model(e,mid.x,mid.y,mid.z,basis,tint,{cull:true});
         g.used.add(n)
       }
       if(k<.33)g.burst('p_cas_shield',[4,6,7],mid,k/.33,165)
     }
     if(w<5&&u.effects.haste>t){
       g.floor('w_buf',0,p,249,.83,.33);
       g.light('w_buf',9,mid,173,.93);
       for(let j=0;j<15;j++){
         const k=(s*3.5+noise(j+37))%1;
         const point=move(mid,-62-k*155,108*noise(j+5)-36,153*(noise(j)-.5));
         g.quad('w_buf',8,point,86+75*noise(j),11,angle(p),Math.sin(k*Math.PI)*1.17,.29)
       }
       for(const side of [-1,1]){
         const from=move(mid,-69,90,side*66);
         g.flecks('w_overdrive_01',side>0?1:0,from,s,68,10,1.11,153);
         g.beam('w_buf',side>0?6:7,from,move(from,-197,25),50,.78)
       }
       if(w<.4)g.model('w_buf',3,mid,forward(p,8.3,7,8.3),1.43*opacity(w,.4),.34)
     }
     if(u.attack_buff==='E'||active(a,'E',t)<.17){
       for(const h of [hand,arm]){
         g.light('e_buf',2,h,169,1.11);g.light('e_buf',5,h,157,.92);
         g.quad('e_buf',0,h,124,153,s*6,1.06);
         g.flecks('e_buf',1,h,s,85,12,1.15,72)
       }
     }
     if(r0!=null)g.light('r_cas',2,mid,328,r0);
     if(r<.74){
       const n='r_cas',k=r/.74,exp=.33+.67*clamp(r/.18),amp=1-k*k;
       g.floor(n,24,p,1136,.45*amp);
       for(let j=0;j<5;j++){
         const a=TAU*j/5+Math.floor(r*17)*.7;
         g.model(n,17,pos(p,19),yaw(a,8*exp,1,5.29*exp),1.54*amp,.42,{mult:true,u:r*3});
         const outer=move({...p,dx:Math.sin(a),dz:Math.cos(a)},522*exp,32);
         g.beam(n,21,mid,outer,87,1.4*amp,.38,16,s*12+j)
       }
       for(let j=0;j<10;j++){
         const theta=j*TAU/10+Math.floor(r*13)*.41;
         const center=move({...p,dx:Math.sin(theta),dz:Math.cos(theta)},302*exp,24);
         g.quad(n,21+j%2,center,199,559*exp,theta,1.38*amp,(r*14+noise(j))%1,{ground:true});
         g.quad(n,15,center,167,154,theta,amp,.18+((k+j*.14)%1)*.78,{ground:true})
       }
       g.model(n,6,p,yaw(-k*2,2.04*exp,1,2.04*exp),.43*amp,.38);
       g.model(n,20,p,yaw(0,4.46*exp,1,4.46*exp),.59*amp,.41);
       for(const j of [21,22,23]){
         const scale=552-(j-21)*41;
         g.model(n,j,p,yaw(s*(j%2?4:-4),scale*exp,119,scale*exp),.83*amp,.36,{mult:true,u:r*4})
       }
       g.floor(n,4,p,1175*exp,.9*amp,.34);
       g.light(n,2,mid,296,.73*amp);g.flecks(n,19,p,s,542,22,amp,97);
       if(r<.38)g.burst(n,[2,4,5,8,12,15,16,25],mid,r/.38,305)
     }
   }else if(a.hero==='Veigar'){
     g.light('idle_staff',1,tip,83,.69,.4,s*.81);
     if(elapsed(t,a.gained)<.55)g.burst('q_powerup',[0,1,2,3,4],mid,elapsed(t,a.gained)/.55,134);
     if(q0!=null)g.light('q_cas',2,tip,133,q0);
     if(wind(a.W,t)!=null)g.light('w_cas_01',2,tip,186,.88,.33,s*2);
     if(r0!=null){
       g.light('r_cas',0,tip,193,.87*r0);
       g.light('r_cas',1,tip,151,1.37*r0);
       g.flecks('r_charge',4,tip,s,112,23,r0,155)
     }
   }
 }
 const impacts={
   Nasus:{Q:['q_tar',0,1,3,4,5,7,8],E:['e_tick_tar',0,1],basic:['aa_tar',0,1]},
   Amumu:{E:['e_tantrum_tar',3,6,7],Q:['q_tar',1,3,4,5,6,8],R:['r_buf_tar_01',1,4,7,8,11],
     basic:['p_shred_hit',0,1],W:['w_tar',0,2,3,4]},
   Kassadin:{vanish:['r_vanish',0,1,4],W:['w_tar',1,3],Q:['q_tar',0,1,3,4],E:['e_tar',1]},
   Blitzcrank:{Q:['q_mis_return',3,4,5,6,7],E:['e_tar_1',0,2,3,4,5,9,11],
     bolt:['r_tar_passive',2,3],R:['r_tar',0,1,2,3,5,6]},
   Veigar:{Q:['q_tar',0,1,2,3,4,5,6,7],R:['r_tar',0,1,3,4,5,6,7,8,9,11,12,13,18,19]}
 };
 function impact(g,ev,t){
   const {hero,slot,p}=ev,k=elapsed(t,ev.start)/ev.life;
   const line=impacts[hero]?.[slot];
   if(line)g.burst(line[0],line.slice(1),p,k,slot==='R'?187:109,1.03);
   if(hero==='Blitzcrank'&&slot==='bolt'){
     const n='r_tar_passive',fade=opacity(k,.78);
     const center={x:p.x+136,y:p.y+274,z:p.z};
     g.quad(n,5,center,104,604,-.47,1.36*fade,k);
     g.quad(n,7,center,171,604,-.47,fade,k);
     g.model(n,6,pos(p,-64),yaw(k*5,.55,.36,.55),1-k,.35)
   }
   if(hero==='Veigar'&&slot==='fall'){
     const n=ev.ally?'w_aoe_explosion':'w_aoe_explosionred',d=ev.r*2;
     g.floor(n,0,p,d,1-k,.37,k*1.2);
     g.floor(n,20,p,d*1.18,.88*(1-k),.37);
     if(ev.ally){
       const ray={...p,x:p.x+48,y:p.y+235};
       g.quad('w_cas_green',4,ray,651,3996,-.19,1.77*opacity(k,.29),.28);
       g.floor(n,19,p,d,1.26*opacity(k,.67),.25);
       g.light(n,4,pos(p,39),267,1.42*opacity(k,.61));
       g.light(n,11,pos(p,54),336,1.5*opacity(k,.62))
     }
     g.light(n,ev.ally?8:2,pos(p,49),304,1-k);
     g.burst(n,ev.ally?[1,2,3,5,6,7,9,10,11,12,18]:[6,7,8,9,10,12,13,14,17,18],pos(p,37),k,ev.r,1.32)
   }
   if(hero==='Amumu'&&slot==='E')g.model('e_tantrum_tar',0,p,yaw(3*k,1.07,.71,1.07),1-k,.46);
   if(hero==='Nasus'&&slot==='Q'){
     g.model('q_tar',2,p,yaw(5*k,.38,.33,.38),1-k,.33);
     g.light('q_tar',1,p,249,1.22*(1-k),.4);
     g.quad('q_tar',4,p,339,219,.13,1.53*(1-k),.35);
     g.light('q_tar',7,p,289,1.31*(1-k),.33)
   }
   if(hero==='Nasus'&&slot==='E'){
     g.light('e_armorshred',5,p,121,.79*(1-k));
     g.quad('e_armorshred',2,p,61,67,0,opacity(k,.87),.35)
   }
   if(hero==='Kassadin'&&slot==='Q')g.light('q_tar',4,p,245,1.4*(1-k),.35,.29);
   if(hero==='Kassadin'&&slot==='vanish'){
     const r=1.22*(1-k);
     g.model('r_vanish',2,p,yaw(k*5,r,r,r),.96*(1-k),.36)
   }
   if(hero==='Kassadin'&&slot==='W'){
     g.model('w_tar',0,p,yaw(k*3,6.7,1,10.1),1-k,.33);
     g.model('w_tar',2,p,yaw(k*3,.92,.93,.92),1.36*(1-k),.33)
   }
   if(slot==='Q'||hero==='Kassadin'&&slot==='W'){
     const fade=opacity(k,.63);
     g.b.foreground=true;
     if(hero==='Nasus'){
       g.light('q_tar',1,p,228,.94*fade,.35);
       g.quad('q_tar',4,p,456,319,.54,1.77*fade,.34);
       g.light('q_tar',7,p,315,1.47*fade,.35)
     }else if(hero==='Veigar'){
       g.light('q_tar',1,p,228,1.42*fade,.34);
       g.light('q_tar',3,p,302,1.71*fade,.29)
     }else if(hero==='Kassadin'&&slot==='W')g.light('w_tar',3,p,287,1.61*fade,.32,.53);
     g.b.foreground=false
   }
 }
 function status(view,fx,k,u,m,t){
   const mid=air(u,85),base=air(u,11),s=t*seconds;
   if(m.wither){
     const g=fx.packs.get('Nasus'),dt=elapsed(t,m.wither.start),left=(u.effects.slowed-t)*seconds;
     if(g&&left>0){
       const n='w_tar',a=clamp(left/.33);
       g.floor(n,1,base,377,1.4*a);
       g.floor('w_runes',0,base,123,.65*a,.35,s*.93);
       if(dt<.33)g.light(n,4,mid,333,1.26*opacity(dt,.33),.28);
       g.light(n,5,pos(mid,124),93,1.38*a,Math.min(1,dt/.9));
       g.flecks(n,2,base,s,91,11,a,131);
       if(dt<.48)g.burst(n,[2,3,4,6,7],mid,dt/.48,154)
     }
   }
   if(m.curse){
     const g=fx.packs.get('Amumu'),n='p_shred_maintain';
     if(g){
       g.floor(n,0,base,211,.93,.35,s*.55);
       g.floor(n,3,base,168,.92,.34,-s*.61);g.flecks(n,4,base,s,85,9,.94,81)
     }
   }
   if(m.root){
     const g=fx.packs.get('Amumu'),a=clamp((m.root.until-t)*seconds/.19);
     if(g){
       g.model('r_cursebandages_tar',0,mid,yaw(s*.43,10,51,10),1.16*a,.37);
       g.model('r_buf_tar_01',0,mid,yaw(-s*.54,8.5,37,8.5),1.12*a,.47);
       g.light('r_buf_tar_01',1,mid,214,.86*a)
     }
   }
   if(m.punch){
     const actor=view.actors.get(k);
     if(actor?.seen===view.frameNo)actor.root.position.y=base.y-11+fx.lift(k,t)
   }
 }
 function draw(fx,f,history,drawn){
   const v=fx.view,t=f.tick,visible=(p,r=500)=>v.effectVisible({x:p.x,y:p.z},p.y,r);
   for(const record of fx.fields.values()){
     const g=fx.packs.get(record.spec.hero),z=record.area;
     if(g&&visible(at(z.center),z.radius+450))field(g,record,t,z.team===v.team)
   }
   for(const [k,a]of fx.actors){
     const u=live(v,k),actor=v.actors.get(k),g=fx.packs.get(a.hero);
     if(!g||!u||!actor?.root.visible||actor.seen!==v.frameNo)continue;
     g.baseRadius=fx.radius.get(a.hero);
     body(g,a,u,{...at(u.pos),...a.face},actor,t,v)
   }
   for(const [k,m]of fx.marks){
     const u=live(v,k);if(u&&visible(air(u)))status(v,fx,k,u,m,t)
   }
   for(const shot of f.projectiles){
     const name=shot.kind?.Spell?.join('.');
     if(!RiftFive.missiles.includes(name)||!fx.has(shot.kind.Spell[0]))continue;
     drawn.add(shot);
     if(visible(at(shot.pos),1160))flight(fx,shot,name,history,t,v)
   }
   for(let i=fx.pulses.length-1;i>=0;i--){
     const ev=fx.pulses[i];
     if(elapsed(t,ev.start)>=ev.life){fx.pulses.splice(i,1);continue}
     const g=fx.packs.get(ev.hero);
     if(g&&t>=ev.start&&visible(ev.p))impact(g,ev,t)
   }
   return fx.fields.size
 }
 return {draw}
})();
