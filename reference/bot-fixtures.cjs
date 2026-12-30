'use strict';
require('../play/data.js');
require('../play/runtime.js');
require('../client/core.js');
require('../client/player-input.js');
const bots=require('../rule_based_ai/controller');
const roles=PlayerSeats.roles;
const config=RiftContent;
const champion=(name)=>config.champions.find(v=>v.key===name.toLowerCase());
function hero(name,role,x,y,level=9,percent=100,team='Blue'){
  const c=champion(name),g=(level-1)*(config.general.growth_start+config.general.growth_step*level);
  const hp=c.hp+g*c.hp_up,mana=c.mana+g*c.mana_up;
  return {kind:'Hero',team,champion:name,role,x,y,level,hp:hp*percent/100,max_hp:hp,
    armor:c.armor+g*c.armor_up,mr:c.mr+g*c.mr_up,ad:c.ad+g*c.ad_up,ms:c.ms,
    attackSpeed:c.base_as+c.as_ratio*c.as_up*g,range:c.range,radius:c.radius,
    moving:{x:0,y:0},attackable:team==='Red',shield:0,marked:0,items:[0,0,0,0,0,0],
    mana,max_mana:mana,ap:0,stacks:0,gold:0,rank:[3,2,2,1],itemReady:[],attackWait:0,charging:null,
    can:{cast:[false,false,false,false],attack:true,learn:[false,false,false,false],locomotion:true}};
}
function enemy(...args){const h=hero(...args);h.team='Red';h.attackable=true;return h}
function minion(x,y,hp=280,team='Red',lane=1,kind='Melee'){
  const s=config.lane.minions[['Melee','Caster','Siege','Super'].indexOf(kind)];
  return {kind,team,x,y,hp,max_hp:s.hp,armor:s.armor||0,shield:0,radius:s.radius,lane,range:s.range,
    moving:{x:0,y:0},attackable:team==='Red'};
}
function turn(bot,me,others,tick=3800){
  return bot.decide({me,tick,units:[{...me},...others],projectiles:[]});
}
const create=(m,seed=3510402581)=>bots.factory(config,m.team,seed)(m.role,m.champion);
const world=()=>new WasmRift(Buffer.from(RiftRuntime.wasm,'base64'));
module.exports={bots,config,roles,hero,enemy,minion,turn,create,world};
