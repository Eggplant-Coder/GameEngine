// Deterministic state transitions. Visual tests use the actual Client page.
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {readFileSync}=require('node:fs');
const {join}=require('node:path');
const {runInNewContext}=require('node:vm');
const {gunzipSync}=require('node:zlib');
const {createHash}=require('node:crypto');
require('../../play/data.js');
require('../interpolate.js');
require('../world.js');
require('../assets/objectives/collapse.js');
require('../assets/objectives/manifest.js');
require('../assets/objectives/world-effects.js');
const file=path=>readFileSync(join(__dirname,'..',path));
const sha=b=>createHash('sha256').update(b).digest('hex');
const id=(slot,generation=1)=>({slot,generation});
const key=u=>u.id.generation===1?u.id.slot:u.id.slot+':'+u.id.generation;
const pos=(x=0,y=0)=>({x,y});
const player={id:id(0),kind:'Hero',champion:'Ashe',hp:1400,team:'Blue',pos:pos(),radius:65};
const other={...player,id:id(1),champion:'Garen'};
const tower={id:id(28),kind:'Turret',team:'Red',site:18,hp:9000,range:750,radius:88.4,
             pos:pos(525),windup:0,attack_speed:.833};
const event=(kind,tick,a=tower,b=player,value=0)=>({kind,tick,id:tick+1,source:a.id,target:b.id,value});
function state(){
  const track=new RiftWorld.Tracker();let prev=new Map();
  const step=(tick,units,events=[],shots=[],reset=false)=>{
    const now=new Map(units.map(u=>[key(u),u]));
    track.update({tick,sampleTick:Math.floor(tick),me:player,events,projectiles:shots},now,prev,reset);
    prev=now;return track.cues.map(e=>e.name)
  };
  step(0,[tower,player],[],[],true);
  return {track,step}
}
test('lock is driven by an enemy tower targeting this exact hero, not mere proximity',()=>{
  const {step,track}=state();
  const minion={...player,kind:'Melee',champion:null,id:id(51)};
  assert.deepEqual(step(1,[player,tower,minion],[event('Basic',1,tower,minion)]),[]);
  assert.deepEqual(step(2,[player,tower,other],[event('Basic',2,tower,other)]),['tower-charge']);
  assert.equal(track.aims.get(28).personal,false);
  assert.deepEqual(step(3,[player,tower],[event('Basic',3)]),['tower-alert','tower-charge']);
  assert.deepEqual(step(3.5,[player,tower]),[]);
  assert.deepEqual(step(4,[player,tower],[event('Basic',4,tower,{...player,id:id(0,2)})]),[]);
  assert.equal(track.aims.size,0)
});

test('shot and hit require evidence, the same lock warns once and re-entry re-arms it',()=>{
  const {track,step}=state();
  const shot={kind:'Attack',owner:tower.id,target:player.id};
  const aimed={...tower,target:player.id,windup:8};
  step(2,[player,aimed],[event('Basic',2)]);
  assert.deepEqual(step(6,[player,aimed]),[]);
  assert.deepEqual(step(9,[player,tower],[],[shot]),['tower-launch']);
  assert.deepEqual(step(10,[player,tower],[],[shot]),[]);
  assert.deepEqual(step(12,[player,tower],[event('Hit',11)]),['tower-hit']);
  assert.deepEqual(step(39,[player,{...aimed,windup:45}],[event('Basic',39)]),['tower-charge']);
  assert.equal(track.aims.get(28).tier,2);
  assert.deepEqual(step(46,[player,tower],[],[shot]),['tower-launch']);
  step(54,[{...player,pos:pos(-1000)},tower],[],[shot]);
  assert.ok(track.aims.get(28).departed);
  assert.deepEqual(step(76,[player,tower],[event('Basic',76)]),['tower-alert','tower-charge']);
  assert.deepEqual(step(78,[player,tower]),[]);
  assert.equal(track.aims.size,0,'interrupted before release');
  assert.deepEqual(step(90,[tower],[event('Hit',90)]),[])
});

test('buffered spectator delivery never starts a warning before the display clock',()=>{
  const motion=new RiftMotion(33);motion.buffer=8;
  const add=(tick,events,next)=>motion.add({tick,seat:0,me:player,events,next_event:next,
    units:[player,{...tower,windup:tick===4?9:0}],projectiles:[]},tick*33);
  add(0,[],1);motion.time(0);
  add(4,[{...event('Basic',3),id:1}],2);
  const {track,step}=state();
  for(const t of [1,2.8,3,3.99,4]){
    const f=motion.time((t+8)*33).frame;
    const names=step(f.tick,f.units,f.events);
    assert.equal(names.includes('tower-alert'),t===3)
  }
  assert.equal(track.aims.size,1)
});

test('collapse needs a visible destruction, stays distinct from fog, and resets with the view',()=>{
  const {track,step}=state();
  assert.deepEqual(step(1,[player]),[]);
  assert.equal(track.collapses.size,0);
  step(2,[player,tower]);
  const death=event('Death',2,player,tower);
  assert.deepEqual(step(3,[player],[death]),['tower-red-fall']);
  assert.equal(track.collapses.size,1);
  assert.deepEqual(step(4,[player],[death]),[]);
  assert.deepEqual(step(50,[player],[death],[],true),[]);
  assert.equal(track.collapses.size,0);
  step(51,[tower,player]);step(53,[player],[event('Death',52,player,tower)]);
  step(400,[player]);
  assert.equal(track.collapses.size,0)
});

test('first sight is not a spawn, attacks on a shield still land, no invisible chase',()=>{
  const {track,step}=state();
  const mob={id:id(60,2),team:'Neutral',monster:'Herald',kind:'Monster',pos:pos(81),
    moving:pos(),hp:5000,max_hp:5000,target:player.id,windup:1011};
  assert.deepEqual(step(1000,[mob,player],[event('Basic',1000,mob)]),['herald-attack']);
  assert.deepEqual(step(1011,[mob,player],[event('Hit',1011,mob,player,0)]),['herald-hit']);
  assert.equal(track.bursts.at(-1).name,'slam');
  step(1012,[player]);assert.equal(track.mobs.size,0);
  assert.deepEqual(step(1014,[player],[event('Death',1013,player,mob)]),[]);
  const next={...mob,id:id(60,3)};
  step(1015,[next,player]);
  assert.equal(track.mobs.get('60:3').attack,undefined)
});

test('warning remains audible away from the camera and respects mute, stale cues and pause',()=>{
  const calls=[];
  class Player{
    constructor(url){this.url=url;this.ended=false;this.paused=true}
    async play(){this.paused=false;calls.push(this)}
    pause(){this.paused=true}
  }
  const sound=runInNewContext(file('audio.js').toString()+'\nLocalSound',{Audio:Player,RiftContent});
  const button={setAttribute(){}};
  const play=(t,cues,paused=false)=>sound.frame({tick:t,events:[]},pos(4000),paused,1,cues);
  const {track,step}=state();step(1,[tower,player],[event('Basic',1)]);
  sound.enter(button);play(1,track.cues);
  assert.equal(calls.length,1);assert.match(calls[0].url,/tower-alert\.wav$/);
  play(1,[],true);assert.ok(calls[0].paused);
  play(1,[]);assert.equal(calls[0],calls[1]);
  play(20,track.cues);assert.equal(calls.length,2);
  sound.toggle(button);sound.reset();sound.enter(button);play(1,track.cues);
  assert.equal(calls.length,2)
});

test('each local monster rig matches its compressed transport and attack motion',()=>{
  assert.deepEqual(Object.keys(RiftWildRigs).sort(),['Chemtech','Cloud','Elder','Grub','Herald','Hextech','Infernal','Mountain','Ocean','Voidmite']);
  const maps=new Set();
  for(const [kind,meta] of Object.entries(RiftWildRigs)){
    const path='assets/objectives/'+meta.key;
    const glb=file(path+'.glb'),info=JSON.parse(file(path+'.json'));
    const data=file('assets/objectives/models/'+meta.key+'.js').toString().match(/,"([A-Za-z0-9+/=]+)"\);/)[1];
    assert.deepEqual(gunzipSync(Buffer.from(data,'base64')),glb);
    assert.equal(sha(glb),meta.sha256);
    assert.equal(glb.length,meta.bytes);
    const doc=JSON.parse(glb.subarray(20,20+glb.readUInt32LE(12)));
    assert.equal(doc.skins[0].joints.length,info.joints);
    const clips=['idle1','run','attack1','death'];
    if(kind!=='Voidmite')clips.push('spawn');
    if(kind==='Grub'||kind==='Voidmite')clips.push('attack2','death2');
    if(kind==='Grub')clips.push('attack3','attack4','hover');
    for(const clip of clips){
      assert.ok(doc.animations.some(a=>a.name===clip&&a.channels.length>0));
      assert.ok(info.clips[clip].duration>0)
    }
    if(RiftWorld.dragon({monster:kind}))assert.equal(info.attackLayer.base,info.clips.run.source);
    if(kind==='Grub'||kind==='Voidmite'){
      const boss=kind==='Grub';
      assert.equal(info.hero,boss?'SRU_Horde':'SRU_Horde_Mini');
      assert.equal(info.joints,boss?67:29);
      assert.ok(Math.abs(info.scale-(boss?.01:.004))<.000001);
      assert.equal(Object.values(info.parts)[0].triangles,boss?5662:2324);
      if(!boss){
        assert.equal(info.idleBindJoints.length+info.clips.idle1.animatedJoints,info.joints);
        for(const k of info.idleBindJoints)assert.match(k,/^[LR]_(Teeth[1-5]|MidLip|LoLip|UpLip)$/)
      }
    }
    const texture=Object.values(info.parts)[0].texture;
    maps.add(info.sources[texture].sha256)
  }
  assert.equal(maps.size,10)
});

test('all shop, recipe and trinket IDs map to the exact user-provided PNGs',()=>{
  const manifest=JSON.parse(file('assets/icons/items.json'));
  const ids=new Set(RiftContent.items.map(x=>String(x.id)));
  assert.equal(ids.size,76);
  for(const item of RiftContent.items){
    assert.equal(manifest[item.id].name.toLowerCase(),item.name.toLowerCase());
    for(const component of item.recipe)assert.ok(ids.has(String(component)));
  }
  for(const trinket of ['3340','3363','3364'])ids.add(trinket);
  assert.deepEqual(ids,new Set(Object.keys(manifest)));
  assert.deepEqual(ids,new Set(RiftContent.icons.filter(s=>/^\d+$/.test(s))));
  for(const key of ids){
    const b=file('assets/icons/'+key+'.png');
    assert.match(manifest[key].source,/^assets\/items\/icons2d\/.*\.png$/i);
    assert.equal(sha(b),manifest[key].sha256,key);
    assert.equal(b.readUInt32BE(0),0x89504e47);
    assert.equal(b.readUInt32BE(16),64);assert.equal(b.readUInt32BE(20),64)
  }
  assert.match(manifest['2420'].source,/3191_.*SeekersArmguard/i)
});

test('both Break3 animations have actual rigid motion and all referenced SFX are PCM',()=>{
  for(const side of ['red','blue']){
    const track=RiftBreakTracks[side],raw=gunzipSync(Buffer.from(track.data,'base64'));
    assert.equal(track.joints.length,side==='red'?17:16);
    const stride=track.joints.length*12;
    const matrices=new Float32Array(raw.buffer,raw.byteOffset,raw.length/4);
    assert.equal(matrices.length,stride*track.frames);
    assert.ok(matrices.every(Number.isFinite));
    assert.notDeepEqual(matrices.slice(0,stride),matrices.slice(90*stride,91*stride))
  }
  const data=gunzipSync(Buffer.from(RiftSpellPacks['roster-world'],'base64')),end=4+data.readUInt32LE();
  const meta=JSON.parse(data.subarray(4,end));
  assert.equal(data.length-end,meta.width*meta.height*4);
  for(const group of Object.values(meta.systems))for(const p of Object.values(group)){
    if(p.tex)assert.ok(meta.textures[p.tex]);
    if(p.mesh)assert.ok(meta.meshes[p.mesh])
  }
  const index=JSON.parse(file('assets/audio/world/sources.json'));
  assert.equal(index['tower-alert'].event,'Play_sfx_hud_Turret_targetingwarning');
  for(const [k,meta]of Object.entries(index)){
    const b=file('assets/audio/world/'+k+'.wav');
    assert.equal(sha(b),meta.sha256);
    assert.match(meta.event,/^Play_sfx_/);
    assert.equal(b.toString('ascii',0,4),'RIFF');
    assert.equal(b.toString('ascii',8,12),'WAVE');
    assert.equal(b.readUInt16LE(20),1);
    assert.ok(meta.seconds>.1&&meta.seconds<15)
  }
});
