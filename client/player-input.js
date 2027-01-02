// The policy only sees public positions and its own HUD. This boundary alone
// owns the association between a clickable circle and a Rust entity handle.
globalThis.PlayerSeats=class PlayerSeats {
  static roles=globalThis.RiftContent?.seat_roles;
  static roleOf(seat){
    if(!Number.isInteger(seat)||seat<0||seat>=10)throw Error('Invalid player seat');
    return PlayerSeats.roles[seat%5];
  }
  constructor(data,team,mask,create){
    PlayerSeats.roles??=Object.freeze(data.seat_roles.slice());
    this.team=team;
    this.mask=mask;
    this.data=data;
    this.create=create??(globalThis.RiftBots?RiftBots.factory(data,team,0):role=>new LanePlayer(data,team,role));
    this.players=new Map();
    this.ids=new Map(data.champions.map((h,i)=>[h.key,i]));
    this.heroes=new Map(data.champions.map(h=>[h.key,h.selection_radius]));
    this.kits=new Map(data.abilities.map(k=>[k.key,k.spells.slice(1)]));
  }
  pick(units,point,aim='Enemy',kinds=null){
    let best=null,distance=Infinity;
    for(const u of units){
      const ally=u.team===this.team;
      if(u.hp<=0||(!ally&&!u.attackable)||(aim==='Enemy'&&ally)||(aim==='Ally'&&!ally))continue;
      if(kinds&&!kinds.includes(u.kind)&&!kinds.includes(this.data.unit_groups[u.kind]))continue;
      const radius=u.champion?this.heroes.get(u.champion.toLowerCase()):
        (this.data.selection.units[u.kind]?.selection_radius??u.radius);
      const d=(point.x-u.pos.x)**2+(point.y-u.pos.y)**2;
      if(d>radius*radius)continue;
      if(d<distance||d===distance&&(u.pos.x<best.pos.x||u.pos.x===best.pos.x&&u.pos.y<best.pos.y)){
        distance=d;best=u
      }
    }
    return best?.id??null
  }
  resolve(action,actor,champion,units,jungle){
    const {op,point,slot,item}=action;
    const keys=Object.keys(action);
    const valid=(...fields)=>keys.length===1+fields.length&&fields.every(f=>keys.includes(f));
    if(['Hold','Stop','Recall'].includes(op)&&valid())return op;
    if(op==='Learn'&&valid('slot')&&['Q','W','E','R'].includes(slot))return {Learn:slot};
    if(op==='Buy'&&valid('item')&&Number.isInteger(item)&&item>0&&item<=65535)return {Buy:item};
    if(['Sell','UseItem'].includes(op)&&Number.isInteger(slot)&&slot>=0&&slot<6){
      if(valid('slot'))return op==='Sell'?{Sell:slot}:{UseItem:{slot,point:actor.pos}};
      if(op!=='UseItem')throw Error('Invalid inventory command')
    }
    if(!(op==='UseItem'?valid('slot','point')&&Number.isInteger(slot)&&slot>=0&&slot<6:valid('point'))||
       !Array.isArray(point)||point.length!==2||!point.every(n=>Number.isFinite(n)&&Math.abs(n)<=7425)){
      throw Error('Expected a 2D player action')
    }
    const p={x:point[0],y:point[1]};
    const command=op==='D'?(jungle?'Smite':'Flash'):op==='F'?(jungle?'Flash':'Heal'):op;
    if(['Move','AttackMove','Ward','Flash','Heal'].includes(command))return {[command]:p};
    if(command==='UseItem')return {UseItem:{slot,point:p}};
    if(command==='RightClick'||command==='Smite'){
      const target=this.pick(units,p);
      return command==='Smite'?(target?{Smite:target}:'Hold'):(target?{Attack:target}:{Move:p})
    }
    const index=['Q','W','E','R'].indexOf(command);
    if(index<0)throw Error('Unsupported player action');
    const spell=this.kits.get(champion.toLowerCase())[index];
    if(spell.target==='Passive')return 'Hold';
    let target=null;
    if(['Ally','Enemy','Any'].includes(spell.target)){
      target=this.pick(units,p,spell.target,spell.target_kinds);
      if(!target&&spell.target==='Ally'&&spell.target_kinds.includes('Hero')&&actor.hp>0)target=actor.id;
      if(!target)return 'Hold'
    }
    return {Cast:{slot:command,point:p,target}}
  }
  update(frame){
    const {tick,units,projectiles}=frame.shared;
    const first=this.team==='Blue'?0:5;
    const own=units.filter(u=>u.team===this.team&&u.champion);
    const handle=id=>id?String(id.slot)+'/'+id.generation:null;
    const visible=new Map();
    const bodies=[];
    for(const u of units){
      if(u.hp<=0)continue;
      const body={kind:u.kind,team:u.team,champion:u.champion,
        role:u.champion?PlayerSeats.roleOf(u.seat):undefined,monster:u.monster,lane:u.lane,
        x:u.pos.x,y:u.pos.y,hp:u.hp,max_hp:u.max_hp,armor:u.armor,ad:u.ad,range:u.range,
        radius:u.radius,moving:u.moving,attackable:u.attackable,shield:u.effects.shield,
        marked:u.marked,immobile:u.effects.stunned>tick||u.effects.rooted>tick};
      if(u.champion)Object.assign(body,{level:u.level,mr:u.mr,ms:u.ms,attackSpeed:u.attack_speed,
        items:u.score?.items??[],stunned:u.effects.stunned>tick,pose:u.cast_pose?.slot});
      bodies.push(body);visible.set(handle(u.id),body)
    }
    const shots=projectiles.filter(p=>p.team!==this.team&&!p.target&&p.speed>0).map(
      p=>({x:p.pos.x,y:p.pos.y,dx:p.dir.x,dy:p.dir.y,radius:p.radius,speed:p.speed}));
    const commands=[];
    for(let seat=first;seat<first+5;seat++){
      const h=frame.actors[seat];
      if(!h||!(this.mask&(1<<seat))){this.players.delete(seat);continue}
      const self=own.find(u=>u.seat===seat);
      if(!self)continue;
      const role=PlayerSeats.roleOf(seat);
      if(!this.players.has(seat))this.players.set(seat,this.create(role,self.champion));
      const me={...visible.get(handle(h.id)),role,x:h.pos.x,y:h.pos.y,hp:h.hp,max_hp:h.max_hp,champion:self.champion,
        mana:h.mana,max_mana:h.max_mana,gold:h.gold,level:h.level,rank:h.rank,items:h.items,
        can:h.actions,windup:self.windup>tick,casting:h.casting,pose:self.cast_pose?.slot,
        stunned:self.effects.stunned>tick,recalling:h.recall_until>tick,
        charging:h.charge_start==null?null:tick-h.charge_start,spinning:self.spin,dashing:self.dash,
        ap:h.ap,stacks:h.stacks,attackBuff:self.attack_buff,
        // Areas are already filtered by the observing team. The slot code
        // and center bind the toggle to this actor without exposing handles.
        aura:frame.shared.areas.some(z=>z.team===this.team&&z.kind===11+4*this.ids.get(self.champion.toLowerCase())
          &&Math.hypot(z.center.x-h.pos.x,z.center.y-h.pos.y)<1),
        empowered:self.garen_q_active,attackTarget:visible.get(handle(h.order?.Attack)),
        moveGoal:h.order?.Move??h.order?.AttackMove,attackWait:Math.max(0,h.attacks_at-tick),
        towerFocus:units.some(u=>u.kind==='Turret'&&u.team!==this.team&&handle(u.target)===handle(h.id)),
        treats:h.treats,itemReady:h.item_ready.map(t=>t<=tick),eye:h.eye>0};
      const action=this.players.get(seat).decide({me,tick,units:bodies,projectiles:shots});
      const kind=this.resolve(action,h,self.champion,units,role==='jungle');
      // Hold means keep the active order. No empty command needs to cross the wire.
      if(kind!=='Hold')commands.push({seat,kind})
    }
    return commands
  }
};
