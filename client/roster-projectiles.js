// Projectile and area compositions use the named base-skin systems in
// assets/effects/roster-*.js. The tip, heading and radius come from Frame.
globalThis.RiftRosterShots=(()=>{
  const {clamp,noise,yaw,TAU,RAD}=RiftParticles;
  const {pos,move,angle,heading,forward,at}=RiftSkillBrush;
  const kinds={
    'Ashe.Attack':['Ashe','ba_mis'],Volley:['Ashe','w_mis'],Flurry:['Ashe','q_mis'],
    Crystal:['Ashe','r_mis'],Hawk:['Ashe','e_mis'],
    'Ahri.W':['Ahri','w_mis'],'Ahri.R':['Ahri','r_mis_02'],
    'Leona.E':['Leona','e_mis_weapon'],'Morgana.Q':['Morgana','q_mis_update'],'Lux.Attack':['Lux','ba_mis'],
    'Ezreal.Q':['Ezreal','q_mis'],'Ezreal.W':['Ezreal','w_mis'],
    'Ezreal.E':['Ezreal','e_mis'],'Ezreal.R':['Ezreal','r_mis']
  };
  function arrows(g,key,s,t){
    const name=kinds[key][1],a=heading(s),q=angle(s),trail=move(s,-56);
    if(key==='Hawk'){
      const owl=g.fx[name][2],scale=owl.size[0];
      g.trail(name,7,s,579,94,.76,22);
      g.model(name,5,trail,yaw(a,.41,.36,.43),1.05,.3);
      g.light(name,0,s,254,1.37);g.light(name,1,s,241,1.38);
      g.model(name,2,s,yaw(a+Math.PI,scale*1.12,scale,scale*1.12),3.08,.32,{age:t,cover:.35});
      g.flecks(name,6,trail,t,86,11,1.05,52)
    }else if(key==='Crystal'){
      const src=g.fx[name][0],size=src.size[0],p=move(s,-37*size);
      g.quad(name,1,p,582,148,q,1.02);
      g.trail(name,6,s,890,226,2.27,12);
      g.trail(name,5,s,496,153,1.87,-9);
      g.trail(name,17,s,418,174,1.59,14);
      g.trail(name,18,s,334,153,1.28,-18);
      // Wisps are billboards. Overlap them along the observed flight
      // samples rather than stretching their transparent edges into a line.
      const life=.37,rate=27,head=t*rate;
      for(let j=0;s.path?.length>1&&j<10;j++){
        const lag=(head%1+j)/rate,k=lag/life;
        if(lag>t||k>=1)break;
        const anchor=s.at(lag),seed=Math.floor(head)-j;
        const offset=(noise(seed+13)-.5)*73;
        const wisp={x:anchor.x-s.dz*offset,y:s.y+noise(seed)*46-13,z:anchor.z+s.dx*offset};
        const span=132+106*k;
        g.light(name,5,wisp,span,1.72*(1-k),.12+.49*k,noise(seed+11)*TAU+k*1.4)
      }
      g.model(name,11,p,yaw(a,3.4,3.4,3.75),.85,.4);
      g.model(name,0,p,yaw(a+Math.PI,size,src.size[1],src.size[2]),1,.36,{cover:1});
      g.quad(name,7,p,409,150,q,1.5,.29);
      g.quad(name,19,p,455,175,q,1.05);
      g.quad(name,7,p,468,114,q,1.25);
      g.flecks(name,4,p,t,83,16,.99,72)
    }else{
      // The original textured arrow geometry for W, autos and Q is drawn
      // once through the existing shared arrow instance batch.
      const volley=key==='Volley',normal=key==='Ashe.Attack';
      g.quad(name,normal?2:volley?1:6,trail,volley?196:118,volley?33:23,q,.97);
      if(volley){
        g.trail(name,5,s,324,21,1.5,3);
        g.quad(name,1,move(s,-122),307,9,q,1.4)
      }
      else if(!normal)g.trail(name,3,s,126,29,1.22);
      else g.quad(name,3,s,71,34,q,.72)
    }
  }
  function fox(g,key,s,t){
    const fire=key==='Ahri.W',theta=angle(s);
    if(fire){
      const power=s.power??1;
      g.trail('w_mis_02',3,s,224,50,.78,12);
      g.trail('w_mis_02',7,s,151,33,.68,-13);
      g.light('w_mis',3,s,156,1.3*power);
      g.light('w_mis',4,s,63,1.15*power);
      g.quad('w_mis',2,move(s,-15),79,103,theta-Math.PI/2,1.95*power,(t*3)%1);
      g.light('w_mis_02',1,s,61,.95*power);g.flecks('w_mis_02',0,s,t,38,6,.97*power,12)
    }else{
      const f='r_mis_02';
      g.trail(f,4,s,265,57,1.09,-17);
      g.trail(f,10,s,185,51,1.5,11);
      g.trail(f,11,s,214,33,1.26,-8);
      g.model('r_mis',4,s,forward(s,1,1,1),1.26);
      g.light(f,0,s,143,1);g.light(f,1,s,95,1.18);
      g.flecks(f,5,s,t,55,8,.7,14)
    }
  }
  function zenith(g,s,t){
    const n='e_mis_weapon',base=move(s,-171);
    g.trail(n,8,s,380,103,.95);
    g.trail(n,7,s,320,81,1.48);
    g.trail(n,13,s,421,64,.93,19);
    g.quad(n,19,move(s,-95),358,164,angle(s)-Math.PI/2,1.14);
    g.quad(n,3,move(s,-95),248,280,angle(s)-Math.PI/2,1.3);
    g.model(n,18,base,forward(s,1.4,1.23,1.1),.55,.28,{cull:true});
    g.model(n,1,base,forward(s,.85,1.17,.94),.89,.32,{cull:true});
    g.flecks(n,6,move(s,-123),t,63,14,1.25,44)
  }
  function mystic(g,key,s,t){
    const a=heading(s),theta=angle(s);
    if(key==='Ezreal.W'){
      const n='w_mis',rot=t*3;
      g.floor(n,0,pos(s,-87),234,.9);
      g.model(n,2,s,yaw(rot,2.29,1.4,2.29),1.11,.35);
      g.light(n,4,s,153,.94,.39,rot);
      g.light(n,6,s,186,1.3,.31,-rot);
      g.light(n,5,s,54,1.27);
      for(let j=0;j<3;j++)g.light(n,3,move(s,Math.cos(j*TAU/3+rot)*61,2,Math.sin(j*TAU/3+rot)*61),26,1.1);
      g.flecks(n,8,move(s,-82),t,63,8,.88,25)
    }else if(key==='Ezreal.R'){
      const n='r_mis',p=move(s,-45);
      g.trail(n,3,s,631,304,1.13);
      g.trail(n,6,s,505,240,1.15,18);
      g.model(n,4,p,yaw(a+Math.PI,2.23,3.3,2.04),.91,.25,{mult:true,u:-t*.7});
      g.model(n,1,p,yaw(a+Math.PI,2.34,2.5,1.86),1.29,.3,{mult:true,u:t*.77});
      // The crescent points up in the texture. The embedded arrow points left.
      // Rotate both into the same camera-projected tangent as the 3D bow.
      g.quad(n,2,p,327,274,theta-Math.PI/2,.87,.34);
      g.quad(n,9,s,268,154,theta+Math.PI,1.15);
      g.flecks(n,0,move(s,-85),t,147,26,1.24,62);
      g.flecks(n,5,move(s,-211),t,128,13,.93,81);
      g.flecks(n,8,move(s,-198),t,131,10,.9,52)
    }else{
      const q=key==='Ezreal.Q',n=q?'q_mis':'e_mis',i=q?2:3;
      const p=g.fx[n][i];
      g.trail(n,q?0:2,s,q?262:154,q?87:49,1.18,8);
      g.model(n,i,s,forward(s,p.size[0],p.size[1],p.size[0]),.76,.27,{mult:true,u:t*.65});
      g.quad(n,1,move(s,-27),q?201:125,q?112:77,theta+Math.PI,1.68,.38);
      g.light(n,q?8:4,s,q?137:106,1.75,.3);
      g.flecks(n,q?3:0,move(s,-54),t,39,7,1.3,12)
    }
  }
  function darkBinding(g,s,t){
    const n='q_mis_update',a=heading(s),theta=angle(s);
    g.trail(n,5,s,420,152,1.22);
    g.trail(n,20,s,384,89,.75,13);
    g.trail(n,4,s,412,120,1.88,19);
    g.trail(n,3,s,307,124,1.64,-9);
    g.trail(n,8,s,292,68,1.69,8);
    const center=move(s,-37);
    g.quad(n,18,center,234,149,theta,.57);
    g.model(n,0,center,yaw(a+t*2,1.8,1.8,1.8),.72,.39,{mult:true});
    for(let j=1;j<=2;j++)g.model(n,j,center,forward(s,j===1?1.25:-1.25,1.15,1),1.04,.31);
    g.model(n,12,center,forward(s,1.7,2.3,1.7),1.14,.31,{mult:true});
    g.model(n,7,center,forward(s,1.15,1.66,1.15),.45,.37,{mult:true});
    // The chain head is flat. Keep its native Y scale and show the
    // source's two separate edge passes over the dark silhouette.
    g.model(n,6,center,yaw(a,3.5,1,3.5),.86,.34,{cull:true});
    g.model(n,14,center,yaw(a,3.5,1,3.5),1.16,.34,{cull:true});
    g.model(n,15,center,yaw(a,4,1,3.5),.9,.33,{cull:true});
    g.model(n,17,center,forward(s,1.7,2.1,1.7),1.08,.45,{mult:true,u:-t*.85});
    g.light(n,9,center,155,1.58,.27);
    g.light(n,4,center,165,1.77,.29,theta);
    g.flecks(n,13,move(s,-86),t,59,11,1,39)
  }
  function illumination(g,_,s,t){
    const n='ba_mis';
    g.trail(n,1,s,184,45,1.6);
    g.model(n,0,s,forward(s,2,3,3),.72,.24);
    for(let j=0;j<8;j++){
      const a=t*9+j*1.71;
      g.light(n,2,move(s,-j*14,Math.sin(a)*8,Math.cos(a)*9),29-j,1.38-.14*j,.16+.073*j,a)
    }
  }
  const draw={Ashe:arrows,Ahri:fox,Lux:illumination,Leona:(g,_,s,t)=>zenith(g,s,t),
    Ezreal:mystic,Morgana:(g,_,s,t)=>darkBinding(g,s,t)};
  function flight(g,kind,s,t){
    g.b.foreground=true;
    g.birthTime=s.path?Math.max(.03,s.age):.16;
    draw[kinds[kind][0]](g,kind,s,t);
    g.birthTime=.25;
    g.b.foreground=false
  }
  function area(g,kind,z,ally,age,left){
    const p=at(z.center,13),r=z.radius,d=r*2;
    // Let the champions occlude the floor. Drawing a dark pool in front
    // of a target also hides the Q bind and the target's body.
    g.b.foreground=false;
    if(kind==='Morgana.W'){
      const n=ally?'w_tar_update':'w_tar__enemy_update',k=clamp((age+.08)/.31)*clamp(left/.23);
      g.floor(n,0,p,d*1.14,k*.85);
      g.quad(n,ally?9:11,p,d,d,-age*.11,.89*k,.39,{ground:true,disc:true});
      g.model(n,2,p,yaw(age*.43,r/95,4.8,r/95),k*.68,.47);
      g.model(n,1,p,yaw(-age*.5,r/95,4.5,r/95),k*.61,.35,{mult:true,u:age*.38});
      // The ground crack mask has a moving luminosity layer. Animating the
      // secondary UV independently keeps the cracks fixed on the ground.
      g.quad(n,ally?10:12,p,d,d,0,2.35*k,.42,{ground:true,mult:true,disc:true,u:age*.22,v:age*.16});
      g.model(n,ally?7:9,p,yaw(age*.16,r/499,1,r/499),.42*k);
      g.model(n,ally?5:7,p,yaw(age*.21,r/499,1,r/499),(ally?.18:.87)*k);
      g.flecks(n,ally?6:8,p,age,r*.91,15,k*2.12,91);
      g.flecks(n,ally?8:10,p,age+1.3,r*.86,11,k*1.21,55);
      if(age<.43){
        const s=age/.43;
        g.model('w_cas',5,p,yaw(s*2,3,1.42,3),.63*(1-s),s);
        g.model('w_cas',3,p,yaw(-s*3.8,3.1,1.34,3.1),1.36*(1-s),.32,{mult:true,u:s});
        g.model('w_cas',9,p,yaw(s*3.9,1.82,1.66,1.82),1.25*(1-s),.28,{mult:true,v:s})
      }
    }else if(kind==='Leona.R'){
      const n=ally?'r_hit_aoe_green':'r_hit_aoe_red',k=clamp(1-left/.68);
      g.floor(n,3,p,d*1.4,1,k);
      g.floor(n,2,p,d*1.4,1.27,k);
      g.floor(n,5,p,d*.59,1,k);
      g.floor(n,4,p,d*.59,.97,k);
      g.floor(n,1,p,d*(1.23-.41*k),.16+.23*k,.18+k*.63,-k*2.7);
      g.floor(n,0,p,d*1.65,k*.18,.47)
    }
    g.b.foreground=false
  }
  function solar(g,p,r,k){
    const n='r_hit_impact',s=.18+Math.sqrt(k),d=2*r;
    g.b.foreground=true;
    g.floor(n,0,p,d*1.12,(1-k)*.52,.36);
    g.floor(n,3,p,d*1.06,(1-k)*.46,.3);
    g.floor(n,5,p,d*s*1.53,(1-k)*.18,.43,k);
    g.light(n,7,pos(p,58),d*.54,1.28*(1-k));
    g.model(n,14,p,yaw(k*2,.81,4,.81),.58*(1-k),.31);
    g.model(n,10,p,yaw(-k*3,s*r/163,1,s*r/163),.61*(1-k),.36);
    for(let i=0;i<136;i++){
      const theta=i*TAU/136+noise(i)*.052;
      const distance=r*(.62+.33*k+noise(i+3)*.19);
      const q={x:p.x+distance*Math.cos(theta),y:p.y,z:p.z+distance*Math.sin(theta)};
      const length=(116+noise(i+7)*147)*(1-.67*k);
      g.quad(n,i%5===0?2:1,q,23+23*noise(i+4),length,Math.PI/2-theta,2.14*(1-k),.42,{ground:true})
    }
    g.flecks(n,25,p,k*.44,r*.85,22,1-k,244);
    g.b.foreground=false
  }
  return {flight,area,solar,kinds}
})();
