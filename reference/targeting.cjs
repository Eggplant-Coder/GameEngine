const fs=require('fs'),vm=require('vm'),assert=require('node:assert/strict');
// Overlapping click ellipses must skip unit kinds excluded by the selected skill.
require('../play/data.js');
const View=vm.runInNewContext(fs.readFileSync('client/view.js','utf8')+'\nRiftView',{THREE:{},RiftContent});
assert.notEqual(View.entityKey({slot:42,generation:1}),View.entityKey({slot:42,generation:2}));
const skills=RiftContent.abilities.flatMap(k=>k.spells);
const make=(kind,team,x)=>({u:{hp:500,kind,team,attackable:team!=='Blue'},p:{x,y:135},r:25,h:100});
const nm=make('Melee','Red',100),hero=make('Hero','Red',111),own=make('Hero','Blue',112),ally=make('Melee','Blue',101),monster=make('Monster','Neutral',100);
const hit=(records,skill,mode='enemy')=>View.prototype.hit.call({team:'Blue',records},100,100,mode,skill?skills.find(s=>s.name===skill).target_kinds:null);
for(const s of ['Demacian Justice','Noxian Guillotine','Cease and Desist']){
 assert.equal(hit([nm,hero],s),hero.u);
 assert.equal(hit([nm],s),null);
}
assert.equal(hit([nm,hero],'Alpha Strike'),nm.u);
assert.equal(hit([monster],'Alpha Strike'),monster.u);
assert.equal(hit([ally,own,hero],'Black Shield','ally'),own.u);
assert.equal(hit([ally,hero],'Black Shield','ally'),null);
assert.equal(hit([nm,hero]),nm.u);
const allowed=(kind,kinds)=>!!View.prototype.hit.call({team:'Blue',records:[make(kind,'Red',100)]},100,100,'enemy',kinds);
for(const k of ['Melee','Caster','Siege','Super']){
 assert.equal(allowed(k,['Minion']),true);
 assert.equal(allowed(k,['Siege']),k==='Siege');
 assert.equal(allowed(k,['Structure']),false);
}
for(const k of ['Turret','Inhibitor','Nexus']){
 assert.equal(allowed(k,['Structure']),true);
 assert.equal(allowed(k,['Minion']),false);
}
for(const k of ['Ward','Hero','Summon','Monster'])assert.equal(allowed(k,['Minion','Structure']),false);
console.log('Targeted skill and right-click hit tests passed');
