// Thin I/O adapter to the supplied lane-match controller. No TypeScript tick,
// movement, combat, economy or RNG result is written back into the match.
// Only player-format commands can cross into the Rust authority.
globalThis.ReferenceSeats = class ReferenceSeats {
  constructor({grid,layout,meta,heroes,items,seed},team,mask) {
    const {nav,rift,lane,rules}=globalThis.RiftReference;
    const field=rift.createRift(new nav.NavGrid(meta,grid),layout);
    const w=this.ref=lane.createLaneMatch({...field,publicRift:true},'ashe');
    w.random.state=seed;
    w.hero.lane=field.lanes.findIndex(l=>l.name==='bot');
    this.team=team;this.mask=mask;this.champions=heroes;
    this.seats=heroes.map((h,i)=>w.units.find(u=>u.champion===h.key&&u.team===(i<5?'blue':'red')));
    this.seatById=new Map(this.seats.map((u,i)=>[u.id,i]));
    this.sites=w.units.filter(u=>u.structure);
    this.roster=w.units.slice();
    this.ids=new Map();this.handles=new Map();this.entities=new Map();
    this.items=new Map(rules.ITEMS.map(v=>[v.id,+v.icon]));
    this.itemNames=new Map(rules.ITEMS.map(v=>[+v.icon,v.id]));
    this.allowed=new Set(items.map(v=>v.id));
    this.initial=this.seats.map(u=>w.championState(u.id).inventory.slice());
    this.cold=true;this.emitted=[];this.visible=new Set();
    this.period=w.botThinkTicks();
    if(this.seats.length!==10||this.sites.length!==30||!this.period)throw Error('Unsupported reference roster');
    for(const [i,u] of this.seats.entries())u.ai=this.owns(i);
    // These are the input/output methods used by the unmodified controller.
    // Contact and line-of-sight tests always consult the masked Rust frame.
    this.exposed=new Map();
    const originalVulnerable=w.vulnerable.bind(w);
    w.vulnerable=unit=>unit.structure?this.exposed.get(unit.id)===true:originalVulnerable(unit);
    const visible=w.visible.bind(w);
    w.visible=(u,t='blue')=>t===this.team?this.visible.has(u.id):visible(u,t);
    const hook=(key,after)=>{
      const original=w[key].bind(w);
      w[key]=(...args)=>{const value=original(...args);after(args,value);return value};
    };
    hook('setOrder',([u,order])=>this.translate({type:'order',unit:u.id,order}));
    hook('learnSpell',([ability,id=w.hero.id],err)=>{if(!err)this.translate({type:'learn',unit:id,ability})});
    hook('buy',([item,id=w.hero.id],err)=>{if(!err)this.purchase(this.seatById.get(id),item)});
    hook('enqueue',([cmd])=>this.translate(cmd));
  }
  owns(i){return i!==undefined&&(i<5?'blue':'red')===this.team&&!!(this.mask&(1<<i))}
  purchase(seat,name){
    const id=this.items.get(name);
    if(this.owns(seat)&&this.allowed.has(id))this.emitted.push({seat,kind:{Buy:id}});
  }
  translate(cmd){
    const seat=this.seatById.get(cmd.unit);
    if(!this.owns(seat))return;
    const unit=this.seats[seat],point=p=>p?{x:p.x,y:p.y}:{x:unit.x,y:unit.y};
    const target=this.handles.get(cmd.targetId)||null;
    let kind=null;
    if(cmd.type==='order'){
      const o=cmd.order;
      if(o.type==='idle')kind='Stop';
      if(o.type==='move')kind={Move:point(o.point)};
      if(o.type==='attackMove')kind={AttackMove:point(o.point)};
      if(o.type==='attack'&&this.handles.has(o.target))kind={Attack:this.handles.get(o.target)}
    }else if(cmd.type==='learn')kind={Learn:cmd.ability.toUpperCase()};
    else if(cmd.type==='cast'){
      const slot=cmd.ability.toLowerCase();
      if(slot==='d'||slot==='f'){
        const summoner=this.ref.championState(unit.id).summoners[slot];
        if(summoner==='flash')kind={Flash:point(cmd.point)};
        if(summoner==='heal')kind={Heal:point(cmd.point)};
        if(summoner==='smite'&&target)kind={Smite:target};
      }else if('qwer'.includes(slot)){
        kind={Cast:{slot:slot.toUpperCase(),point:point(cmd.point),target}};
      }
    }else if(cmd.type==='ward'||cmd.type==='summon-herald')kind={Ward:point(cmd.point)};
    else if(cmd.type==='recall')kind='Recall';
    else if(cmd.type==='use-item')kind={UseItem:{slot:cmd.slot,point:point(cmd.point)}};
    if(kind)this.emitted.push({seat,kind});
  }
  // The reference controller uses numeric keys. Include generation so a new
  // occupant cannot inherit the previous unit's kind, state or queued order.
  entityKey(id){
    const key=id.slot+1+(id.generation-1)*2**32;
    if(!Number.isSafeInteger(key))throw Error('Entity key exceeds exact JS integer range');
    return key
  }
  fixture(unit){
    const f=this.ref;
    const kind=unit.kind==='Monster'?'monster':unit.kind==='Ward'?'ward':unit.kind==='Summon'?'melee':unit.kind.toLowerCase();
    const common={id:this.entityKey(unit.id),kind,team:unit.team.toLowerCase(),x:unit.pos.x,y:unit.pos.y,previous:{...unit.pos},
      name:unit.monster||kind,lane:unit.lane,laneWaypoint:0,ai:false,hp:unit.hp,maxHp:unit.max_hp,
      mana:0,maxMana:0,radius:unit.radius,order:{type:'idle'},alive:true,path:[],nextThink:0,releaseTick:null,deadAt:null,
      attackTarget:null,attackCycle:null,attackPeriod:0,missileSpeed:0,
      nextAttackTick:0,armor:0,magicResist:0,speed:0,range:0,damage:0,slowUntil:0,slowMultiplier:1,slows:[],
      shields:[],illumination:[],sunlight:[],scorchclawBurns:[],garenEShreds:[],rootUntil:0,stunUntil:0,silenceUntil:0};
    if(kind==='monster'){
      const species=({AncientKrug:'krug',Krug:'krug-medium',MiniKrug:'krug-mini',Pup:'wolf-mini',Chick:'raptor-mini',
         FirstScuttle:'scuttler',Scuttle:'scuttler',Grub:'voidgrub',Herald:'riftherald',Baron:'baron',
         Infernal:'dragon-fire',Cloud:'dragon-air',Mountain:'dragon-earth',Ocean:'dragon-water',Chemtech:'dragon-chemtech',Hextech:'dragon-hextech',Elder:'elder-dragon'})[unit.monster]||unit.monster.toLowerCase();
      common.monster={species,home:{...unit.pos},phase:'idle',targetId:null,spawn:null};
    }
    if(kind==='ward')common.ward={ownerId:0,createdTick:f.tick,expireTick:Infinity,revealUntil:0,variant:unit.max_hp===4?'control':undefined};
    return common
  }
  update(frame){
    const w=this.ref;w.tick=frame.shared.tick;w.unitLookup=undefined;
    this.emitted=[];w.commands.length=0;w.events.length=0;
    this.exposed.clear();this.visible.clear();this.handles.clear();this.ids.clear();
    const dynamic=new Map();
    // Retain static topology, never fetch an enemy's unseen position.
    for(const u of this.seats)if(u.team!==this.team)u.hp=0;
    for(const q of frame.shared.units){
      let u;
      if(q.seat!==null)u=this.seats[q.seat];
      else if(q.kind==='Inhibitor'||q.kind==='Nexus'||q.kind==='Turret')u=this.sites[q.site];
      else{
        u=this.entities.get(this.entityKey(q.id))||this.fixture(q);
        dynamic.set(this.entityKey(q.id),u);
      }
      if(u.structure)this.exposed.set(u.id,q.vulnerable);
      this.visible.add(u.id);this.ids.set(this.entityKey(q.id),u.id);this.handles.set(u.id,q.id);
      const x=q.effects;
      Object.assign(u,{x:q.pos.x,y:q.pos.y,previous:{x:q.pos.x-q.moving.x,y:q.pos.y-q.moving.y},
        damage:q.ad,armor:q.armor,magicResist:q.mr,speed:q.ms,range:q.range,attackPeriod:q.attack_speed?Math.ceil(60/q.attack_speed):0,
        hp:q.hp,maxHp:q.max_hp,mana:q.mana,maxMana:q.max_mana,deadAt:q.hp<=0?w.tick:null,
        stunUntil:x.stunned,silenceUntil:x.silenced,rootUntil:x.rooted,slowUntil:x.slowed,releaseTick:q.windup||null,
        attackTarget:null});
      if(q.seat!==null)w.championState(u.id).level=q.level;
    }
    this.entities=dynamic;
    w.units=this.roster.concat(Array.from(dynamic.values()));
    // Web-LOL stores visible membership on the camp. Rust stores a site
    // index on each observed monster; the two authored camp lists differ in order.
    const sites=['order-gromp','chaos-gromp','order-blue','chaos-blue','order-red','chaos-red',
      'order-krugs','chaos-krugs','order-wolves','chaos-wolves','order-raptors','chaos-raptors'];
    for(const camp of w.jungleCamps)camp.unitIds=[];
    if(w.scuttlers)w.scuttlers.unitIds={dragon:null,baron:null};
    if(w.riftBaron)w.riftBaron.unitId=null;
    if(w.riftObjectives){
      w.riftObjectives.dragon.unitId=null;w.riftObjectives.voidgrubs.unitIds=[];w.riftObjectives.herald.unitId=null;
      [w.riftObjectives.voidgrubs.stacks.blue,w.riftObjectives.voidgrubs.stacks.red]=frame.shared.grubs;
    }
    for(const q of frame.shared.units){
      const u=w.unit(this.ids.get(this.entityKey(q.id)));
      if(q.target)u.attackTarget=this.ids.get(this.entityKey(q.target))??null;
      if(u.monster){
        const camp=w.jungleCamps.find(c=>c.id===sites[q.site]);
        if(camp)camp.unitIds.push(u.id);
        else if(q.site===12||q.site===13)w.scuttlers.unitIds[q.site===12?'dragon':'baron']=u.id;
        else if(q.site===14)w.riftObjectives.dragon.unitId=u.id;
        else if(q.monster==='Baron')w.riftBaron.unitId=u.id;
        else if(q.monster==='Grub')w.riftObjectives.voidgrubs.unitIds.push(u.id);
        else if(q.monster==='Herald')w.riftObjectives.herald.unitId=u.id;
        u.monster.targetId=u.attackTarget;u.monster.phase=u.attackTarget!==null?'engaged':'idle';
      }
    }
    for(let i=0;i<10;i++){
      const v=frame.actors[i],u=this.seats[i];u.ai=this.owns(i);
      if(!v||!this.owns(i))continue;
      const state=w.championState(u.id);
      Object.assign(u,{damage:v.ad,armor:v.armor,magicResist:v.mr,range:v.range,speed:v.ms,
        attackPeriod:Math.ceil(60/v.attack_speed),nextAttackTick:v.attacks_at,respawnTick:v.respawn||null});
      if(v.order==='Idle')u.order={type:'idle'};
      else if(v.order.Move)u.order={type:'move',point:v.order.Move};
      else if(v.order.AttackMove)u.order={type:'attackMove',point:v.order.AttackMove};
      else if(v.order.Attack&&this.ids.has(this.entityKey(v.order.Attack)))u.order={type:'attack',target:this.ids.get(this.entityKey(v.order.Attack))};
      if(this.cold)for(const item of this.initial[i])this.purchase(i,item);
      Object.assign(state,{gold:v.gold,level:v.level,xp:v.xp,cs:v.cs,kills:v.kills,deaths:v.deaths,assists:v.assists,
        skillPoints:v.skill_points,qStacks:v.focus,qUntil:v.stance,eCharges:v.e_charges,recallEnd:v.recall_until||null,
        inventory:v.items.map(id=>this.itemNames.get(id)).filter(Boolean)});
      for(let k=0;k<4;k++){
        state.spellRanks['qwer'[k]]=v.rank[k];state.cooldowns['qwer'[k]]=v.ready[k]
      }
      for(const slot of ['d','f'])state.cooldowns[slot]=v[state.summoners[slot]+'_ready']||0;
      state.trinket.charges=v.wards;state.trinket.cooldownTick=v.ward_ready;
      if(state.smite)state.smite.charges=v.smites;
    }
    this.cold=false;
    // Existing skill recommendations and team intent use their original methods.
    // No state in this compatibility mirror is used as a combat result.
    w.updateExpireState(w.tick);
    w.advanceTeamPlans();
    for(const u of this.seats){
      if(!u.ai||u.hp<=0||u.stunUntil>w.tick)continue;
      w.planDefensiveHeal(u);
      if(u.champion==='garen')w.planGarenW(u);
      else if(u.champion==='leona')w.planLeonaW(u);
      w.think(u);
    }
    return this.emitted;
  }
};
