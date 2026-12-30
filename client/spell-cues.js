// Map public display samples to the original Skin0 event names. An event
// can cross the render clock before its matching post-hit sample is visible.
// In particular, never turn a disappearing missile into a damage event.
globalThis.RiftSpellCues=(()=>{
  const key=id=>id==null?null:id.slot+'/'+id.generation;
  const dt=RiftContent.tick_ms/1000, ticks=s=>Math.ceil(s/dt);
  const distance=(a,b)=>Math.hypot(a.x-b.x,a.y-b.y);
  const alive=u=>u&&u.hp>0;
  const healed=(u,last)=>last&&u.max_hp===last.max_hp&&u.hp-last.hp>.01;
  const kit=h=>RiftContent.abilities?.find(row=>row.key===h.toLowerCase())?.spells;
  const recovery=kit('Garen')?.[0].effects[0].basic_effects[0].ModifyStat.values;
  const lifesteal=kit('Morgana')?.[0].effects[0].basic_effects[0].Heal.amount.damage_dealt;
  const inner=kit('Darius')?.[1].stats.inner[0]??240;
  const windups={
    Ashe:{Q:'AsheQAttack_OnBuffCast',W:'Volley_OnCast',E:'AsheSpiritOfTheHawk_OnCast',R:'EnchantedCrystalArrow_OnCast'},
    Garen:{Q:'GarenQ_OnCast',W:'GarenW_OnCast',E:'GarenE_OnCast',R:'GarenR_OnCast'},
    MasterYi:{Q:'AlphaStrike_missilecast',W:'Meditate_OnCast',E:'WujuStyle_OnCast',R:'Highlander_OnBuffActivate'},
    Ahri:{Q:'AhriQ_OnCast',W:'AhriW_OnCast',E:'AhriE_OnCast',R:'AhriR_OnCast'},
    Leona:{Q:'LeonaShieldOfDaybreak_OnCast',W:'LeonaSolarBarrier_OnCast',E:'LeonaZenithBlade_OnCast',R:'LeonaSolarFlare_OnCast'},
    Ezreal:{Q:'EzrealQ_OnCast',W:'EzrealW_OnCast',E:'EzrealE_OnCast',R:'EzrealR_OnCast'},
    Darius:{Q:'DariusCleave_OnCast',W:'DariusNoxianTacticsONH_OnCast',E:'DariusAxeGrabCone_OnCast',R:'DariusExecute_OnCast'},
    Vi:{Q:'ViQ_OnCast',E:'ViE_OnCast',R:'ViR_OnCast'},
    Lux:{Q:'LuxLightBinding_OnCast',W:'LuxPrismaticWave_OnCast',E:'LuxLightStrikeKugel_OnCast',R:'LuxR_OnCast'},
    Morgana:{Q:'MorganaQ_OnCast',W:'MorganaW_cast',R:'MorganaR_cast_others'},
    Nasus:{Q:'NasusQ_OnCast',W:'NasusW_OnCast',E:'NasusE_cast',R:'NasusR_OnCast'},
    Amumu:{Q:'BandageToss_OnCast',E:'Tantrum_OnCast',R:'CurseoftheSadMummy_OnCast'},
    Kassadin:{Q:'NullLance_OnCast',W:'NetherBlade_OnCast',E:'ForcePulse_OnCast',R:'RiftWalk_OnCast'},
    Blitzcrank:{Q:'RocketGrab_OnCast',W:'Overdrive_OnCast',E:'PowerFist_OnCast',R:'StaticField_OnCast'},
    Veigar:{Q:'VeigarBalefulStrike_OnCast',W:'VeigarDarkMatter_OnCast',E:'VeigarEventHorizon_OnCast',R:'VeigarR_OnCast'}
  };
  // Aura names here come from the native Play events. Some abilities end
  // with a Stop fade only. They deliberately have no invented exit sound.
  const buffs={
    'Garen.Q':['GarenQ_OnBuffActivate','GarenQ_OnBuffDeactivate',4.5],
    'Garen.W':['GarenW_OnBuffActivate','GarenW_OnBuffDeactivate',4],
    'Garen.E':['GarenE_OnBuffActivate','GarenE_OnBuffDeactivate',3],
    'MasterYi.W':['Meditate_OnBuffActivate','Meditate_OnBuffDeactivate',4],
    'MasterYi.E':['WujuStyleSuperCharged_OnBuffActivate','WujuStyleSuperCharged_OnBuffDeactivate',5],
    'MasterYi.R':['Highlander_trail','Highlander_OnBuffDeactivate',7],
    'Ahri.W':['AhriW_OnBuffActivate','stop:AhriW_OnBuffActivate',5],
    'Ahri.R':['AhriR_OnBuffActivate','AhriR_OnBuffDeactivate',15],
    'Leona.Q':['LeonaShieldOfDaybreak_OnBuffActivate',null,6],
    'Leona.W':['LeonaSolarBarrier_OnBuffActivate',null,3],
    'Darius.W':['DariusNoxianTacticsONH_OnBuffActivate','DariusNoxianTacticsONH_OnBuffDeactivate',4],
    'Vi.E':['ViE_OnBuffActivate','ViE_OnBuffDeactivate',6],
    'Vi.P':['ViPassiveBuff_OnBuffActivate','ViPassiveBuff_OnBuffDeactivate',3],
    'Morgana.E':['MorganaE_OnBuffActivate','MorganaE_OnBuffDeactivate',5],
    'Nasus.Q':['NasusQ_OnBuffActivate','NasusQ_OnBuffDeactivate',10],
    'Nasus.W':['NasusW_loop','NasusW_OnBuffDeactivate',5],
    'Nasus.R':['NasusR_loop','NasusR_OnBuffDeactivate',15],
    'Kassadin.Q':['NullLance_OnBuffActivate','NullLance_OnBuffDeactivate',1.5],
    'Kassadin.W':['NetherBlade_OnBuffActivate','NetherBlade_OnBuffDeactivate',5],
    'Blitzcrank.P':['ManaBarrier_OnBuffActivate',null,10],
    'Blitzcrank.W':['Overdrive_OnBuffActivate','Overdrive_OnBuffDeactivate',5],
    'Blitzcrank.E':['PowerFist_OnBuffActivate',null,5]
  };
  const flights={
    'Ashe.Q':'AsheQAttack_OnMissileLaunch','Ashe.W':'VolleyAttackWithSound_OnMissileLaunch',
    'Ashe.E':'AsheSpiritOfTheHawk_OnMissileLaunch','Ashe.R':'EnchantedCrystalArrow_OnMissileLaunch',
    'Ahri.Q':'AhriQMissile_OnMissileLaunch','Ahri.W':'AhriWDamageMissile_missilelaunch',
    'Ahri.E':'AhriEMissile_OnMissileLaunch','Ahri.R':'AhriRMissile_OnMissileLaunch',
    'Ezreal.Q':'EzrealQ_OnMissileLaunch','Ezreal.W':'EzrealW_OnMissileLaunch',
    'Ezreal.E':'EzrealEMissile_OnMissileLaunch','Ezreal.R':'EzrealR_OnMissileLaunch',
    'Leona.E':'LeonaZenithBladeMissile_OnMissileLaunch','Lux.Q':'LuxLightBindingDummy_OnMissileLaunch',
    'Lux.W':'LuxPrismaticWaveMissile_OnMissileLaunch','Lux.E':'LuxLightStrikeKugel_OnMissileLaunch',
    'Morgana.Q':'MorganaQ_OnMissileLaunch','Amumu.Q':'BandageToss_missilelaunch',
    'Kassadin.Q':'NullLance_OnMissileLaunch','Blitzcrank.Q':'RocketGrabMissile_OnMissileLaunch',
    'Veigar.Q':'VeigarBalefulStrikeMis_OnMissileLaunch','Veigar.R':'VeigarR_OnMissileLaunch'
  };
  const impacts={
    'Ashe.Q':'AsheQAttack_OnHit','Ashe.W':'VolleyAttack_OnHit','Ashe.R':'EnchantedCrystalArrow_hit',
    'Ahri.W':'AhriWDamageMissile_hit','Ahri.E':'AhriEMissile_hit','Ahri.R':'AhriRMissile_OnHit',
    'Ezreal.Q':'EzrealQ_OnHit','Ezreal.W':'EzrealW_OnHit','Ezreal.E':'EzrealEMissile_OnHit','Ezreal.R':'EzrealR_OnHit',
    'Morgana.Q':'MorganaQ_OnHit','Amumu.Q':'BandageToss_hit','Kassadin.Q':'NullLance_OnHit',
    'Blitzcrank.Q':'RocketGrabMissile_OnHit','Veigar.Q':'VeigarBalefulStrikeMis_OnHit','Veigar.R':'VeigarR_OnHit'
  };
  const missileSlot=p=>p.kind?.Spell?.[1]??({Flurry:'Q',Volley:'W',Crystal:'R',Hawk:'E'})[p.kind];
  const passiveSources={Ashe:'AsheBasicAttack_OnHit',Ezreal:'EzrealPassiveStacks',Morgana:'MorganaPassive',
    Nasus:'SoulEater',Amumu:'CursedTouch',Kassadin:'VoidStone',Veigar:'PhenomenalEvilPower'};
  const areaCode=(name,slot)=>10+4*RiftContent.champions.findIndex(h=>h.key===name)+'QWER'.indexOf(slot);
  const areas={Amumu:areaCode('amumu','W'),Nasus:areaCode('nasus','E'),Veigar:areaCode('veigar','E')};
  const sec=(tick,start)=>(tick-start)*dt;

  class Tracker{
    constructor(){this.reset()}
    reset(){
      this.actors=new Map();this.old=new Map();this.marks=new Map();
      this.shots=[];this.waiting=[];
      this.sample=null;this.lastEvent=-1;this.out=[]
    }
    play(a,slot,phase,event,pos=a.u.pos,group=null,options={}){
      if(!event)return;
      this.out.push({op:'play',hero:a.hero,owner:a.id,slot,phase,event,tick:this.now,
        pos,group:group&&slot+'/'+group,...options})
    }
    stop(a,slot,group,fade=65){
      this.out.push({op:'stop',owner:a.id,slot,group:slot+'/'+group,fade,tick:this.now})
    }
    link(a,event,pos){
      // These passives do not resolve to an independent Play action
      // in the supplied base banks. The triggering AA/ability is audible once.
      this.out.push({op:'link',hero:a.hero,owner:a.id,slot:'P',phase:'passive',event,
        trigger:passiveSources[a.hero],tick:this.now,pos})
    }
    cast(a,slot,tick,finish){
      let x=a[slot];
      if(x?.start===tick){if(finish!=null)x.finish=finish;return x}
      const tag=a.hero+'.'+slot;
      let name=windups[a.hero][slot];
      if(tag==='Ashe.W'&&a.self&&this.frame.me.rank?.[1]>1)
        name='VolleyRank'+this.frame.me.rank[1]+'_OnCast';
      if(tag==='Morgana.R'&&a.self)name='MorganaR_cast_self';
      x=a[slot]={start:tick,finish,contacts:0};
      if(tag==='Kassadin.E')this.play(a,slot,'sustain','ForcePulse_loop_buffactivate',a.u.pos,'charge');
      if(tag==='Morgana.R')x.links=new Set();
      if(tag==='Lux.Q')x.bound=new Map();
      this.play(a,slot,'cast',name,a.u.pos,'cast');
      return x
    }
    activate(a,slot,tick,target=null){
      const def=buffs[a.hero+'.'+slot];
      if(!def)return;
      if(a.buffs.has(slot))this.stop(a,slot,'buff');
      a.buffs.set(slot,{start:tick,until:tick+ticks(def[2]),target,end:def[1]});
      this.play(a,slot,'sustain',def[0],this.units.get(target)?.pos??a.u.pos,'buff')
    }
    deactivate(a,slot,silent=false){
      const b=a.buffs.get(slot);
      if(!b)return;
      a.buffs.delete(slot);this.stop(a,slot,'buff');
      if(!silent)this.play(a,slot,'end',b.end,this.units.get(b.target)?.pos??a.u.pos)
    }
    order(a,e){
      const {hero,u}=a,slot=e.kind?.Release??e.kind?.Channel;
      const target=key(e.target),tick=e.tick;
      if(e.kind==='Interrupted'||e.kind?.ChannelComplete){
        if(hero==='MasterYi'&&a.buffs.has('W'))this.deactivate(a,'W');
        if(hero==='Vi'&&a.Q?.charging){
          this.stop(a,'Q','charge');a.Q.charging=false;
          this.play(a,'Q','end','ViQ_OnBuffDeactivate')
        }
        for(const k of 'QWER')if(a[k]&&a[k].release==null){
          this.stop(a,k,'cast');delete a[k]
        }
        return
      }
      if(e.kind==='Basic'){
        a.armed=u.attack_buff??this.old.get(a.id)?.attack_buff??(u.garen_q_active?'Q':null);
        return
      }
      if(e.kind==='BasicRelease'){
        const enhanced=a.armed??this.old.get(a.id)?.attack_buff;
        a.basic={tick,target,enhanced};a.armed=null;
        if(hero==='Nasus'&&enhanced==='Q')this.play(a,'Q','cast','NasusQAttack_OnCast');
        if(hero==='Garen'&&a.buffs.has('Q'))this.play(a,'Q','hit','GarenQAttack_OnCast');
        if(hero==='Leona'&&enhanced==='Q')this.play(a,'Q','cast','LeonaShieldOfDaybreakAttack_OnCast');
        if(hero==='Darius'&&enhanced==='W')this.play(a,'W','cast','DariusNoxianTacticsONHAttack_OnCast');
        if(hero==='Vi'&&enhanced==='E'){
          this.play(a,'E','cast','ViEAttack_OnCast');
          this.play(a,'E','flight','ViEAttack_missilelaunch',u.pos,'cone')
        }
        if(hero==='MasterYi'&&a.buffs.has('E')){
          const double=a.stack===3;
          a.wujuAlt=!a.wujuAlt;
          const type=double?'doublestrikewuju':a.wujuAlt?'basicwuju':'basic2wuju';
          this.play(a,'E','hit','MasterYiBasicAttack_'+type,u.pos,null,{scale:.68})
        }
        return
      }
      if(!slot)return;
      const name=hero+'.'+slot,prior=a[slot];
      // A pose starts on the windup. The Release confirms the action and
      // launches its missile; skip a second cast when both are visible.
      const x=prior&&(prior.start===tick||prior.finish===tick||prior.charging)?
        prior:this.cast(a,slot,tick);
      x.target=target;
      if(e.kind.Channel&&name==='Vi.Q'){
        x.charging=true;
        this.play(a,slot,'sustain','ViQVFX_OnBuffActivate',u.pos,'charge');
        return
      }
      x.release=tick;
      if(name==='Morgana.E'){
        const shield=this.units.get(target);
        this.play(a,slot,'cast',target===key(this.frame.me?.id)?'MorganaE_cast_self':'MorganaE_cast_others',shield?.pos)
      }
      if(name==='Ahri.R')a.dashes++;
      if((name!=='Ahri.R'||!a.buffs.has(slot))&&name!=='Kassadin.Q')
        this.activate(a,slot,tick,name==='Morgana.E'||name==='Nasus.W'?target:null);
      switch(name){
        case 'Nasus.R':this.play(a,slot,'sustain','NasusR_OnBuffActivate');break;
        case 'Kassadin.E':this.stop(a,slot,'charge');break;
        case 'Kassadin.R':this.play(a,slot,'hit','RiftWalk_buffactivate');break;
        case 'Ashe.Q':this.stop(a,slot,'ready');break;
        case 'Ashe.W':this.play(a,slot,'flight','VolleyAttack_OnCast',u.pos,'fan',{scale:.6});break;
        case 'MasterYi.W':this.play(a,slot,'cast','Meditate_foley',u.pos,null,{scale:.6});break;
        case 'Ezreal.E':this.play(a,slot,'end','EzrealE_return');break;
        case 'Ezreal.R':this.play(a,slot,'cast','EzrealR_OnMissileCast',u.pos,null,{scale:.72});break;
        case 'Vi.Q':
          if(x.charging){this.stop(a,slot,'charge');x.charging=false}
          this.play(a,slot,'cast','ViQMissile_OnMissileCast');
          this.play(a,slot,'flight','ViQMissile_OnMissileLaunch',u.pos,'dash');break;
        case 'Vi.R':
          this.play(a,slot,'sustain','ViR_buffactivate_loop',u.pos,'dash');
          this.play(a,slot,'flight','ViRTarget_buffactivate',this.units.get(target)?.pos,'target');break;
        case 'Lux.R':
          this.play(a,slot,'hit','LuxRBeam_beammiddle',u.pos,null,{scale:.7});
          this.play(a,slot,'end','LuxRBeam_beamend',u.pos,null,{scale:.55});break
      }
    }
    missile(a,slot,shots){
      const x=a[slot],tag=a.hero+'.'+slot;
      if(!x||x.release==null||!flights[tag])return;
      const current=shots[0];
      if(!current){
        if(!x.flight)return;
        this.stop(a,slot,'flight');x.flight=false;
        if(tag==='Ashe.W')this.stop(a,slot,'fan');
        if(tag==='Ahri.Q'&&x.back&&distance(x.last,a.u.pos)<280)
          this.play(a,slot,'end','AhriQReturnMissile_buffdeactivate');
        return
      }
      if(!x.flight){
        if(tag==='Ashe.Q')this.play(a,slot,'cast','AsheQAttack_OnCast',a.u.pos,null,{scale:.6});
        if(tag==='Ahri.W')this.deactivate(a,'W');
        this.play(a,slot,'flight',flights[tag],current.pos,'flight',{loop:tag==='Ashe.R'});
        x.flight=true;x.dir=current.dir;
      }
      if(tag==='Ahri.Q'&&!x.back&&x.dir&&current.dir&&
          (current.speed<150||current.dir.x*x.dir.x+current.dir.y*x.dir.y<0)){
        this.stop(a,slot,'flight');x.back=true;x.contacts=0;
        this.play(a,slot,'flight','AhriQReturnMissile_OnMissileLaunch',current.pos,'flight')
      }
      x.last=current.pos
    }
    // Damage carries source and target, but no ability ID. Prefer an
    // observed flight at the contact point. An unrelated projectile in
    // progress or a late bleed tick must not create a second skill sound.
    contactShot(a,enemy,target){
      let found;
      for(const p of this.shots){
        if(key(p.owner)!==a.id||p.target&&key(p.target)!==target)continue;
        const slot=missileSlot(p)??(p.kind==='Attack'?'AA':null);
        if(!slot)continue;
        // The returning orb accelerates from almost stationary. A buffered
        // sample may cover more ground than the previous velocity predicts.
        const travel=slot==='Q'&&a.hero==='Ahri'&&a.Q?.last?distance(p.pos,a.Q.last):0;
        const reach=p.radius+enemy.radius+Math.max(travel,p.speed*dt*(1+this.span));
        if(distance(p.pos,enemy.pos)>reach)continue;
        if(found&&found!==slot)return null;
        found=slot
      }
      return found
    }
    impact(a,e,killed){
      const {u,hero}=a,k=key(e.target),now=this.now,t=e.tick;
      const dst=this.units.get(k),last=this.old.get(k),victim=dst??last;
      if(!victim)return;
      const pos=victim.pos,fx=dst?.effects??{},tick=this.next;
      const basic=a.basic?.tick===t&&a.basic.target===k;
      const recent=(slot,seconds)=>a[slot]?.release!=null&&
        t>=a[slot].release&&sec(t,a[slot].release)<=seconds;
      const hit=(slot,event,options)=>this.play(a,slot,'hit',event,pos,null,options);
      const mark=()=>{if(dst?.marked>0&&!this.ambiguous.has(k))this.marks.set(k,a.id)};
      const shot=this.contactShot(a,victim,k);
      const {Q,W,E,R}=a;
      // Void Stone has no separate sound. Keep the incoming spell's own
      // impact, once, and report its resolved source for the review.
      if(victim.champion==='Kassadin'&&this.actors.has(k)&&shot&&e.value>0){
        const incoming=hero==='Lux'&&shot==='Q'?'LuxLightBindingMis_OnBuffActivate':
          ['Amumu','Morgana','Ezreal','Veigar','Kassadin','Blitzcrank'].includes(hero)&&impacts[hero+'.'+shot];
        if(incoming)this.link(this.actors.get(k),incoming,pos)
      }
      if(hero==='Nasus'){
        if(basic&&a.basic.enhanced==='Q')hit('Q','NasusQAttack_OnHit');
        if(basic&&healed(u,a.last))this.link(a,'NasusBasicAttack_OnHit',u.pos);
        return
      }
      if(hero==='Amumu'){
        if(basic&&dst?.marked&&!this.ambiguous.has(k))this.link(a,'AmumuBasicAttack_OnHit',pos);
        if(E?.release===t)hit('E','Tantrum_hit');
        else if(R?.release===t){
          if(!R.hit)this.play(a,'R','hit','CurseoftheSadMummy_hitlocation');
          R.hit=t;hit('R','CurseoftheSadMummy_hit')
        }
        else if(!basic&&!Q?.hit&&recent('Q',1.2)&&(shot==='Q'||u.dash)&&fx.stunned>t){
          Q.hit=t;hit('Q',impacts['Amumu.Q'])
        }
        return
      }
      if(hero==='Kassadin'){
        if(basic&&a.basic.enhanced==='W')hit('W','NetherBlade_hit');
        else if(E?.release===t)hit('E','ForcePulse_OnHit');
        else if(!basic&&Q?.target===k&&!Q.hit&&R?.release!==t&&recent('Q',1.25)&&
                (shot==='Q'||t-Q.release<=3)){
          Q.hit=t;hit('Q',impacts['Kassadin.Q'])
        }
        return
      }
      if(hero==='Blitzcrank'){
        if(basic&&dst?.marked&&!this.ambiguous.has(k)){
          a.bolts??=new Map();
          if(!a.bolts.has(k)){
            a.bolts.set(k,t+ticks(1));
            this.play(a,'R','sustain','StaticField_OnBuffActivate',pos)
          }
        }
        if(basic&&a.basic.enhanced==='E')hit('E','PowerFist_hit');
        else if(R?.release===t)hit('R','StaticField_hit');
        else if(!basic&&recent('Q',1.2)&&!Q.hit&&fx.stunned>t&&(shot==='Q'||t-Q.release<=3)){
          Q.hit=t;hit('Q',impacts['Blitzcrank.Q'])
        }else if(!basic&&a.bolts?.has(k)&&Math.abs(a.bolts.get(k)-t)<=1){
          hit('R','StaticField_hit');
          if(dst?.marked)a.bolts.set(k,t+ticks(1));else a.bolts.delete(k)
        }
        return
      }
      if(hero==='Veigar'){
        let event;
        if(!basic&&R?.target===k&&!R.hit&&recent('R',1.5)&&(shot==='R'||t-R.release<=3)){
          R.hit=t;event=impacts['Veigar.R'];hit('R',event)
        }else if(!basic&&recent('Q',1.1)&&(shot==='Q'||t-Q.release<=2)){
          event=impacts['Veigar.Q'];hit('Q',event)
        }else if(!basic&&W?.field&&Math.abs(W.field.until-t)<=1)event='VeigarDarkMatter_hit';
        else if(!basic&&fx.stunned>t&&E?.field)event='VeigarEventHorizon_loop';
        if(event&&a.self&&this.frame.me.stacks>a.stack)this.link(a,event,u.pos);
        return
      }
      if(hero==='Ashe'){
        if(shot==='AA'&&dst&&fx.slowed>tick&&fx.slowed!==last?.effects.slowed)
          this.link(a,'AsheBasicAttack_OnHit',pos);
        if(shot&&impacts['Ashe.'+shot])hit(shot,impacts['Ashe.'+shot],{scale:shot==='Q'?.52:1});
        else if(!shot&&fx.stunned>tick&&recent('R',.20))hit('R',impacts['Ashe.R']);
        return
      }
      if(hero==='Garen'){
        if(R?.target===k&&R.release===t){
          hit('R','GarenR_OnHit');
          if(killed)hit('R','GarenR_buffactivate')
        }
        else if(!basic&&recent('E',3.18)&&(u.spin||a.last?.spin))
          hit('E','GarenE_hit',{scale:.75});
        return
      }
      if(hero==='MasterYi'){
        if(!basic&&recent('Q',1.1)&&(!a.double||sec(t,a.double)>.29))
          hit('Q','AlphaStrike_hit',{scale:.84});
        return
      }
      if(hero==='Ahri'){
        if(shot==='Q'&&Q){
          hit('Q',Q.back?'AhriQReturnDamage_hit':'AhriQDamage_hit',{contact:Q.contacts++})
        }else if(shot&&impacts['Ahri.'+shot])hit(shot,impacts['Ahri.'+shot]);
        if(killed&&last?.champion&&healed(u,a.last)){
          this.play(a,'P','flight','AhriPassiveMissile_missilelaunch',pos);
          this.play(a,'P','passive','AhriPassive_hit',u.pos);
          this.play(a,'P','sustain','AhriPassiveMissile_buffactivate',u.pos)
        }
        return
      }
      if(hero==='Leona'){
        if(basic&&a.basic.enhanced==='Q'){
          hit('Q','LeonaShieldOfDaybreakAttack_hit');mark()
        }else if(shot==='E'){
          hit('E',victim.champion?'LeonaZenithBladeMissile_hitchampion':'LeonaZenithBladeMissile_hit');
          mark()
        }else if(!basic&&recent('W',3.3)&&sec(t,W.release)>2.7){
          if(!W.hit){
            W.hit=t;
            hit('W','LeonaSolarBarrier_hit');
            this.stop(a,'W','buff');
            this.play(a,'W','sustain','LeonaSolarBarrier2_OnBuffActivate',u.pos,'buff');
            const shield=a.buffs.get('W');
            if(shield)shield.until=t+ticks(3)
          }
          mark()
        }else if(!basic&&recent('R',1.2)&&(fx.stunned>tick||fx.slowed>tick)){
          if(!R.hit){hit('R','LeonaSolarFlare_hit');R.hit=t}
          mark()
        }
        return
      }
      if(hero==='Ezreal'){
        if(shot&&impacts['Ezreal.'+shot]){
          a.lastSkillHit=impacts['Ezreal.'+shot];hit(shot,a.lastSkillHit);
          if(shot==='W')mark()
        }
        return
      }
      if(hero==='Darius'){
        if(R?.target===k&&R.release===t){
          hit('R','DariusExecute_OnHit');
          if(killed)hit('R','DariusExecute_hit_kill')
        }else if(basic&&a.basic.enhanced==='W')hit('W','DariusNoxianTacticsONHAttack_OnHit');
        else if(!basic&&Q?.finish===t){
          const blade=distance(u.pos,pos)>inner;
          hit('Q',blade?'DariusCleave_hit_outter':'DariusCleave_hit_inner')
        }
        if((dst?.marked>=5&&last?.marked<5&&!this.ambiguous.has(k))||
           (killed&&R?.release===t&&R.target===k)){
          if(!a.might){
            this.play(a,'P','passive','DariusHemoMax_OnBuffActivate');
            this.play(a,'P','sustain','DariusHemoMax_loop',u.pos,'might',{loop:true})
          }
          a.might=t+ticks(5)
        }else if(a.might&&dst?.champion&&basic)a.might=t+ticks(5);
        return
      }
      if(hero==='Vi'){
        if(last?.marked===2&&!dst?.marked&&!this.ambiguous.has(k)&&(basic||recent('Q',.65)))
          hit('W',victim.champion?'ViWBuff_hit_champ':'ViWBuff_hit_minion');
        if(basic&&a.basic.enhanced==='E')hit('E','ViEAttack_OnHit');
        else if(!basic&&recent('R',2.6)&&!R.hit&&R.target===k){
          hit('R','ViRDunkTarget_land');this.stop(a,'R','dunk');R.hit=t
        }else if(!basic&&recent('Q',.65))hit('Q',victim.champion?'ViQ_hit_champ':'ViQ_hit_minion');
        else if(!basic&&recent('R',2)&&!R.hit&&R.target!==k&&fx.stunned>tick)
          hit('R','ViRKnockback_OnBuffActivate');
        return
      }
      if(hero==='Lux'){
        if((shot==='Q'||recent('Q',.18))&&fx.rooted>tick&&fx.rooted!==last?.effects.rooted&&Q){
          this.play(a,'Q','hit','LuxLightBindingMis_OnBuffActivate',pos,'root'+k);
          Q.bound.set(k,fx.rooted)
        }
        if(E?.field&&shot!=='AA')E.burst=tick;
        if(R?.release===t||shot==='Q'||E?.field||E?.burst===tick)mark();
        return
      }
      if(hero==='Morgana'){
        if(shot==='Q'||fx.rooted>tick&&fx.rooted!==last?.effects.rooted&&recent('Q',.19))
          hit('Q','MorganaQ_OnHit');
        if(R?.release===t){
          R.links.add(k);
          this.play(a,'R','sustain',this.self===k?'MorganaR_hit_self':'MorganaR_hit_others',pos,'chain'+k)
        }else if(R?.links.has(k)&&fx.stunned>tick&&fx.stunned!==last?.effects.stunned){
          if(!R.burst)hit('R','MorganaR_detonate');
          R.burst=t
        }
        if(shot!=='AA'&&!basic&&e.value>0&&healed(u,a.last)&&a.healing!==now&&
           u.hp-a.last.hp>=Math.min(e.value*lifesteal,u.max_hp-a.last.hp)-.01){
          const source=R?.release===t?(this.self===k?'MorganaR_hit_self':'MorganaR_hit_others'):
            R?.burst===t?'MorganaR_detonate':
            shot==='Q'?'MorganaQ_OnHit':W?.field||W?.release===t?'MorganaW_cast':null;
          if(source){this.link(a,source,u.pos);a.healing=now}
        }
      }
    }
    updateBuffs(a){
      const {hero,u,last,Q,W,E,R}=a,t=this.next;
      for(const [slot,b] of a.buffs){
        if(t<=b.start)continue;
        const tag=hero+'.'+slot,v=this.units.get(b.target);
        // The sample numbered N contains outcomes through tick N-1.
        // Wait for the hit at the deadline before deciding that W missed.
        let off=t>b.until;
        if(tag==='Garen.Q')off||=!u.garen_q_active;
        if(tag==='Garen.E')off||=!u.spin;
        if(tag==='Vi.E'||tag==='Darius.W'||tag==='Leona.Q')off||=u.attack_buff!==slot;
        if(tag==='Vi.P')off||=!u.effects.shield;
        if(tag==='Nasus.Q'||tag==='Kassadin.W'||tag==='Blitzcrank.E')off||=u.attack_buff!==slot;
        if(tag==='Blitzcrank.P')off||=!u.effects.shield;
        if(tag==='Blitzcrank.W')off||=u.effects.haste<=t;
        if(tag==='Kassadin.Q')off||=!u.effects.magic_shield;
        if(tag==='Nasus.R')off||=u.radius<=80;
        if(tag==='Nasus.W'){
          if(!alive(v)){this.deactivate(a,slot,true);continue}
          off||=v.effects.slowed<=t
        }
        if(tag==='Morgana.E'){
          if(!alive(v)){this.deactivate(a,slot,true);continue}
          off||=!v.effects.magic_shield
        }
        if(tag==='Leona.W'&&off&&!W.hit)
          this.play(a,slot,'end','LeonaSolarBarrier_hitwhiff');
        if(tag==='MasterYi.R'&&u.effects.haste>t)off=false;
        if(tag==='Ahri.R'){
          if(a.self){
            if(this.frame.me.recast_until>t)b.until=this.frame.me.recast_until;
            off=this.frame.me.recasts===0&&!u.dash||t>=b.until
          }else off||=a.dashes>=3&&!u.dash
        }
        if(off){this.deactivate(a,slot);if(tag==='Ahri.R')a.dashes=0}
      }
      if(!last)return;
      const me=this.frame.me,stack=me?.stacks;
      if(hero==='Kassadin'&&Q&&u.effects.magic_shield>0&&!last.effects.magic_shield&&sec(t,Q.start)<.55)
        this.activate(a,'Q',t);
      if(hero==='Blitzcrank'){
        if(u.effects.shield>0&&!last.effects.shield&&last.hp>u.hp&&u.hp<=u.max_hp*.30)
          this.activate(a,'P',t);
        if(last.effects.shield>0&&last.effects.shield>u.effects.shield&&a.barrier&&u.hp<last.hp)
          this.play(a,'P','hit','ManaBarrier_hit');
        a.barrier=a.buffs.has('P');
        if(a.bolts)for(const [id,due] of a.bolts)
          if(t>due+2||!alive(this.units.get(id)))a.bolts.delete(id)
      }
      if(hero==='Garen'){
        if(u.hp<last.hp-.01){
          a.hurt=t;
          if(a.regen){this.stop(a,'P','heal');a.regen=false}
        }else if(a.hurt!=null&&healed(u,last)){
          const gain=u.hp-last.hp,bonus=u.max_hp*recovery[u.level-1]/1000;
          if(sec(t,a.hurt)<8){if(gain<bonus)a.natural=gain}
          else if(!a.regen&&gain>=(a.natural??0)+.85*bonus&&gain<=(a.natural??bonus)+1.15*bonus){
            this.play(a,'P','passive','GarenRecouperate1_buffactivate',u.pos,'heal');
            this.play(a,'P','sustain','GarenRecouperate1_OnBuffActivate',u.pos,'heal');
            a.regen=true
          }
        }
        if(a.regen&&u.hp>=u.max_hp){this.stop(a,'P','heal');a.regen=false}
      }
      if(hero==='Ashe'&&a.self){
        if(a.focus<4&&me.focus===4)this.play(a,'Q','ready','AsheQCastReady_OnBuffActivate',u.pos,'ready');
        if(a.focus===4&&me.focus<4)this.stop(a,'Q','ready');
        a.focus=me.focus
      }
      if(hero==='MasterYi'&&a.self&&a.stack===3&&stack===0&&a.basic&&sec(t,a.basic.tick)<.23){
        a.double=a.basic.tick;
        const enemy=this.units.get(a.basic.target)??this.old.get(a.basic.target);
        const material=enemy?.champion?globalThis.RiftAttackSounds?.[enemy.champion]?.armor:
          ['Turret','Ward','Siege','Super','Nexus','Inhibitor'].includes(enemy?.kind)?'Stone':'Flesh';
        this.play(a,'P','passive','MasterYiDoubleStrike_OnCast');
        this.play(a,'P','hit','MasterYiDoubleStrike_OnHit',enemy?.pos,null,{material,scale:.8})
      }
      if(hero==='Ezreal'&&a.self&&stack>a.stack&&a.lastSkillHit)
        this.link(a,a.lastSkillHit,u.pos);
      if(hero==='Ahri'&&a.self&&a.stack>=8&&stack===0&&healed(u,last))
        this.play(a,'P','passive','AhriPassive_minionheal_buffactivate');
      if(a.self)a.stack=stack;
      if(hero==='Vi'&&u.effects.shield>last.effects.shield&&
          (Q?.release!=null&&sec(t,Q.release)<.8||R?.hit!=null&&sec(t,R.hit)<.3||
           a.basic?.enhanced==='E'&&sec(t,a.basic.tick)<.3))
        this.activate(a,'P',t);
      if(hero==='Darius'){
        if(Q?.finish&&t>Q.finish&&!Q.ended){
          Q.ended=true;this.play(a,'Q','end','DariusQCast_OnBuffDeactivate')
        }
        if(a.might&&t>=a.might){this.stop(a,'P','might');a.might=null}
        if(E?.release!=null&&sec(t,E.release)<.42&&!E.hit){
          for(const [k,dst]of this.units){
            if(!alive(dst)||dst.team===u.team||dst.effects.stunned<=t||dst.effects.slowed<=t)continue;
            const prev=this.old.get(k);
            if(!prev||distance(u.pos,prev.pos)>535+dst.radius||
              distance(u.pos,prev.pos)-distance(u.pos,dst.pos)<16)continue;
            this.play(a,'E','hit','DariusAxeGrabCone_OnHit',dst.pos);
            this.play(a,'E','sustain','DariusAxeGrabConeBump_buffactivate',dst.pos,'pull');
            E.hit=t;E.target=k;break
          }
        }
        if(E?.hit&&!E.closed&&!(this.units.get(E.target)?.effects.stunned>t)){
          this.stop(a,'E','pull');E.closed=true
        }
      }
    }
    updateMovement(a){
      const {hero,u,last,Q,E,R}=a,t=this.next;
      if(!last)return;
      if(hero==='Leona'&&E?.release!=null&&sec(t,E.release)<1.65){
        if(u.dash&&!last.dash){
          this.play(a,'E','flight','LeonaZenithBladeDash_missilelaunch',u.pos,'dash');E.dash=true
        }
        if(!u.dash&&last.dash&&E.dash){
          this.stop(a,'E','dash');
          this.play(a,'E','hit','LeonaZenithBladeDash_hit');E.dash=false
        }
      }
      if(hero==='Vi'&&!u.dash&&last.dash){
        if(R?.release!=null&&!(Q?.release>R.release)&&sec(t,R.release)<2.6){
          this.stop(a,'R','dash');this.stop(a,'R','target');
          const dst=this.units.get(R.target);
          if(alive(dst)&&dst.effects.stunned>t&&distance(dst.pos,u.pos)<=u.radius+dst.radius+70){
            this.play(a,'R','sustain','ViRDunkTarget_buffactivate',dst.pos,'dunk');
            this.play(a,'R','flight','ViRDunkTarget_spin',dst.pos,'dunk')
          }
        }else if(Q?.release!=null&&sec(t,Q.release)<.9){
          this.stop(a,'Q','dash');this.play(a,'Q','end','ViQ_OnBuffDeactivate')
        }
      }
      if(hero==='Lux'){
        if(Q?.bound)for(const [k,until]of Q.bound){
          const target=this.units.get(k);
          if(alive(target)&&target.effects.rooted>t&&t<until)continue;
          this.stop(a,'Q','root'+k);
          if(alive(target))this.play(a,'Q','end','LuxLightBindingMis_OnBuffDeactivate',target.pos);
          Q.bound.delete(k)
        }
        const W=a.W;
        if(W?.release!=null&&sec(t,W.release)<2.1){
          for(const [k,ally]of this.units){
            const prev=this.old.get(k);
            if(!ally.champion||!prev||ally.team!==u.team||ally.effects.shield<=prev.effects.shield)continue;
            if(k!==a.id&&!this.shots.some(p=>key(p.owner)===a.id&&missileSlot(p)==='W'&&
                distance(p.pos,ally.pos)<p.radius+ally.radius+p.speed*dt*(this.span+1)))continue;
            this.play(a,'W','hit',k===a.id?'LuxPrismaticWaveShieldSelf_buffactivate':
              'LuxPrismaticWaveShield_buffactivate',ally.pos)
          }
        }
      }
      if(hero==='Morgana'&&R?.release!=null&&!R.ended&&t>R.release){
        for(const k of R.links){
          const other=this.units.get(k);
          if(alive(other)&&other.effects.slowed>=t&&!R.burst&&sec(t,R.release)<3.2)continue;
          this.stop(a,'R','chain'+k);R.links.delete(k)
        }
        if(!R.links.size){
          R.ended=true;this.stop(a,'R','cast');this.play(a,'R','end','MorganaR_OnBuffDeactivate')
        }
      }
    }
    fields(a){
      const {hero,u}=a,t=this.next,zones=this.frame.areas??[];
      if(hero==='Amumu'){
        // The toggle has no Release. A live aura follows its owner's feet.
        const active=zones.some(z=>z.kind===areas.Amumu&&z.team===u.team&&distance(z.center,u.pos)<120);
        if(active&&!a.aura)this.play(a,'W','sustain','AuraofDespair_OnBuffActivate',u.pos,'aura',{loop:true});
        if(!active&&a.aura){
          this.stop(a,'W','aura');
          this.play(a,'W','end','AuraofDespair_OnBuffDeactivate')
        }
        a.aura=active;
        return
      }
      if(hero==='Nasus'||hero==='Veigar'){
        for(const slot of hero==='Nasus'?['E']:['W','E']){
          const x=a[slot];
          if(!x||x.done)continue;
          const code=areas[hero]-(slot==='W'?1:0);
          const field=zones.find(z=>z.kind===code&&z.team===u.team&&(!x.field||
            z.until===x.field.until&&distance(z.center,x.field.center)<1));
          if(field){
            if(!x.field&&sec(t,x.start)>.9)continue;
            x.field=field;
            if(hero==='Nasus'&&!x.began&&x.release!=null&&t>x.release+ticks(.264)){
              x.began=true;this.play(a,slot,'sustain','NasusE_hit',field.center,'field')
            }
            if(hero==='Veigar'&&slot==='E'&&!x.began&&x.release!=null&&t>x.release+ticks(.5)){
              x.began=true;
              this.play(a,slot,'sustain','VeigarEventHorizon_buffactivate',field.center,'field');
              this.play(a,slot,'sustain','VeigarEventHorizon_loop',field.center,'field')
            }
          }else if(x.field){
            if(slot==='W'&&t>=x.field.until)this.play(a,slot,'hit','VeigarDarkMatter_hit',x.field.center);
            if(x.began)this.stop(a,slot,'field');
            x.done=true;x.field=null
          }
        }
        return
      }
      if(hero==='Ashe'){
        const e=a.E;
        if(!e?.last||e.flight||e.ended)return;
        for(const z of zones)if(z.kind===0&&z.team===u.team&&sec(z.until,t)>1.5&&
            distance(e.last,z.center)<=1400*dt*(this.span+1)){
          this.play(a,'E','hit','AsheSpiritOfTheHawk_hit',z.center);
          this.play(a,'E','sustain','AsheSpiritOfTheHawk_buffactivate',z.center,'sight');
          e.ended=true;e.sight=z.until;break
        }
        return
      }
      const slot=hero==='Lux'?'E':hero==='Leona'?'R':hero==='Morgana'?'W':null;
      if(!slot)return;
      const x=a[slot];
      if(x?.release==null||x.done)return;
      const kind=10+4*RiftContent.champions.findIndex(h=>h.key===hero.toLowerCase())+'QWER'.indexOf(slot);
      const field=zones.find(z=>z.kind===kind&&z.team===u.team&&(!x.field||
        z.until===x.field.until&&z.center.x===x.field.center.x&&z.center.y===x.field.center.y));
      if(field){
        if(!x.field&&sec(t,x.release)<1.65){
          x.field=field;
          if(hero==='Lux')this.play(a,slot,'sustain','LuxLightStrikeKugel_buffactivate',field.center,'field');
          if(hero==='Leona')this.play(a,slot,'sustain','LeonaSolarFlare_buffactivate',field.center,'field')
        }
      }else if(x.field){
        x.done=true;const z=x.field;x.field=null;
        this.stop(a,slot,'field');
        // Missing enemy terrain can be fog, not a detonation.
        if(hero==='Lux'&&(z.until<=t||u.team===this.team||x.burst===t)){
          x.burst=t;this.play(a,'E','hit','LuxLightStrikeKugel_hit',z.center)
        }
        if(hero==='Leona'&&!x.hit&&z.until<=t)this.play(a,'R','end','LeonaSolarFlare_hit',z.center);
        if(hero==='Morgana')this.stop(a,'W','cast')
      }
    }
    update(f){
      const t=f.sampleTick??f.tick;
      if(this.sample!=null&&t<this.sample)this.reset();
      this.out=[];
      const fresh=t!==this.sample;
      if(!fresh&&!f.events?.length)return this.out;
      this.now=f.tick;this.frame=f;this.next=t;this.span=this.sample==null?1:Math.max(1,t-this.sample);
      this.self=key(f.me?.id);
      this.units=new Map(f.units.map(u=>[key(u.id),u]));
      this.team=this.units.get(this.self)?.team??(f.seat<5?'Blue':'Red');
      for(const [id,u]of this.units){
        if(!windups[u.champion]||!alive(u))continue;
        const a=this.actors.get(id)??{hero:u.champion,id,buffs:new Map(),dashes:0};
        this.actors.set(id,a);
        a.last=this.old.get(id);a.u=u;a.self=id===this.self;
        if(!fresh)continue;
        a.lastSkillHit=null;
        if(!a.last&&a.self){a.stack=f.me.stacks;a.focus=f.me.focus}
        const pose=u.cast_pose;
        if(pose&&a.last&&pose.start!==a.last.cast_pose?.start&&pose.start>=this.sample&&
            sec(f.tick,pose.start)<=.25)this.cast(a,pose.slot,pose.start,pose.finish)
      }
      for(const [id,a]of this.actors)if(!alive(this.units.get(id))){
        this.out.push({op:'clear',owner:id,tick:f.tick});this.actors.delete(id)
      }
      for(const e of f.events??[]){
        if(e.id!=null&&e.id<=this.lastEvent)continue;
        if(e.id!=null)this.lastEvent=e.id;
        if(!e.source||e.tick>f.tick||sec(f.tick,e.tick)>.2)continue;
        if(e.kind==='Hit'||e.kind==='Death'){this.waiting.push(e);continue}
        const a=this.actors.get(key(e.source));
        if(a)this.order(a,e)
      }
      if(!fresh)return this.out;
      const liveShots=new Map();
      for(const p of f.projectiles??[]){
        const owner=key(p.owner),slot=missileSlot(p);
        if(!slot||!this.actors.has(owner))continue;
        if(!liveShots.has(owner))liveShots.set(owner,{});
        (liveShots.get(owner)[slot]??=[]).push(p)
      }
      for(const [id,a]of this.actors){
        const group=liveShots.get(id);
        for(const slot of 'QWER')if(group?.[slot]||a[slot]?.flight)this.missile(a,slot,group?.[slot]??[]);
        if(a.hero==='Ashe'&&a.E?.sight&&a.E.sight<=t){
          this.stop(a,'E','sight');delete a.E.sight
        }
      }
      const events=[],deaths=new Set(),targets=new Set(),owners=new Map();
      this.ambiguous=new Set();
      this.waiting=this.waiting.filter(e=>{
        if(sec(t,e.tick)>.4)return false;
        if(e.tick>=t)return true;
        const owner=key(e.source),target=key(e.target);
        if(e.kind==='Death')deaths.add(owner+'>'+target);
        else{
          events.push(e);targets.add(target);
          if(['Vi','Ezreal','Darius','Lux','Leona','Amumu','Blitzcrank'].includes(this.actors.get(owner)?.hero)){
            if(owners.has(target)&&owners.get(target)!==owner)this.ambiguous.add(target);
            owners.set(target,owner)
          }
        }
        return false
      });
      const handled=new Set();
      for(const e of events){
        const owner=key(e.source),a=this.actors.get(owner);
        if(!a||!e.target)continue;
        const contact=owner+'>'+key(e.target),stamp=contact+'@'+e.tick;
        if(handled.has(stamp))continue;
        handled.add(stamp);
        this.impact(a,e,deaths.has(contact))
      }
      for(const [id,owner]of this.marks){
        const v=this.units.get(id),a=this.actors.get(owner);
        if(!a||!v||this.ambiguous.has(id)){this.marks.delete(id);continue}
        if(v.marked>0)continue;
        this.marks.delete(id);
        if(!targets.has(id))continue;
        if(a.hero==='Leona')this.play(a,'P','passive','LeonaSunlight_hit',v.pos);
        if(a.hero==='Ezreal')this.play(a,'W','hit','EzrealWAttach_detonate',v.pos);
        if(a.hero==='Lux')this.play(a,'P','passive','LuxIlluminationPassive_hit',v.pos)
      }
      for(const a of this.actors.values()){
        this.updateBuffs(a);
        this.updateMovement(a);
        this.fields(a)
      }
      this.shots=f.projectiles??[];this.old=this.units;this.sample=t;
      return this.out
    }
  }
  return {Tracker,key,windups,flights,impacts,buffs}
})();
