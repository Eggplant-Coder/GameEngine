// Champions, impact poses and buffs. Numbers indexing an emitter refer to
// its index in the named native system, preserving its material and colors.
globalThis.RiftRosterBody=(()=>{
  const {yaw,clamp,noise,TAU,RAD}=RiftParticles;
  const {at,move,pos,heading,angle,bone,towards,forward,between,dir}=RiftSkillBrush;
  const dt=RiftContent.tick_ms/1000;
  const age=(n,t)=>n==null?Infinity:(t-n)*dt;
  const released=(a,t)=>age(a?.released,t);
  const fade=(x,d)=>x>=0&&x<d?1-x/d:0;
  const wind=(a,t)=>a&&a.end>a.start&&t<=a.end&&(a.released==null||a.released===a.start)?
    clamp((t-a.start)/(a.end-a.start)):null;
  const owner=(v,k)=>v.shown.get(k);
  const awake=u=>u?.hp>0;
  const basic=(a,k,t)=>a.basic?.slot===k?age(a.basic.tick,t):Infinity;
  const kit=new Map(RiftContent.abilities.map(h=>[h.key,h.spells]));
  const duration=(h,i,k)=>kit.get(h)[i].effects.find(d=>d.key===k).duration_ms/1000;

  function ashe(g,a,p,model,u,f){
    const t=f.tick,time=t*dt,bow=bone(model,p,'Bow_01|L_hand');
    const q=released(a.Q,t),isSelf=u.seat===f.seat;
    if(isSelf&&f.me.focus>=4&&f.me.stance<=t){
      g.light('q_ready',2,bow,87,.9);
      g.flecks('q_ready',4,bow,time,51,6,.6,47)
    }
    const active=isSelf?f.me.stance>t:q<duration('ashe',1,'focus');
    if(active){
      g.light('q_buf',0,bow,148,1.05);
      for(const [i,tag]of [[2,'Bow_03'],[3,'Bow_05']])g.light('q_buf',i,bone(model,p,tag),82,1.03);
      g.flecks('q_buf',1,bow,time,59,11,.9,42);
      if(q<.28)g.burst('q_buf_attack',[0,2],bow,q/.28,121)
    }
    const r=wind(a.R,t);
    if(r!=null)g.light('r_mis',10,bow,175,.34+r)
  }

  const bladeTip=new THREE.Vector3();
  function garen(g,a,p,model,u,f){
    const t=f.tick,q=released(a.Q,t),w=released(a.W,t),r=wind(a.R,t);
    // Buffbone_Glb_Weapon_1 coincides with R_Hand. The last vertex fully
    // weighted to Weapon is 2.065733 units along its local Y in the GLB.
    const tip=model.weapon?.localToWorld(bladeTip.set(0,2.065733,0))??bone(model,p,'Weapon');
    const mid=pos(p,93);
    if(age(a.regen,t)<.7&&u.hp<u.max_hp){
      const spark=g.fx.p_heal[0];
      for(let i=0;i<spark.rate;i++){
        const x=(t*dt/spark.life+i/spark.rate)%1,theta=i*2.4;
        const q=move(p,Math.cos(theta)*52,31+149*x,Math.sin(theta)*66);
        const amp=g.b.ramp(spark.lookup,x)[3];
        g.quad('p_heal',0,q,95,34,Math.PI/2,2.7*amp,x)
      }
      g.quad('p_boost',0,mid,39,111,.05,.54,.36);
      if(u.moving.x||u.moving.y)g.beam('p_boost',1,mid,move(mid,-94),49,.65)
    }
    const swing=basic(a,'Q',t);
    if(u.garen_q_active||swing<.17){
      const hand=bone(model,p,'R_Hand'),k=swing<.17?1-swing/.17:1;
      g.light('q_cas_sword',1,tip,148,1.29*k);
      g.beam('q_cas_sword',0,hand,tip,96,1.48*k);
      g.beam('q_cas_sword',1,hand,tip,68,1.31*k);
      g.light('q_cas_sword',3,tip,100,.86*k);
      g.flecks('q_cas_sword',1,tip,t*dt,38,5,.52,50);
      if(q<.24)g.burst('q_cas',[0,1,3],hand,q/.24,104,.41)
    }
    if(swing<.26){
      const k=swing/.26;
      g.model('q_sword_trail',0,mid,yaw(heading(p)+k*2-.9,.37,.39,.39),fade(swing,.26),.35);
      g.light('q_sword_swipe_blur',0,tip,208,fade(swing,.26))
    }
    if(w<.57||w<1.4&&u.effects.shield>0){
      const k=clamp(w/.58);
      g.model('w_cas',0,mid,yaw(w*1.7,2.55,3.18,2.55),1-k*.63,.32);
      g.burst('w_cas',[1,2,3],mid,k,174,.84)
    }
    if(w<duration('garen',2,'reduction')){
      const k=clamp(w/duration('garen',2,'reduction'));
      g.floor('w_buff',1,pos(p,9),260,.61,k);
      g.floor('w_buff',0,pos(p,8),343,.43,k);
      for(const [n,b]of [['w_shoulder_l','L_Shoulder|L_Clavicle'],['w_shoulder_r','R_Shoulder|R_Clavicle']])
        g.light(n,1,bone(model,p,b,159),80,.76,k)
    }
    if(r!=null){
      g.quad('r_cas',0,mid,182,389,0,.6+r,r);
      g.floor('r_cas',1,pos(p,11),373,.87,r);
      g.light('r_cas',1,tip,158,r)
    }
  }

  function yi(g,a,p,model,u,f,v){
    const t=f.tick,now=t*dt,q=released(a.Q,t),e=released(a.E,t),r=released(a.R,t);
    const tip=bone(model,p,'Buffbone_Cstm_Sword4_Loc|Buffbone_Glb_Weapon_1|Sword');
    const start=bone(model,p,'Buffbone_Cstm_Sword1_Loc|Sword');
    const mid=pos(p,96);
    if(q<.29){
      const k=q/.29,center=pos(a.Q.origin,92);
      g.light('q_cas',1,center,128+51*k,1.84*fade(q,.29),.39);
      g.light('q_cas',0,center,134,1.47*(1-k),.36);
      const target=owner(v,a.Q.target);
      if(awake(target)){
        const end=at(target.pos,77),d=towards(center,end);
        const head=move({...center,...d},Math.hypot(center.x-end.x,center.z-end.z)*k);
        g.beam('q_mis',4,center,head,42,1.18*(1-k));
        g.quad('q_mis',3,head,18,126,angle(d)-Math.PI/2,1.4*(1-k))
      }
    }
    if(model?.trigger?.vanish||!model?.root.visible)return;
    if(a.stack===3){
      g.light('p_tar',1,tip,55,.55);
      g.beam('p_tar',0,start,tip,24,.48)
    }
    if(age(a.double,t)<.31){
      const k=age(a.double,t)/.31;
      g.model('p_trail_1',0,pos(p,20),yaw(heading(p)+k*2-.7,.54,.62,.56),1.29*(1-k),k)
    }
    if(model.trigger?.anim==='channel'&&model.trigger.sustained){
      const elapsed=age(model.trigger.start,t);
      g.model('w_buf',1,mid,yaw(elapsed*2.1,13,18,13),1.1,.4);
      g.light('w_buf',2,mid,255,.72,.28,elapsed*1.3);
      g.quad('w_buf',0,mid,135,474,0,1.88,.33);
      g.flecks('w_buf',3,p,elapsed,74,20,1.35,194);
      g.model('w_cas',1,pos(p,12),yaw(elapsed*2.1,1.01,.78,1.01),.89,.45);
      if(elapsed<.43)g.burst('w_cas',[3,4,5],mid,elapsed/.43,156)
    }
    if(e<duration('masteryi',3,'wuju')){
      g.beam('e_buff',3,start,tip,48,.87);
      g.light('e_sword1_buf',0,start,82,.96);
      g.light('e_sword4_buf',0,tip,110,1.16);
      if(e<.41)g.light('e_buff',2,tip,212,1-e/.41)
    }
    if(u.seat===f.seat?f.me.stance>t:r<7&&u.effects.haste>t){
      const trail=move(p,-126,74);
      // Only the controlled seat exposes a confirmed R rank.
      const rank=u.seat===f.seat?f.me.rank[3]:1;
      const buff=rank>1?'r_buf_lvl'+rank:'r_buf',span=g.fx[buff][1].size[1];
      g.beam(buff,1,mid,move(trail,-span,0,-34),40,.9);
      g.beam(buff,rank>1?1:2,mid,move(trail,-span*.82,0,38),35,.89);
      g.quad(buff,0,trail,310,114,angle(p),.89);
      if(rank>1)g.model(buff,2,move(trail,-25,-63),yaw(heading(p),1.31,.24,.68),1.2,.36,{mult:true,v:now});
      if(rank===3&&r<.35)g.quad(buff,3,mid,417,273,angle(p),.54*fade(r,.35),r/.35);
      if(r<.44){
        const k=r/.44;
        g.burst('r_cas',[3,4,7],mid,k,221);
        g.model('r_cas',1,mid,forward(p,23,35,23),1.24*(1-k),.36);
        g.model('r_cas',2,mid,forward(p,23+21*k,26,23+21*k),.99*(1-k),.35);
        g.model('r_cas',0,mid,forward(p,27,-39,27),1.12*(1-k),.36);
        g.light('r_cas',7,move(mid,-66),298,1.15*(1-k),.38)
      }
    }
  }
  function fox(g,a,p,model,u,f){
    const t=f.tick,now=t*dt,w=released(a.W,t),r=released(a.R,t);
    const point=bone(model,p,'Weapon|R_Hand');
    // The attached orb leaves the hand for Q. The projectile player owns
    // the travelling sphere until it is actually gone.
    if(!f.projectiles.some(v=>v.owner?.slot===u.id.slot&&v.kind?.Spell?.[1]==='Q')&&wind(a.Q,t)==null){
      g.light('orb',2,point,84,1.1);
      g.light('orb',4,point,55,1.1);
      g.model('orb',5,point,yaw(now*1.8,1.5,1.5,1.5),1.05,.43);
      g.light('orb',9,point,72,.94,.35,now*2.9)
    }
    if(w<.45){
      g.floor('w_cas',0,pos(p,12),310,.48,w/.45);
      g.model('w_cas',4,pos(p,51),yaw(w*8,.61,.5,.61),.73*(1-w/.45),.35)
    }
    if(w<1.9&&a.W.sent==null){
      for(let i=0;i<3;i++){
        const phi=i*TAU/3+w*3.4,q={x:p.x+123*Math.cos(phi),z:p.z+123*Math.sin(phi),y:p.y+119+26*Math.sin(phi+w*4)};
        g.light('w_mis',3,q,119,1.25);g.light('w_mis',2,q,91,1.53,(w*3.4+i/3)%1);
        g.light('w_mis',4,q,46,1)
      }
    }
    if(u.seat===f.seat&&f.me.recasts&&f.me.recast_until>t){
      const n='r_indicator_'+Math.min(3,f.me.recasts);
      g.fx[n].forEach((e,i)=>g.floor(n,i,pos(p,11),239,.86,.37,i*TAU/3+now*.25));
      g.light('r_ready_aura',0,pos(p,93),219,.37)
    }
    if(r<.35){
      g.burst('r_cas',[0,1,2],pos(a.R.origin,85),r/.35,157);
      if(u.dash&&a.dash)g.beam('r_mis_02',8,pos(p,88),a.dash.point,104,1.22)
    }
  }

  function leona(g,a,p,model,u,f){
    const t=f.tick,now=t*dt,mid=pos(p,84),w=released(a.W,t);
    const shield=bone(model,p,'BUFFBONE_CSTM_SHIELD_MID|shield|l_hand');
    if(u.attack_buff==='Q'){
      g.light('q_cas',0,shield,171,.72);
      g.light('q_cas',1,shield,138,.87,.35,now*3);
      g.light('q_cas',2,shield,138,.84,.35,-now*2);
      g.light('q_cas',5,shield,131,1.25);
      g.light('q_cas',3,shield,96,1.1)
    }
    if(u.seat===f.seat?f.me.stance>t:w<3){
      const early=w<3;
      g.light(early?'w_buf_1':'w_buf_2',early?1:0,mid,275,.83,.34,now*.58);
      if(early)g.light('w_buf_1',0,mid,224,.91,.43,-now*.59);
      if(w<.3)g.light('w_buf_1',2,mid,318,1-w/.3)
    }
    if(w>=3&&w<3.55&&(a.W.hit!=null||w>=3+dt)){
      const k=(w-3)/.55,n=a.W.hit?'w_cas_hit':'w_cas_fail';
      const r=kit.get('leona')[2].stats.radius[0];
      g.floor(n,a.W.hit?2:1,pos(p,15),2*r*(.34+.66*Math.sqrt(k)),1-k,.39);
      g.model(n,a.W.hit?6:5,pos(p,14),yaw(k*1.6,r/163,1,r/163),1-k,.37);
      g.burst(n,a.W.hit?[1,7,18,19]:[0,6,12],mid,k,r*.76,.66)
    }
    if(u.dash&&a.dash){
      g.beam('e_mis_dash',0,mid,a.dash.point,104,1.15);
      g.light('e_mis_dash',1,mid,153,1.1)
    }
    if(age(a.arrival,t)<.33)g.burst('e_cas_arrive',[0,1,2],mid,age(a.arrival,t)/.33,125);
    const r=wind(a.R,t);
    if(r!=null){
      g.light('r_cas',3,shield,187,.9*r);
      g.floor('r_cas',5,pos(p,12),390,.81,r);
      g.model('r_cas',4,p,yaw(r*2,.84,2.75,.84),.8,r)
    }
  }

  function ezreal(g,a,p,model,u,f){
    const t=f.tick,hand=bone(model,p,'L_Buffbone_Glb_Ablility_Loc|L_Gauntlet|L_Hand');
    const alpha=(a.stack??0)/5;
    // The five source glow emitters carry size and timing, but no diffuse.
    // Use the gauntlet's material rather than a borrowed spell texture.
    if(model.gauntlet){
      const emitter=alpha>0?g.fx['p_glow0'+a.stack]?.[0]:null;
      const gain=emitter?1+alpha*emitter.size[0]/36:1;
      model.gauntlet.color.setRGB(gain,gain,gain)
    }
    const q=wind(a.Q,t),w=wind(a.W,t),r=wind(a.R,t),e=released(a.E,t);
    if(q!=null){
      const d={...hand,...a.Q.face};
      for(let i=0;i<2;i++)g.model('q_bow',i,d,yaw(heading(d),.95,1,1),clamp(q*3),q);
      g.light('q_mis',8,d,137,q)
    }
    if(w!=null){
      g.model('w_cas',0,p,yaw(heading(p),.81,.75,.81),clamp(w*3),w);
      g.flecks('w_cas',1,hand,t*dt,64,9,w,66)
    }
    if(e<.36)g.burst('e_end',[0,1],pos(p,99),e/.36,171);
    if(r!=null){
      const origin={...move(p,85,168),...a.R.face},k=clamp(r*3.8);
      const a0=heading(origin);
      // Bow joints already include height and distance from the feet.
      const bow=g.fx.r_bow[3],elapsed=r-bow.delay;
      if(elapsed>=0){
        const t=clamp(elapsed/bow.life);
        g.model('r_bow',3,p,yaw(a0,1,1,1),1.14,t,{age:elapsed});
        g.model('r_bow',4,p,yaw(a0,1.02,1.02,1.02),.87,t,{age:elapsed})
      }
      g.quad('r_bow',5,origin,56,223,angle(origin)-Math.PI/2,1.21*k,r);
      g.model('r_bow',6,origin,yaw(a0,1.16,.47,1.16),.63*k,r);
      g.flecks('r_bow',1,origin,t*dt,110,12,1,65);
      g.light('r_gauntlet_glow',0,hand,196,r+.22)
    }
  }

  function darius(g,a,p,model,u,f){
    const t=f.tick,q=wind(a.Q,t),e=wind(a.E,t),r=wind(a.R,t);
    const hand=bone(model,p,'R_Hand'),axe=bone(model,p,'BuffBone_Cstm_Weapon_1|BuffBone_Glb_Weapon_1|Weapon',148);
    const ground=pos(p,12),d=kit.get('darius')[1].stats.radius[0]*2;
    if(q!=null)g.floor('q_ring_windup',0,ground,d,1.15,.17+.75*q);
    const edge=age(a.Q?.end,t);
    const spin=edge+model.clips.Q.duration*.25;
    if(spin>=0&&edge<.31){
      // Native ground emitters spin around Y. The reflected rig reverses
      // that axis. Keep one continuous angle across the damage tick.
      const start=heading(a.Q.face)-Math.PI/2;
      for(const [i,s,gain]of [[2,.91,1.28],[3,1,.82],[1,.79,1.26],[0,1.06,.67],[4,1,.39]]){
        const phase=start-g.fx.q_ring[i].spin[1]*RAD*spin;
        const opacity=i===2||i===3?clamp(spin/.07)*clamp((.08-edge)/.08):fade(edge,.31);
        g.floor('q_ring',i,ground,d*s,opacity*gain,.39,phase)
      }
      if(a.Q.heal&&edge>=0)g.burst('q_heal',[1,2,3,5],pos(p,99),edge/.31,143,.7)
    }
    if(u.attack_buff==='W'||basic(a,'W',t)<.19){
      const armed=released(a.W,t),elapsed=Number.isFinite(armed)?armed:0;
      g.light('w_weapon_01',0,hand,128,1.02);
      // The two small glints counter-rotate around the actual axe joint.
      g.light('w_weapon_01',1,axe,165,.91,.33,-g.fx.w_weapon_01[1].spin[1]*RAD*elapsed);
      g.light('w_weapon_01',2,axe,147,.84,.32,-g.fx.w_weapon_01[2].spin[1]*RAD*elapsed);
      g.quad('w_weapon_01',3,axe,209,74,angle(p),1.21,.41);
      g.quad('w_weapon_01',4,axe,221,62,-.12,.77,.34);
      g.light('w_weapon_03',0,axe,149,.88);
      g.beam('w_weapon_02',0,hand,axe,39,.82)
    }
    if(e!=null||released(a.E,t)<.29){
      const k=e??1-released(a.E,t)/.29;
      g.light('e_weapon_trigger',0,hand,119,k);
      g.quad('e_weapon_trigger',1,axe,142,104,angle(p),k);
      g.beam('e_tar_unit_trail',0,hand,axe,40,.95)
    }
    if(r!=null)g.quad('r_cast_axe',0,axe,213,149,angle(p),r+.32);
    const refresh=age(a.refresh,t);
    if(refresh<.8){
      const k=refresh/.8;
      g.b.foreground=true;
      g.light('r_refresh_01',0,pos(p,212+138*k),143,fade(refresh,.8),k);
      g.b.foreground=false
    }
    if(a.fullBleed!=null&&age(a.fullBleed,t)<5){
      g.light('p_axe_tip',4,axe,147,.28);
      g.flecks('p_axe_tip',5,axe,t*dt,59,10,1.2,76);
      g.light('p_enraged',3,pos(p,93),255,.81);
      for(const [tag,sys]of [['L_Shoulder','p_enraged_shoulder_l'],['R_Shoulder','p_enraged_shoulder_r']]){
        const shoulder=bone(model,p,tag,155);
        g.light(sys,0,shoulder,128,.79,(t*dt*2.2)%1)
      }
    }
  }

  function vi(g,a,p,model,u,f,v){
    const t=f.tick,now=t*dt,mid=pos(p,91);
    const l=bone(model,p,'L_Hand'),r=bone(model,p,'R_Hand');
    if(u.effects.shield>0&&a.shield!=null){
      const k=clamp(age(a.shield,t)/duration('vi',0,'shield'));
      const core=bone(model,p,'Spine2|C_Buffbone_Glb_Center_Loc',91);
      g.model('passive_shield',0,core,yaw(now*2.2,8.6,8.6,8.6),.32,k,{cull:true});
      g.light('passive_shield',1,core,208,1.44,.38+k*.32,now);
      g.light('passive_shield',2,core,216,1.21,.46+k*.26)
    }
    if(model?.trigger?.anim==='charge'){
      const elapsed=age(model.trigger.start,t),q=clamp(elapsed*1000/kit.get('vi')[1].charge.full_ms);
      const n='q_channel_l';
      g.light(n,3,l,166,.7+q*.56);
      g.light(n,6,l,151,.76+q*.32,.28,-elapsed*4);
      g.flecks(n,2,l,now,61,14,.9,56);
      g.model('q_channel_01',0,l,forward(p,43,83,44),.81,.33);
      g.quad('q_channel_02',1,l,205,104,angle(p),.68*q,.38)
    }
    if(u.attack_buff==='E'||basic(a,'E',t)<.17){
      for(const [point,key] of [[l,'e_activate_hands_l'],[r,'e_activate_hands_r']]){
        g.light(key,1,point,145,.78);
        g.model(key,0,point,forward(p,35,71,35),.72,.45)
      }
    }
    if(u.dash&&a.dash){
      const dashR=released(a.R,t)<released(a.Q,t);
      const d=towards(a.dash.point,mid),pt={...mid,...d};
      if(dashR){
        g.model('r_run',1,pt,forward(d,31,31,31),1.08,.36);
        g.beam('r_run',0,pt,a.dash.point,118,1.17);
        g.light('r_fist_r',1,r,137,1.03,.33);
        g.flecks('r_fist_r',0,r,now,53,18,1.28,60)
      }else{
        g.model('q_mis',3,pt,forward(d,34,26,34),1,.37);
        g.model('q_mis',0,pt,forward(d,24,-72,24),.77,.4);
        g.beam('q_mis',2,pos(pt,-73),pos(a.dash.point,-73),121,.86);
        g.model('q_mis',1,pt,forward(d,38,-63,38),1.12,.28);
        g.model('q_mis',5,pt,forward(d,22,-61,22),.41,.37);
        g.light('q_mis',9,pt,147,.92,.37);
        g.flecks('q_mis',8,pt,now,121,12,.81,25)
      }
    }
    const ult=released(a.R,t);
    if(ult<2.1&&a.R.hit==null){
      const target=owner(v,a.R.target);
      if(awake(target)){
        const dst=at(target.pos,16);
        const lift=v.fx.roster.lift(a.R.target,t);
        g.floor('r_target_indicator',0,dst,227,.93,.37,-now);
        g.floor('r_target_indicator',1,dst,251,.84,.53,now);
        if(lift>0){
          const up=lift/192;
          g.quad('r_pillar',0,pos(dst,118),227,381,0,.86*up,.23);
          g.light('r_jump',0,r,175,1.1*up,.36,angle(p));
          g.beam('r_jump_arm_wpn_trail',0,r,pos(dst,lift+79),68,.68*up)
        }
        if(ult<.35)g.burst('r_cas_start',[0,1,2],mid,ult/.35,155)
      }
    }
  }

  function lux(g,a,p,model,u,f){
    const t=f.tick,progress=wind(a.R,t),time=released(a.R,t);
    if(progress==null&&time>.66)return;
    const beam='r_mis_beam',stats=kit.get('lux')[4].stats;
    const start={...pos(a.R.point,108),...a.R.face},end=move(start,stats.range[0]);
    const width=2*stats.radius[0],source=bone(model,p,'BUFFBONE_CSTM_WEAPON_1|WEAPON');
    g.b.foreground=true;
    if(progress!=null){
      const k=clamp(progress*3);
      g.light('r_cas',2,source,154,.77*k,progress);
      g.light('r_cas',7,start,164,1.05*k,.34,progress*2);
      g.flecks('r_cas',0,start,t*dt,84,15,.83,59);
      const late=clamp((progress-.63)/.3);
      // The charge wash must recede before release so it cannot read as
      // a second damage beam below the red warning line.
      const wash=k*clamp((.97-progress)/.13);
      g.beam(beam,14,pos(start,-55),pos(end,-55),width*1.19,1.45*wash,progress);
      g.beam(beam,6,start,end,width*(.2+.32*late),.98*k,progress);
      g.beam(beam,7,start,end,width*(.12+.21*late),.98*k,progress);
      g.beam(beam,8,start,end,width*1.1,1.28*k,progress);
      g.beam(beam,31,start,end,width*.68,1.32*late,progress);
      g.beam(beam,10,start,end,width*.13,(1.63-.6*late)*k,.18);
      g.light(beam,37,start,163,.82*k,progress);
      for(const [i,side] of [[43,1],[44,-1]])
        g.beam(beam,i,move(start,0,0,side*width*.5),move(end,0,0,side*width*.5),18,.87*k,progress)
    }else{
      const k=clamp(time/.19),dark=g.fx[beam][30];
      const phase=time-(dark.delay-g.fx[beam][9].delay);
      const life=fade(time,.48);
      g.beam(beam,2,pos(start,-99),pos(end,-99),width*1.37,.74*life,.38);
      g.beam(beam,0,start,end,width*1.64,life,.4);
      g.beam(beam,11,start,end,width*2.42,.79*life,.38);
      g.beam(beam,1,start,end,width*1.09,.61*(1-k),.3);
      g.beam(beam,9,start,end,width*.96,1.78*fade(time,.18),.5);
      g.beam(beam,10,start,end,width*1.4,2.28*fade(time,.32),.22);
      // The very short dark flash is a separate pass 60 ms into the beam.
      if(phase>=0&&phase<dark.life)g.beam(beam,30,start,end,width*.23,1,phase/dark.life);
      g.light(beam,37,start,325,1-k,.42);
      for(let i=0;i<28;i++){
        const q=move(start,stats.range[0]*noise(i*9),46*k,(noise(17*i)-.5)*width);
        g.light(beam,12,q,57*(1-k),.97*life,noise(i+6))
      }
    }
    g.b.foreground=false
  }

  function morgana(g,a,p,model,u,f){
    const t=f.tick,q=wind(a.Q,t),r=wind(a.R,t),ult=released(a.R,t),e=released(a.E,t);
    const hand=bone(model,p,'R_Hand'),mid=pos(p,92);
    if(q!=null){
      g.light('q_cas',9,hand,123,1.3*q,.38);
      g.model('q_cas',7,hand,yaw(q*6,4,4,4),.94*q,.41)
    }
    if(e<.38)g.burst('e_cas',[0,1,3],hand,e/.38,128);
    if(r!=null||ult<.48){
      const k=r??1-ult/.48;
      g.model('r_cas',2,mid,yaw(heading(p),1.4,1.24,1.4),.82*k,.39);
      g.light('r_cas',5,mid,359,.73*k,.41)
    }
    if(ult<3){
      const k=clamp((3-ult)/.3),d=kit.get('morgana')[4].stats.tether[0]/499;
      g.model('r_indicator_ring_update',1,pos(p,10),yaw(ult*.52,d,1,d),.91*k,.44);
      g.model('r_buff_update',6,mid,yaw(ult*4,2.1,2.3,2.1),.52*k,.34);
      g.flecks('r_buff_update',7,mid,t*dt,96,9,.64*k,77)
    }
  }

  const draw={Ashe:ashe,Garen:garen,MasterYi:yi,Ahri:fox,Leona:leona,Ezreal:ezreal,Darius:darius,Vi:vi,Lux:lux,Morgana:morgana};
  function actor(g,a,p,model,u,f,v){
    if(!model.root.visible&&a.hero!=='MasterYi')return;
    draw[a.hero](g,a,p,model,u,f,v)
  }
  function status(packs,m,p,u,f,v){
    const t=f.tick,s=t*dt,mid=pos(p,90),base=pos(p,11);
    if(m.pull){
      const source=owner(v,m.pull.owner);
      if(awake(source))packs.get('Darius')?.beam('e_tar_unit_trail',1,at(source.pos,108),mid,77,1.3)
    }
    if(m.shred!=null){
      const g=packs.get('Vi'),k=age(m.shred,t)/1.1;
      const icon={...mid,x:mid.x+87,y:mid.y+22};
      const r=clamp((1-k)*3),d=157+65*clamp(1-k*3);
      const split=12+31*clamp(k*4);
      g.b.foreground=true;
      g.light('armorshred_hold',1,icon,d*1.18,.81*r,.3);
      for(const side of [-1,1]){
        g.light('armorshred_child',side===1?5:6,{...icon,x:icon.x+side*split},d,r,.3,side*.17);
        // Both shield halves have a vertical red slash in their local UVs.
        const slash={...icon,x:icon.x+side*12};
        g.quad('armorshred_child',4,slash,105,d*1.44,-side*.65,r,.42);
        g.quad('armorshred_child',3,slash,96,d*1.43,-side*.65,1.63*r,.38);
        g.quad('armorshred_child',7,slash,27,d*.88,-side*.65,2.39*r,.19)
      }
      if(k<.32){
        const flash=1-k/.32;
        g.floor('armorshred_hit_1',2,base,213,1.12*flash,.35);
        g.light('armorshred_hold',2,icon,163,flash,.25);
        g.flecks('armorshred_hold',4,icon,s,87,12,flash,63)
      }
      g.b.foreground=false
    }
    if(m.frost){
      const a=packs.get('Ashe'),k=clamp(age(m.frost.start,t)/.24);
      if(a){
        a.floor('freeze',1,base,208,1.27,.37,s*.37);
        a.light('freeze',2,mid,181,1.32);
        a.flecks('freeze',0,mid,s,44,8,1.12,54);
        a.flecks('freeze',3,base,s,61,12,.97+(.4*k),65);
        if(u.moving.x||u.moving.y){
          const d=dir(u.moving.x,u.moving.y),body={...mid,...d};
          a.model('freeze',5,body,forward(d,.23,.33,.21),1.24,.27);
          for(let j=0;j<5;j++){
            const q=(s*2+j/5)%1;
            a.light('freeze',4,move(body,-111*q,-29+q*11),115,1-q,.16+q*.46,j*1.91+q)
          }
        }
      }
    }
    if(m.barrier||m.bind||m.tether){
      const g=packs.get('Morgana');
      if(g&&m.barrier&&u.effects.magic_shield>0){
        const k=age(m.barrier.start,t),n='e_tar_test';
        g.light(n,1,mid,268,.46);
        g.model(n,10,mid,yaw(s*.21,2.81,2.81,2.81),.28,.33,{cull:true});
        g.model(n,6,mid,yaw(s*.34,2.79,2.79,2.79),.39,.43,{cull:true,mult:true,u:s*.36});
        g.model(n,5,mid,yaw(-s*.7,2.54,2.54,2.54),1.31,.39);
        g.model(n,8,mid,yaw(-s*.7,2.54,2.54,2.54),1.56,.48);
        g.model(n,12,mid,yaw(s*.6,2.81,2.81,2.81),.71,.31,{cover:.23,cull:true});
        g.model(n,0,mid,yaw(s*.51,2.76,2.76,2.76),.31,.37,{mult:true,u:s*.25,cull:true});
        g.light(n,2,mid,284,1.1,.35,s*.88);g.light(n,13,mid,257,.65,.53,-s*.27);
        if(k<.34)g.light(n,7,mid,274,1-k/.34)
      }
      if(g&&m.bind&&m.bind.until>t){
        const n='q_tar_buf_update',k=clamp((m.bind.until-t)*dt/.21);
        g.floor(n,6,base,285,1.12*k,.34);
        g.model(n,3,base,yaw(s*.5,2.28,1.31,2.28),k,.38);
        for(const i of [5,8,12])g.model(n,i,base,yaw((i===8?-1:1)*s*.79,.88,.88,.88),k,.41,{mult:true,u:s*.3});
        g.model(n,9,base,yaw(s,1.87,10,1.87),1.28*k,.38);
        g.model(n,0,base,yaw(-s,1.88,7,1.88),1.09*k,.36,{mult:true,u:s*.36});
        g.light(n,4,pos(p,45),176,.72*k,.38);
        g.flecks(n,11,base,s,100,8,k,150)
      }
      if(g&&m.tether){
        const source=owner(v,m.tether.owner);
        if(awake(source)){
          const n='r_beam_level_16_update',origin=at(source.pos,105),k=age(m.tether.start,t)/3;
          g.beam(n,5,origin,mid,53,1,.4,4,s*3);
          g.beam(n,7,origin,mid,81,.62,.4,6,s*3);
          g.beam(n,3,origin,mid,29,1.4,.4,5,s*3);
          g.beam(n,6,origin,mid,49,1.28,.5,3,s*2);
          g.beam(n,2,origin,mid,18,.48,.42,10,-s*5);
          g.light(n,17,mid,151,.8+k*.4)
        }
      }
    }
    const g=packs.get(m.hero);
    if(!g||!u.marked)return;
    if(m.hero==='Darius'){
      const n='hemo_counter_0'+Math.min(5,m.count);
      g.model(n,0,pos(p,132),yaw(s*1.33,1.25,1.25,1.25),1,.44,{cover:1});
      if(m.count>=5){
        const label='passive_overhead_max_stack',where=pos(p,398);
        g.b.foreground=true;
        g.light(label,1,where,135,.72,.3);
        g.light(label,0,where,108,1);
        g.light(label,2,where,116,.6,.54);
        g.light(label,4,where,245,fade(age(m.start,t),.24));
        g.b.foreground=false
      }
      if(age(m.start,t)<.28)g.light('hemo_bleed_indicator_hit',0,mid,104,fade(age(m.start,t),.28))
    }else if(m.hero==='Vi'){
      const hit=age(m.start,t);
      g.floor('armorshred_hit_1',2,base,213,1.46,.45,s*.43);
      if(hit<.3)g.floor('armorshred_hit_1',3,base,229,1.2*fade(hit,.3),.22);
      if(m.count===2)g.floor('armorshred_hit_2',0,base,177,.81,.39,-s*.4)
    }else if(m.hero==='Lux'){
      const q=pos(p,144);
      g.quad('p_debuff',3,q,94,94,0,.63,.36,{mult:true,u:s*.73});
      g.light('p_debuff',0,q,89,.91,.37,s*1.8);
      g.light('p_debuff',1,q,88,.8,.41,-s*.73);
      g.flecks('p_debuff',2,q,s,71,6,.61,45)
    }else if(m.hero==='Leona'){
      g.light('p_tar_buf_champ',0,pos(p,137),158,1.36,.38,s*1.05);
      g.light('p_tar_buf_champ',1,pos(p,137),61,1)
    }else if(m.hero==='Ezreal'){
      g.model('w_tar',1,mid,yaw(s*2.76,3.18,1.8,3.18),1.2,.33);
      g.floor('w_tar',3,pos(p,19),247,.91,.39,s*.6);
      g.flecks('w_tar',2,mid,s,109,10,1.04,52)
    }
  }

  const contacts={
    Ashe:{BA:['ba_tar',0,1,3],Q:['q_tar',0,2,5],W:['w_tar',1,2,3],R:['r_tar',0,1,2,5,7]},
    Garen:{Q:['q_tar',1,2,3,4],E:['e_tar',0,1,2]},
    MasterYi:{P:['p_tar',0,1],Q:['q_tar',0,2,3]},
    Ahri:{W:['w_tar',0,1,3,5],R:['r_tar',1,2,8,9,10]},
    Leona:{proc:['p_tar_hit',0,2,4],Q:['q_tar',0,1,3,5],W:['w_tar',1,2,3],E:['e_tar',0,1,2],R:['r_tar',0,1,3]},
    Ezreal:{Q:['q_tar',0,1,2],W:['w_hit',1,3,4],E:['e_tar',1,2,3],R:['r_tar',0,2],shift:['e_cas',0,1,2],proc:['w_hit',1,3,4]},
    Darius:{Q:['q_tar',0,1,2,3],W:['w_tar',0,1,3],E:['e_tar',0,1,2]},
    Vi:{Q:['q_tar',0,1,2],W:['armorshred_child',0,1,5,6],E:['e_tar',0,1],R:['r_dunktarget_tar',0,3,4,6,7,12]},
    Lux:{R:['r_tar',0,1,2,4,5],BA:['ba_tar',0,1,3,7],proc:['p_tar',0,1,2,3,4]},
    Morgana:{P:['p_heal',0,1,4,5,7],Q:['q_tar_update',0,1,3,6],R:['r_tar_explode_update',0,1,8,9,15]}
  };
  // A single confirmed axe hit. The decal lives longer than the flash,
  // and each debris particle follows the displayed clock independently.
  function guillotine(g,event,k){
    const p=event.point,base=pos(p,-68),time=k*event.life;
    const hit='r_tar',spray='r_tar_02',floor='r_tar_03',fluid='r_tar_04';
    const seed=event.start*271+(Number.parseInt(event.source,10)||0)*17;
    const fx=g.fx[hit],decal=g.fx[floor][2],flash=g.fx[floor][4];
    const facing=towards(event.from,p),theta=heading(facing);
    const size=RiftParticles.size;
    g.floor(floor,2,base,2*decal.size[0],1.36*g.b.ramp(decal.lookup,k)[3],k,theta);
    if(time>=.55)return;
    // The short radial shock uses the R impact texture and the edge
    // color from its own red flare. Keep it below both champions.
    if(time<.27){
      const f=time/.27,a=g.fx[spray][2],ring=pos(base,3);
      const center=move({...ring,...facing},-119);
      const diameter=588+546*Math.sqrt(f);
      const color=g.b.ramp(flash.tex,.5,.152);
      const smoke=g.fx[hit][6];
      // Dark-core dust, then the rim of the original shock texture.
      g.b.quad(smoke,center.x,center.y,center.z,617,569,theta,[.19,.064,.038,3.14*(1-f)],{ground:true});
      // Preserve the hue at the outside of Red_Flash_01, without its
      // white hot center. This rim only lives for the brief shock.
      const intensity=1/Math.max(.01,color[0]);
      for(let c=0;c<3;c++)color[c]*=intensity;
      color[3]=.28*(1-f);
      g.used.add(spray);
      g.b.quad(a,center.x,center.y,center.z,diameter,diameter,theta,color,{ground:true});
      // Use the peripheral falloff of the flash to trace a thin expanding
      // rim. The broad center is reserved for the horizontal contact glint.
      const points=[],radius=87+137*Math.sqrt(f);
      for(let j=0;j<=64;j++){
        const a=TAU*j/64,alpha=(1-f)*(.49+.24*Math.sin(a*3+theta));
        points.push({x:center.x+Math.cos(a)*radius,z:center.z+Math.sin(a)*radius,
          y:center.y,w:44+15*Math.sin(2*a),u:.37,c:[color[0],color[1],color[2],alpha]})
      }
      g.b.strip(flash,points)
    }
    for(let j=0;j<11;j++){
      const phase=time/.55,angle=TAU*noise(seed+71*j);
      const dist=(35+117*noise(seed+3*j))*(.32+Math.sqrt(phase));
      const pt=move({...base,dx:Math.sin(angle),dz:Math.cos(angle)},dist,28+phase*45);
      g.light(hit,6,pt,114+107*phase,.79*(1-phase),phase,angle)
    }
    // This atlas is grayscale. Its native ramp supplies the dark red
    // edges visible between the chunks at the base of the impact.
    const splash=fx[3];
    if(time<splash.life){
      const f=time/splash.life,c=g.b.ramp(splash.lookup,f);
      c[3]=clamp(1.12-1.1*f);
      const count=Math.round(splash.rate*splash.duration);
      for(let j=0;j<count;j++){
        const a=TAU*(j+.33*noise(seed+j))/count;
        const pt=move({...base,dx:Math.sin(a),dz:Math.cos(a)},33+89*f,31+80*Math.sin(f*Math.PI));
        const d=size(splash,f)[0]*2.8;
        g.b.foreground=j%2===0;
        g.b.quad(splash,pt.x,pt.y,pt.z,d,d,a+.52*f,c,{cols:2,rows:2,cell:j%4,cover:1})
      }
      g.b.foreground=false
    }
    // Each group retains its own atlas, launch speed and lifetime. A
    // fixed seed and cell keep individual rocks stable on pause/replay.
    for(const [sys,i,count] of [[spray,0,23],[floor,1,28],[fluid,2,7],[hit,4,4],[hit,5,7]]){
      const e=g.fx[sys][i],rock=sys===hit;
      const [cols,rows]=e.cells;
      const first=TAU*noise(seed+i*271);
      for(let j=0;j<count;j++){
        const id=seed+67*j+i*571,age=time-e.duration*j/count;
        if(age<0||age>=e.life)continue;
        const f=age/e.life,arc=first+TAU*(j+.42*noise(id+1))/count;
        const z=age*e.velocity[1]*(.65+.35*noise(id+4));
        const lift=(1-f)*(e.position[1]+z*(rock?1.32:1.64));
        const speed=rock?e.velocity[0]:225;
        const radius=19+noise(id+3)*29+speed*age*(.67+.55*noise(id+5));
        const pt={x:base.x+Math.sin(arc)*radius-facing.dx*32,y:base.y+lift,z:base.z+Math.cos(arc)*radius-facing.dz*32};
        const d=size(e,f)[0]*(rock?1.04:2.19)*(.65+.35*noise(id+2));
        const rotation=rock?arc+age*(noise(id+6)-.5)*9:-Math.sin(arc)*.67;
        const opacity=sys===fluid?clamp((.4-age)*6):clamp((1-f)*4);
        g.b.foreground=rock?i===4||j%3===0:j%2===0;
        g.quad(sys,i,pt,d,rock?d:d*2.12,rotation,opacity,f,
          {cols,rows,cell:Math.floor(noise(id+7)*cols*rows)})
      }
    }
    g.b.foreground=false;
    if(time<flash.life){
      const f=time/flash.life,amp=clamp(1.9*(1-f));
      g.b.foreground=true;
      g.light(hit,1,p,192,.91*clamp(1-time/.12),f);
      g.b.quad(flash,p.x,p.y,p.z,flash.size[0]*1.37,86,0,[1,.44,.22,1.25*amp]);
      g.b.foreground=false
    }
  }
  function impact(g,event,k){
    const {hero,slot,point:p}=event,s=k*.43;
    const row=contacts[hero]?.[slot];
    if(row)g.burst(row[0],row.slice(1),p,k,slot==='R'?206:117,slot==='R'?.8:.95);
    if(hero==='Ashe'&&slot==='R'){
      const n='r_tar';
      g.light(n,4,p,432,1.46*(1-k),.29);
      g.light(n,6,p,358,1.84*fade(k,.71),.24);
      g.floor(n,7,pos(p,-65),445,1.21*(1-k),.28);
      g.flecks(n,0,p,s,172,24,1.44*(1-k),142)
    }else if(hero==='Lux'&&slot==='proc'){
      for(let i=0;i<14;i++){
        const a=TAU*i/14+noise(i)*.21,dist=44+Math.sqrt(k)*(54+noise(2*i)*49);
        const q={x:p.x+Math.sin(a)*dist,y:p.y+Math.cos(a)*dist,z:p.z};
        g.quad('p_tar',4,q,76,17,-a+Math.PI/2,.86*(1-k),.23+.55*k)
      }
    }else if(hero==='Garen'&&slot==='R'){
      const n='r_sword_tar',drop=clamp(k/.31),at=pos(p,359+(1-drop)*581);
      const impact=clamp((k-.17)/.83);
      g.model(n,1,at,yaw(0,3.41,4,3.5),.96*(1-k*k),.35);
      g.model(n,0,at,yaw(0,3.36,4,3.5),.86*(1-k),.38);
      g.model(n,2,at,yaw(0,3.1,4,3.5),.69*(1-k),k,{mult:true,v:-1.8*k});
      if(impact>0){
        const fx='r_tar_impact',base=pos(p,10),grow=Math.sqrt(impact);
        g.model(fx,6,p,yaw(-s,3.2*grow,2.56,3.2*grow),.81*(1-impact),.42);
        g.floor(fx,3,base,431,.68*(1-impact),.37);
        g.model(fx,0,base,yaw(-s,1.1+grow,1,1.1+grow),1.21*(1-impact),.31);
        g.floor(fx,8,base,214+202*grow,1.2*(1-impact),.34,impact);
        g.light(fx,11,pos(p,79),345,1.5*(1-impact),.29);
        g.burst(fx,[1,2,5,7],pos(p,35),impact,201,.84)
      }
    }else if(hero==='Garen'&&slot==='Q'){
      g.burst('q_land',[0,1,2],pos(p,-60),k,190,.86);
      g.light('q_silence',0,pos(p,82),72,1-k)
    }else if(hero==='MasterYi'&&slot==='Q'){
      g.model('q_tar',1,p,yaw(k*4,.36,.39,.36),1-k,.44);
      if(event.from)g.beam('q_mis',4,event.from,p,65,clamp(1-2*k))
    }else if(hero==='MasterYi'&&slot==='P'){
      g.quad('p_tar',0,p,69,244,-.65,1.31*(1-k),.38);
      g.light('p_tar',1,p,179,.88*(1-k),.4);
    }else if(hero==='Ahri'&&slot==='P'){
      const n=event.minor?'p_heal_minion':'p_heal_champion';
      g.floor(n,2,pos(p,-65),222,1-k,.33,k*2);
      g.burst(n,[0,1,3,4,5],p,k,151,1.1);
      if(event.from){
        const q={x:event.from.x+(p.x-event.from.x)*k,y:p.y+113*Math.sin(k*Math.PI),z:event.from.z+(p.z-event.from.z)*k};
        g.light('p_orb_champion',1,q,114,1.15);
        g.flecks('p_orb_champion',0,q,k,62,12,1,36)
      }
    }else if(hero==='Vi'&&slot==='Q'){
      g.light('q_tar',0,p,442,1.64*(1-k),.32);
      g.light('q_tar',2,p,187,.61*(1-k),.32)
    }else if(hero==='Vi'&&slot==='E'&&event.from){
      const d=towards(event.from,p),tip=move({...p,...d},327*k);
      g.model('e_shockwave_tar',3,tip,forward(d,157,295,118),.28*(1-k),.43);
      g.quad('e_shockwave_tar',1,move({...p,...d},186),391,702,angle(d)-Math.PI/2,2.78*(1-k),.45);
      g.quad('e_shockwave_tar',6,tip,265,497,angle(d)-Math.PI/2,2.62*(1-k),.39);
      g.quad('e_shockwave_tar',0,tip,268,225,angle(d)-Math.PI/2,1.32*(1-k),.34);
      for(let j=0;j<17;j++){
        const run=120+noise(j+3)*310;
        const shard=move({...p,...d},run*Math.sqrt(k),noise(j+7)*37,run*(noise(j+69)-.5)*.72);
        g.quad('e_shockwave_tar',2,shard,16,42,angle(d)-Math.PI/2,1.59*(1-k),.32)
      }
      g.flecks('e_shockwave_tar',2,tip,s,134,19,.81*(1-k),59);
      g.burst('e_shockwave_tar',[0,2,5,6],tip,k,211)
    }else if(hero==='Darius'&&slot==='R'){
      guillotine(g,event,k)
    }else if(hero==='Vi'&&slot==='R'){
      const n='r_dunktarget_tar',ground=pos(p,-69),ring=Math.sqrt(k),power=1-k;
      g.floor(n,9,ground,476,power,.37,-.42);
      g.model(n,10,p,yaw(0,2.35*ring,2.2*ring,2.35*ring),.26*power,.36);
      g.floor(n,7,ground,215+280*ring,.96*power,.36,k);
      g.light(n,6,p,435,1.49*power,.28);
      g.light(n,1,p,318,.92*power,.38,-s);
      g.flecks(n,0,p,s,162,24,1.6*power,113);
      g.burst(n,[3,4,5],ground,k,191,.85);
      g.b.foreground=true;
      const flash=clamp(1-k/.74),burst='r_knockback_tar';
      g.light(burst,0,p,421,1.96*flash,.24);
      g.light(burst,3,p,249,1.26*flash,.19);
      g.floor(burst,2,ground,165+224*ring,.73*power,.26);
      g.flecks(burst,1,p,s,131,17,1.38*power,96);
      for(let j=0;j<8;j++)g.quad(n,11,p,17,171+119*noise(j),j*.406,.71*power,.3)
      g.b.foreground=false
    }else if(hero==='Morgana'&&slot==='P'){
      g.light('p_heal',10,p,188,1.14*(1-k),.37);
      g.quad('p_heal',6,p,131,194,k*.45,1.55*(1-k),.31);
      g.flecks('p_heal',4,p,s,67,11,1.29*(1-k),82)
    }
  }
  return {actor,status,impact}
})();
