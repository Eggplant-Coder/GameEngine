// Validate the browser audio calls without speakers or access to audio assets.
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {readFileSync}=require('node:fs');
const {join}=require('node:path');
const {runInNewContext}=require('node:vm');
const source=readFileSync(join(__dirname,'../audio.js'),'utf8');
require('../../play/data.js');
require('../../play/runtime.js');
require('../ready-five/practice-data.js');
require('../assets/audio/attacks/manifest.js');
require('../core.js');
const config={tick_ms:RiftContent.tick_ms,champions:[...RiftContent.champions,...RiftReadySim.champions]};
const id={slot:1,generation:1},focus={x:0,y:0};
const cue=(kind,tick=15)=>({id:tick,source:id,tick,kind});
const frame=(tick,...events)=>({tick,me:{id},units:[{id,pos:focus,champion:'Garen'}],events});
function audio(){
  const played=[];
  class Audio{
    constructor(path){this.path=path;this.calls=0;played.push(this)}
    async play(){this.paused=false;this.calls++}
    pause(){this.paused=true}
  }
  const sound=runInNewContext(source+'\nLocalSound',{
    Audio,RiftContent:config,RiftAttackSounds
  });
  sound.toggle({setAttribute(){}});
  return {sound,played}
}

test('only a fresh visible release plays audio, no attack on windup, stale or recycled ID',()=>{
  const {sound,played}=audio();
  sound.frame(frame(15,cue('Basic')),focus);
  sound.frame(frame(17,cue('BasicRelease')),focus);
  sound.frame(frame(18,{...cue('BasicRelease',18),source:{...id,generation:2}}),focus);
  assert.equal(played.length,0);
  sound.frame(frame(19.25,cue('BasicRelease',19)),focus);
  assert.equal(played.length,1);
  assert.match(played[0].path,/garen-release-/);
});

const gold=(tick=15,value=21)=>({...cue('LastHit',tick),value});
test('the swing and coin follow pause, speed and match reset together',()=>{
  const {sound,played}=audio();
  sound.frame(frame(15,cue('BasicRelease'),gold()),focus);
  assert.equal(played.length,2);
  assert.match(played[0].path,/last-hit\/gold\.wav$/);
  assert.match(played[1].path,/garen-release-/);
  assert.ok(played[1].volume<played[0].volume);
  sound.frame(frame(15),focus,true);
  assert.ok(played.every(a=>a.paused));
  sound.frame(frame(15),focus,false,2);
  sound.frame(frame(16),focus,false,2);
  assert.ok(played.every(a=>a.calls===2&&a.playbackRate===2));
  sound.reset();
  assert.ok(played.every(a=>a.paused));
  sound.frame(frame(0),focus);
  assert.ok(played.every(a=>a.calls===2));
  sound.frame(frame(3,gold(3)),focus);
  assert.match(played[2].path,/last-hit\/gold\.wav$/)
});

test('only an actual on-time personal minion payout makes a coin sound',()=>{
  const {sound,played}=audio();
  sound.frame(frame(18,cue('Death'),cue('Hit'),gold(18,0),gold(19),gold(11),
    {...gold(18),source:null},{...gold(18),source:{slot:3,generation:1}},
    {...gold(18),source:{slot:1,generation:2}}),focus);
  assert.equal(played.length,0);
  sound.frame(frame(21.3,gold(18)),{x:5500,y:0});
  assert.equal(played.length,1);
  assert.ok(played[0].priority&&played[0].volume>0);
  assert.match(played[0].path,/last-hit\/gold\.wav$/);
  sound.toggle({setAttribute(){}});
  sound.frame(frame(45,gold(45)),focus);
  assert.equal(played.length,1);
  assert.ok(played[0].paused)
});

test('several minions in one burst do not stack, every payout uses the same sample',()=>{
  const {sound,played}=audio();
  sound.frame(frame(15,gold(),{...gold(),id:17}),focus);
  sound.frame(frame(15.6,gold()),focus);
  sound.frame(frame(16,gold(16)),focus);
  sound.frame(frame(17,gold(17)),focus);
  assert.equal(played.length,1);
  sound.frame(frame(25,gold(25)),focus);
  sound.frame(frame(40,gold(40)),focus);
  assert.deepEqual(played.map(a=>a.path.split('/').pop()),['gold.wav','gold.wav','gold.wav']);
  assert.ok(played.every(a=>a.volume===played[0].volume));
  assert.ok(!/createOscillator|exponentialRampToValueAtTime/.test(source))
});

test('the shared reward is one complete verified game sample at the original pitch and length',()=>{
  const file=name=>readFileSync(join(__dirname,'../assets/audio/last-hit',name));
  const index=JSON.parse(file('sources.json'));
  const hash=data=>require('node:crypto').createHash('sha256').update(data).digest('hex');
  assert.equal(index.event,'Play_sfx_GoldAquisition_P_cast');
  assert.equal(index.media,661711436);
  assert.equal(index.source_sha256,'a7f8f3c2cc019fb0f1939368c904098f5efc5da17f438e6708c1898b90d53ac4');
  assert.equal(hash(file('661711436.wem')),index.source_sha256);
  const b=file('gold.wav');
  assert.equal(hash(b),index.wav_sha256);
  assert.equal(b.toString('ascii',0,4),'RIFF');
  assert.equal(b.readUInt16LE(20),1);
  assert.equal(b.readUInt16LE(22),2);
  assert.equal(b.readUInt32LE(24),44100);
  assert.equal(b.readUInt32LE(40)/4,74380);
  let peak=0;
  for(let j=44;j<b.length;j+=2)peak=Math.max(peak,Math.abs(b.readInt16LE(j))/32768);
  assert.equal(index.pcm_gain,.225);
  assert.ok(peak>.38&&peak<.39,'one 6 dB trim from the original full-length WAV');
});

test('all 15 actual lane last hits have unique hero audio and one identical payout cue',()=>{
  const live=new WasmRift(Buffer.from(RiftRuntime.wasm,'base64'));
  const practice=new WasmRift(Buffer.from(RiftReadySim.wasm,'base64'));
  const paid=new Set(),launches=new Set(),impacts=new Set();
  assert.equal(Object.keys(RiftAttackSounds).length,15);
  for(const [hero,profile]of Object.entries(RiftAttackSounds)){
    const w=RiftReadySim.names.includes(hero)?practice:live;
    const roster=w.description.roster.slice(),at=roster.indexOf(hero);
    if(at>=0)roster[at]=roster[1];
    roster[1]=hero;
    w.start(42,null,{roster});
    w.submit(1,{Move:{x:-156,y:95}});w.run(1710);
    const {sound,played}=audio();
    let target,found=false,hit,release;
    while(w.tick<2010&&!found){
      const f=w.delta(1),before=played.length;
      const victim=f.units.find(u=>u.team==='Red'&&['Melee','Caster','Siege'].includes(u.kind)&&
        u.in_range&&u.hp>0&&u.hp<=f.me.ad);
      if(victim&&victim.id.slot!==target){
        target=victim.id.slot;
        assert.equal(w.submit(1,{Attack:victim.id}),null)
      }
      sound.frame(f,focus);
      const clips=played.slice(before).map(a=>a.path.split('/assets/audio/')[1]);
      for(const e of f.events.filter(e=>e.source?.slot===1&&e.tick>1710)){
        if(e.kind==='BasicRelease'){
          release=e.tick;
          const clip=clips.find(c=>profile.release.includes(c));
          assert.ok(clip,hero+' missing at release '+e.tick);
          launches.add(clip)
        }
        if(e.kind==='Hit'){
          hit=e.tick;
          const clip=clips.find(c=>profile.impact.includes(c));
          assert.ok(clip,hero+' missing at contact '+e.tick);
          impacts.add(clip)
        }
        if(e.kind==='LastHit'){
          assert.equal(e.tick,hit,hero);
          assert.ok(e.value>0,hero);
          found=true
        }
      }
      const coins=played.slice(before).filter(a=>a.path.includes('/last-hit/'));
      assert.equal(coins.length,Number(found),hero);
      if(found)paid.add([coins[0].path,coins[0].volume,coins[0].playbackRate].join('/'));
      w.run(1)
    }
    assert.ok(found,hero+' missed payment');
    assert.equal(hit>release,config.champions.find(c=>c.key===hero.toLowerCase()).missile>0,hero)
  }
  assert.equal(launches.size,15);
  assert.equal(impacts.size,15);
  assert.deepEqual([...paid],['./client/assets/audio/last-hit/gold.wav/0.085/1'])
});

test('impact material belongs to the target, and unrelated hits are silent',()=>{
  for(const [kind,team,monster,mat] of [['Turret','Red',null,'Stone'],['Siege','Red',null,'Metal'],
    ['Super','Blue',null,'Stone'],['Monster','Neutral','Red','Wood'],['Melee','Red',null,'impact']]){
    const {sound,played}=audio(),target={slot:33,generation:2};
    const f=frame(15,{...cue('BasicRelease'),target},{...cue('Hit'),target},{...cue('Hit'),target});
    f.units.push({id:target,kind,team,monster,pos:{x:250,y:0},hp:70});
    sound.frame(f,focus);
    assert.equal(played.length,2);
    assert.ok(RiftAttackSounds.Garen[mat].includes(played[1].path.split('/assets/audio/')[1]),mat);
    sound.frame(frame(25,{...cue('Hit',25),target}),focus);
    assert.equal(played.length,2)
  }
});

test('ranged sounds require contact with the same target generation and expire on loss of sight',()=>{
  const {sound,played}=audio(),target={slot:33,generation:1};
  const shot=(t,...events)=>{
    const f=frame(t,...events);f.units[0].champion='Ashe';
    f.units.push({id:target,kind:'Melee',pos:{x:600,y:0},hp:221});return f
  };
  sound.frame(shot(15,{...cue('BasicRelease'),target}),focus);
  sound.frame(shot(16,{...cue('Hit',16),target}),focus);
  sound.frame(shot(22,{...cue('Hit',22),target:{...target,generation:2}}),focus);
  assert.equal(played.length,1);
  sound.frame(frame(23),focus);
  sound.frame(shot(25,{...cue('Hit',25),target}),focus);
  assert.equal(played.length,1)
});

// A full source missile plays past one second. The Stop event owns just
// this release's voice, whether it reaches its victim or disappears.
function ahriFlight(){
  const {sound,played}=audio(),target={slot:44,generation:1};
  const victim={id:target,kind:'Melee',pos:{x:190,y:0},hp:125};
  const shot={kind:'Attack',owner:id,target,pos:{x:131,y:0}};
  const event=(kind,tick,serial=0)=>({...cue(kind,tick),id:serial,target});
  const send=(tick,events=[],shots=[],victims=[victim],paused=false,speed=1)=>{
    const f=frame(tick,...events);f.sampleTick=Math.floor(tick);
    f.units[0].champion='Ahri';f.units.push(...victims);f.projectiles=shots;
    sound.frame(f,focus,paused,speed)
  };
  return {sound,played,target,shot,victim,event,send}
}

test('both Ahri basic missiles fade linearly for 100 ms after contact, leaving the gold and hit intact',()=>{
  for(const [serial,distance,travel] of [[0,190,4],[1,560,10]]){
    const {played,send,event,shot,victim}=ahriFlight();
    victim.pos.x=distance;
    send(10,[event('BasicRelease',10,serial)]);
    const flight=played[0],level=flight.volume;
    assert.ok(flight.path.endsWith('ahri-release-'+(serial+1)+'.wav'));
    for(let n=1;n<travel;n++){
      shot.pos.x=Math.min(distance,58*n);
      send(10+n,[],[shot]);
      assert.equal(flight.volume,level);
      assert.equal(flight.flightStop,undefined)
    }
    const contact=10+travel;
    send(contact,[event('Hit',contact),gold(contact)]);
    const [,coin,impact]=played;
    assert.equal(flight.flightStop.ms,100);
    assert.equal(flight.flightStop.tick,contact);
    assert.equal(flight.volume,level);
    assert.match(coin.path,/last-hit\/gold\.wav$/);
    assert.match(impact.path,/ahri-attack\//);
    const hitGain=impact.volume;
    send(contact+50/33);
    assert.ok(Math.abs(flight.volume-level*.5)<1e-9);
    send(contact+50/33,[],[],[victim],true);
    assert.ok(played.every(a=>a.paused));
    send(contact+50/33,[],[],[victim],false,2);
    assert.ok(Math.abs(flight.volume-level*.5)<1e-9);
    send(contact+101/33);
    assert.equal(flight.volume,0);
    assert.ok(flight.paused);
    assert.equal(coin.volume,.085);assert.equal(impact.volume,hitGain);
    assert.ok(!impact.paused&&!coin.paused);
    send(contact+5,[],[],[victim],true);
    send(contact+5);
    assert.equal(flight.calls,2,'silenced voice resumed after pause')
  }
});

test('a vanished or lost Ahri shot stops without inventing a hit, including after a target slot is reused',()=>{
  for(const reason of ['miss','unseen','reused']){
    const {played,send,event,shot,victim}=ahriFlight();
    send(15,[event('BasicRelease',15)]);
    send(16,[],[shot]);
    const targets=reason==='unseen'?[]:reason==='reused'?[{...victim,id:{slot:44,generation:2}}]:[victim];
    send(17,[],[],targets);
    send(19,[event('Hit',19)]);
    send(21);
    assert.equal(played.length,1,reason);
    assert.equal(played[0].volume,0);
    assert.ok(played[0].paused)
  }
});

test('one Ahri shot ending cannot stop a different target’s flight or survive reset',()=>{
  const {played,sound,send,event,shot,victim}=ahriFlight();
  const other={...victim,id:{slot:45,generation:1},pos:{x:510,y:0}};
  const shots=[shot,{...shot,target:other.id}],both=[victim,other];
  send(10,[event('BasicRelease',10)],[],both);
  send(12,[{...event('BasicRelease',12,1),target:other.id}],[shot],both);
  send(13,[],shots,both);
  send(14,[event('Hit',14)],shots.slice(1),both);
  send(18,[],shots.slice(1),both);
  assert.equal(played[0].volume,0);
  assert.ok(played[1].volume>0&&!played[1].flightStop);
  sound.reset();assert.ok(played.every(a=>a.paused));
  send(0);send(1,[event('Hit',1)]);
  assert.equal(played.length,3)
});

test('every selected sample has a base-skin event, branch and local WAV',()=>{
  const dir=join(__dirname,'../assets/audio'),index=JSON.parse(readFileSync(join(dir,'attacks/sources.json')));
  const verified=new Set();
  for(const [hero,profile]of Object.entries(RiftAttackSounds)){
    for(const [slot,paths]of Object.entries(profile)){
      if(slot==='armor')continue;
      for(const path of paths){
        const info=index[path],raw=readFileSync(join(dir,path));
        assert.equal(info.bank,hero+'_Base_SFX');
        assert.ok(info.event.startsWith('Play_sfx_'+hero+'_'+hero+'BasicAttack_'));
        if(slot==='release')assert.match(info.event,/_(OnCast|OnMissileLaunch)$/);
        else assert.match(info.event,/_OnHit$/);
        if(!['release','impact'].includes(slot))assert.equal(info.material,slot);
        assert.equal(raw.toString('ascii',0,4),'RIFF');
        assert.equal(raw.toString('ascii',8,12),'WAVE');
        assert.equal(require('node:crypto').createHash('sha256').update(raw).digest('hex'),info.sha256);
        verified.add(path)
      }
    }
  }
  assert.equal(verified.size,Object.keys(index).length)
});
