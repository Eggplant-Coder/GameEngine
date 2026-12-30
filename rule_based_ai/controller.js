'use strict';
const Base=require('./base');
const TeamPlan=require('./team');
const Player=require('./player');
const strategies=require('./champions/index');

Object.assign(Player.prototype,require('./macro'),require('./combat'),require('./lane'));
// Build the method tables once. Only the immutable policy is shared across games.
const types=new Map();
for(const [name,strategy] of Object.entries(strategies)){
  Object.freeze(strategy.build);
  Object.freeze(strategy);
  class ChampionPlayer extends Player {}
  Object.assign(ChampionPlayer.prototype,strategy,{strategy});
  types.set(name,ChampionPlayer);
}

function factory(data,team,seed){
  const plan=new TeamPlan(data,team,seed);
  return (role,champion)=>{
    const Type=types.get(champion);
    if(!Type)throw Error('No bot strategy for '+champion);
    const player=new Type(data,team,role,plan);
    const kit=data.abilities.find(k=>k.key===champion.toLowerCase());
    if(!kit)throw Error('Missing champion kit '+champion);
    player.kit=kit.spells; // P,Q,W,E,R in the same order as the catalog.
    return player;
  };
}
function create(data,team,mask,seed){
  return new PlayerSeats(data,team,mask,factory(data,team,seed));
}

function signal(players){
  const bots=Array.from(players.values()),plan=bots[0]?.teamPlan;
  if(!plan)return null;
  const call=plan.call;
  if(call){
    const replies=Object.entries(call.replies).filter(([role,r])=>
      plan.now-r.sent<3.5&&plan.byRole[role]&&bots.some(p=>p.role===role))
      .map(([role,r])=>[role,call.arrived.includes(role)?'here':r.plan]);
    return {key:call.key,baron:call.baron,replies};
  }
  const bot=bots.find(p=>p.mission?.champion&&plan.byRole[p.role]);
  if(bot)return {role:bot.role,lane:bot.mission.lane,target:bot.mission.champion};
  const jg=bots.find(p=>p.role==='jungle');
  if(jg&&(plan.now??0)<12)return {direction:jg.direction};
  return null;
}
module.exports={Base,create,factory,strategies,signal};
