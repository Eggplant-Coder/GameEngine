'use strict';
const {clamp,dist,health,reach,near,hold,point,step,best,predict,blocked}=require('./shared');
module.exports={
  spell(c,op,p,mode='trade'){
    // A dash can end exactly at the caster. A direction must remain
    // non-zero, while a self-targeted ground recast must keep its point.
    if(this.kit['PQWER'.indexOf(op)]?.target==='Direction'&&dist(c.m,p)<1e-6){
      const next=p.moving?predict(p,.1,this.dt):p;
      p=dist(c.m,next)>1?next:dist(c.m,this.nexus)>1?this.nexus:this.home;
    }
    if(op==='E')this.lastE=c.now;
    if(op==='Q')this.lastQ=c.now;
    if(op==='W')this.lastW=c.now;
    if(op==='R')this.lastR=c.now;
    return this.use(mode,point(op,p));
  },
  dodgeShot(c){
    const {shots,m,now,b}=c;
    if(!m.can.locomotion)return null;
    if(now<this.evading)return this.use('sidestep',hold);
    for(const p of shots){
      const dx=m.x-p.x,dy=m.y-p.y,along=dx*p.dx+dy*p.dy;
      if(along<25||along>p.speed*.54)continue;
      const side=dy*p.dx-dx*p.dy,rad=m.radius+p.radius;
      if(Math.abs(side)>rad+6)continue;
      const offset=(side<0?-1:1)*clamp(rad+54-Math.abs(side),105,255);
      const dest={x:m.x-p.dy*offset,y:m.y+p.dx*offset};
      if(b.risky(dest,30))continue;
      const shield=this.blockShot?.(c,p,along);
      if(shield)return shield;
      this.evading=now+.24;
      return this.walk(c,dest,'sidestep',25);
    }
    return null;
  },
  escape(c,mode){
    const {m,enemy,threat,hp,now}=c;
    const retreat=this.escapePoint(c);
    if(enemy&&threat<760||m.towerFocus){
      const blink=this.escapeDash?.(c,retreat);
      if(blink)return blink;
      if(m.can.flash&&hp<.26&&threat<560&&now-this.lastE>.52&&now-this.lastR>.52&&now-this.lastFlash>3&&dist(m,retreat)>220){
        this.lastFlash=now;
        return this.use('escape-flash',point('Flash',retreat));
      }
      const guard=this.disengage?.(c);
      if(guard)return guard;
    }
    return this.walk(c,retreat,mode);
  },
  defensive(c){
    const {m,hp,allies,enemy,threat}=c;
    const needy=best(near(allies,m,880),health);
    if(m.can.heal&&(hp<.32||needy&&health(needy)<.25)&&threat<1280)
      return this.use('heal',point('Heal',needy||m));
    if(enemy){
      const slot=m.items.findIndex((id,i)=>m.itemReady[i]&&(
        id===3157&&hp<.19&&threat<660||
        id===3190&&(hp<.51||needy&&dist(m,needy)<550&&health(needy)<.54)||
        (id===6631||id===3077)&&threat<360));
      if(slot>=0)return this.use('active',{...point('UseItem',enemy),slot});
      return this.protect?.(c,needy)??null;
    }
    return null;
  },
  // Spell selection happens before movement, except while an attack winds up.
  // Targeted casts use the current circle. Only free-aim spells lead movement.
  heroSpell(c,u,commit){
    const {m,units}=c;
    const d=dist(m,u),pct=health(u),range=reach(m,u);
    const cast=(op,p=u,mode)=>this.spell(c,op,p,mode);
    const aim=(delay,speed=Infinity)=>predict(u,delay+d/speed,this.dt);
    const line=(op,radius,speed,contacts=1)=>{
      const p=aim(.25,speed);
      if(blocked(m,u,p,units,radius,contacts))return null;
      return cast(op,p);
    };
    const lethal=pct<.28||u.hp+u.shield<175;
    const reset=m.attackWait>this.ticks(.36);
    return this.duel(c,u,commit,{d,pct,range,cast,aim,line,lethal,reset})??null;
  },

  screenCarry(c){
    const {m,b,enemy,threat,eval:ev}=c,carry=b.byRole.bot;
    if(!carry||dist(m,carry)>1500)return null;
    const pressured=dist(enemy,carry)<=Math.max(525,reach(enemy,carry)+150)||threat<=reach(m,enemy)+90;
    if(!pressured)return null;
    // Minions tanking the tower do not prevent a retaliatory lock on champion damage.
    if(ev.underTower)return this.withdraw(c,'peel-reposition');
    const peel=this.peel?.(c,enemy,carry);
    if(peel)return peel;
    if(ev.canCounterAttack&&m.can.attack)return this.hit(c,enemy,'peel-auto');
    return null;
  },
  fight(c){
    const {m,enemy:u,threat:d,b,eval:ev}=c;
    if(!u||!ev||!ev.canPoke)return null;
    const pct=health(u),range=reach(m,u);
    const commit=ev.canEngage;
    const cast=this.heroSpell(c,u,commit);
    if(cast)return cast;
    // undefined delegates to normal movement. null deliberately ends the chase.
    const follow=this.followTarget?.(c,u,commit,pct);
    if(follow!==undefined)return follow;
    if(m.range>400){
      if(m.can.attack&&ev.canCounterAttack)return this.hit(c,u,'harass');
      if(m.attackWait>this.ticks(.15)&&d<range-35){
        const p=step(m,u,-clamp(range-d+20,115,280));
        if(!b.risky(p,40))return this.walk(c,p,'kite',45);
      }
      const kite=this.kite?.(c,u,commit,pct,range);
      if(kite!==undefined)return kite;
      if(commit&&(pct<.5||ev.allies>=ev.enemies||u.immobile)&&d<range+250)
        return this.hit(c,u,'chase');
    }else{
      if(ev.canCounterAttack&&m.can.attack)return this.hit(c,u,'melee');
      const back=this.shortTrade?.(c,pct);
      if(back)return back;
      const chase=range+(this.chaseRange?.(m)??210);
      if(commit&&(d<chase||this.pursue?.(m,d))||ev.canTrade&&d<range+65)
        return this.hit(c,u,'stick');
      if(d<range+85&&!commit)return this.fallBack(c,'space');
    }
    return null;
  }
};
