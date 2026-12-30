'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {readFileSync,statSync,readdirSync}=require('node:fs');
const {join}=require('node:path');
const {createHash}=require('node:crypto');
require('../../play/data.js');
require('../../play/runtime.js');
require('../core.js');
require('./roster_scenes.js');
require('../assets/audio/attacks/manifest.js');
require('../spell-cues.js');
require('../wem.js');
require('../assets/audio/skills/setups.js');
const {Tracker}=RiftSpellCues;
const packs={},bundles={},root=join(__dirname,'../assets/audio/skills');
const sha=b=>createHash('sha256').update(b).digest('hex');
const info=JSON.parse(readFileSync(join(root,'sources.json'),'utf8'));
globalThis.RiftSpellAudio={receive(row,data){
  packs[row.hero]=row.events;bundles[row.hero]=[row.ids,Buffer.from(data,'base64')]
}};
for(const hero of Object.keys(info))require(join(root,hero.toLowerCase()+'.js'));
const linked=['Ashe.P','Ezreal.P','Morgana.P'];
const sim=new WasmRift(Buffer.from(RiftRuntime.wasm,'base64'));
function trial(i,k,options={}){
  const scene=RosterScenes.setup(sim,i,k),track=new Tracker(),events=[];
  track.update(scene.initial);
  const stride=options.stride??1;
  for(let n=0;n<(options.count??scene.count);n+=stride){
    if(options.input)options.input(scene,n);
    const f=scene.step(stride);
    events.push(...track.update(f))
  }
  return events.filter(e=>e.owner===RiftSpellCues.key(scene.initial.me.id)&&(!e.slot||e.slot===scene.slot))
}
const names=rows=>rows.filter(c=>c.op==='play').map(c=>c.event);

test('all ten Skin0 packs have complete original RIFF media, exact provenance and a 20 MB budget',()=>{
  const codec=RiftWemCodec(RiftWemSetups),seen=new Set();
  let total=0;
  assert.equal(Object.keys(info).length,10);
  for(const [hero,entry]of Object.entries(info)){
    const [ids,bytes]=bundles[hero];
    assert.equal(entry.bank,hero+'_Base_SFX');
    assert.equal(sha(bytes),entry.sha256);
    const rows=codec.add(ids,bytes);
    let offset=0;
    for(const {id,ch,samples}of rows){
      const src=entry.files[id],raw=bytes.subarray(offset,offset+src.bytes);
      assert.equal(raw.toString('ascii',0,4),'RIFF');
      assert.equal(sha(raw),src.sha256);
      assert.equal(samples,src.frames);
      assert.equal(ch,src.channels);
      assert.ok(!seen.has(id));seen.add(id);
      assert.equal(Buffer.from(codec.remux(id)).toString('ascii',0,4),'OggS');
      offset+=src.bytes;total+=raw.length
    }
    assert.equal(offset,bytes.length);
    const routes=new Set();
    for(const [name,actions]of Object.entries(packs[hero])){
      assert.doesNotMatch(name,/Dance3D|Recall3D|Joke3D|Laugh3D|Death3D|Taunt3D|_VO_/i);
      const collect=p=>typeof p==='number'?[p]:Object.values(p).flatMap(collect);
      for(const act of actions){
        for(const id of collect(act.pool)){
          assert.ok(ids.includes(id));
          const [gain,cents,loop]=act.voices[id];
          assert.ok(gain>=-96&&gain<=12&&Math.abs(cents)<=2400&&(loop===0||loop===1));
          routes.add(id)
        }
      }
    }
    assert.deepEqual(routes,new Set(ids));
    assert.deepEqual(Object.keys(entry.unresolved).length,hero==='Ashe'?4:0)
  }
  assert.equal(seen.size,489);
  const bytes=readdirSync(root).reduce((n,f)=>n+statSync(join(root,f)).size,0);
  const runtime=['audio.js','wem.js','spell-audio.js','spell-cues.js','tests/roster/audio-cues.js',
    'tests/roster/sound-review.js'].reduce((n,f)=>n+statSync(join(__dirname,'..',f)).size,0);
  const old=readFileSync(join(__dirname,'../audio.js'),'utf8').split(';')[0];
  const fallback=Object.entries(JSON.parse(old.slice(old.indexOf('{'))))
    .filter(([k])=>!['ahri-attack','oracle','garen-aa','leona-aa','masteryi-aa','baron-basic'].includes(k))
    .flatMap(([,files])=>files).reduce((n,f)=>n+statSync(join(root,'..',f)).size,0);
  assert.ok(bytes+runtime+fallback<20_000_000&&total<bytes);
  assert.throws(()=>codec.add([999],bundles.Lux[1].subarray(0,54)),/incomplete/);
  assert.throws(()=>codec.remux(-1),/unknown/)
});

test('all 50 current slots dispatch only their own WEMs or a verified shared trigger',()=>{
  const dedicated=[],references=[];
  for(let i=0;i<10;i++)for(let k=0;k<5;k++){
    const hero=RosterScenes.rows[i][0],label=hero+'.'+'PQWER'[k],rows=trial(i,k);
    const fired=names(rows);
    if(linked.includes(label)){
      assert.ok(rows.some(e=>e.op==='link'),label);
      assert.equal(fired.length,0,label);references.push(label)
    }else{
      assert.ok(fired.length,label);
      for(const event of fired)assert.ok(packs[hero][event],label+' '+event);
      dedicated.push(label)
    }
  }
  assert.equal(dedicated.length,47);
  assert.deepEqual(references,linked)
});

test('Ahri Q goes out, hits, returns, hits again and ends on catch, with distinct voices and fades',()=>{
  const events=trial(3,1,{count:70});
  assert.deepEqual(names(trial(3,1,{count:70,stride:4})),names(events));
  assert.deepEqual(names(events),['AhriQ_OnCast','AhriQMissile_OnMissileLaunch','AhriQDamage_hit',
    'AhriQReturnMissile_OnMissileLaunch','AhriQReturnDamage_hit','AhriQReturnMissile_buffdeactivate']);
  assert.equal(events.filter(c=>c.op==='stop'&&c.group==='Q/flight').length,2);
  const q=packs.Ahri;
  assert.equal(q.AhriQMissile_OnMissileLaunch[0].stop[1],500);
  assert.equal(q.AhriQReturnMissile_OnMissileLaunch[0].stop[1],750);
  for(const p of [q.AhriQDamage_hit[0],q.AhriQReturnDamage_hit[0]]){
    assert.equal(p.pool.sequence.length,7);
    assert.notDeepEqual(p.pool.sequence[0],p.pool.sequence[1]);
    assert.deepEqual(p.pool.sequence[1],p.pool.sequence[6])
  }
});
test('empowered hits, a double R, shield and snare edges remain separate',()=>{
  const axe=names(trial(6,4));
  assert.equal(axe.filter(x=>x==='DariusExecute_OnHit').length,2);
  assert.equal(axe.filter(x=>x==='DariusExecute_hit_kill').length,1);
  assert.ok(names(trial(6,2)).includes('DariusNoxianTacticsONHAttack_OnHit'));
  assert.ok(names(trial(7,2)).includes('ViWBuff_hit_champ'));
  assert.ok(!names(trial(4,2)).includes('LeonaSolarBarrier_hitwhiff'));
  const q=names(trial(8,1,{count:105}));
  assert.equal(q.filter(x=>x==='LuxLightBindingMis_OnBuffActivate').length,2);
  assert.equal(q.filter(x=>x==='LuxLightBindingMis_OnBuffDeactivate').length,2);
  assert.equal(names(trial(8,2)).filter(x=>x.includes('WaveShield')).length,4);
  assert.equal(names(trial(8,3)).filter(x=>x.endsWith('_hit')).length,1);
  assert.equal(names(trial(9,4)).filter(x=>x==='MorganaR_detonate').length,1)
});
test('a missile that leaves vision stops without generating a hit or a fake return',()=>{
  const sc=RosterScenes.setup(sim,3,3),tr=new Tracker(),rows=[];
  tr.update(sc.initial);
  for(let j=0;j<11;j++)rows.push(...tr.update(sc.step()));
  const lost=sc.step();lost.projectiles=[];lost.events=[];
  const q=tr.update(lost);
  assert.ok(rows.some(e=>e.phase==='flight'));
  assert.ok(q.some(e=>e.op==='stop'));
  assert.deepEqual(names(q),[]);
  assert.deepEqual(tr.update(lost),[]);
  const hide=sc.step();hide.units=hide.units.filter(u=>u.seat!==3);hide.events=[];hide.projectiles=[];
  assert.ok(tr.update(hide).some(c=>c.op==='clear'&&c.owner===RiftSpellCues.key(sc.initial.me.id)));
  tr.reset();
  assert.equal(tr.actors.size,0);assert.equal(tr.waiting.length,0)
});

test('old, duplicate and off-roster events cannot replay an old cast',()=>{
  const sc=RosterScenes.setup(sim,1,3),tr=new Tracker();
  tr.update(sc.initial);
  const f=sc.step(),one=tr.update(f);
  assert.ok(names(one).includes('GarenE_OnCast'));
  assert.deepEqual(tr.update(f),[]);
  const old={...f,tick:f.tick+1000,events:f.events.map(e=>({...e,id:e.id+1000}))};
  tr.reset();assert.deepEqual(names(tr.update(old)),[]);
  const off={...f,units:f.units.map(u=>({...u,champion:'Veigar'}))};
  tr.reset();assert.deepEqual(tr.update(off),[])
});

test('the 50 local review clips reference playable sound events and the correct hero',()=>{
  require('./roster/audio-cues.js');
  assert.equal(Object.keys(RiftSkillReview).length,50);
  for(const [slug,row]of Object.entries(RiftSkillReview)){
    assert.ok(slug.startsWith(row.hero.toLowerCase()+'-'));
    let prev=0,fired=0;
    for(const [time,cue]of row.logs){
      assert.ok(Number.isInteger(time)&&time>=prev);prev=time;
      if(cue.op==='play'){
        assert.ok(packs[row.hero][cue.event]&&cue.gain>0,slug+' '+cue.event);fired++
      }else if(cue.op==='basic'){
        assert.doesNotMatch(cue.path,/\.\.|:|^\//);
        assert.ok(statSync(join(__dirname,'../assets/audio',cue.path)).size>44);fired++
      }else assert.ok(['clear','stop','link'].includes(cue.op))
    }
    assert.ok(fired>0,slug)
  }
});
test('Ashe champion frost impacts keep the native AA variants, with no borrowed passive',()=>{
  const src=JSON.parse(readFileSync(join(root,'../attacks/sources.json'),'utf8'));
  const attacks=packs.Ashe.AsheBasicAttack_OnHit;
  assert.equal(attacks.length,1);
  assert.equal(attacks[0].pool.length,3);
  for(const path of RiftAttackSounds.Ashe.impact){
    const r=src[path];
    assert.equal(r.event,'Play_sfx_Ashe_AsheBasicAttack_OnHit');
    assert.ok(attacks[0].pool.includes(r.media));
    assert.equal(info.Ashe.files[r.media].sha256,r.original)
  }
  require('./roster/audio-cues.js');
  const at=RiftSkillReview['ashe-p'].logs;
  assert.equal(at.filter(([,c])=>c.op==='play'&&c.shared&&c.event==='AsheBasicAttack_OnHit').length,1);
  assert.ok(!at.some(([,c])=>c.path?.includes('ashe-impact')))
});

test('miss, recast, multi-leg, timed expiry and sustain cues use distinct edges',()=>{
  const miss=trial(4,2,{count:136,input(s,n){
    if(n===25)sim.check({op:'practice',route:sim.route,seat:s.foe,action:{Teleport:{x:810,y:810}}})
  }});
  assert.ok(names(miss).includes('LeonaSolarBarrier_hitwhiff'));
  assert.ok(!names(miss).includes('LeonaSolarBarrier_hit'));
  const yi=trial(2,2,{count:135});
  assert.equal(names(yi).filter(e=>e==='Meditate_OnBuffDeactivate').length,1);
  const ahri=trial(3,4,{count:133});
  assert.equal(names(ahri).filter(e=>e==='AhriR_OnCast').length,3);
  assert.equal(names(ahri).filter(e=>e==='AhriR_OnBuffActivate').length,1);
  assert.equal(names(ahri).filter(e=>e==='AhriR_OnBuffDeactivate').length,1);
  const inner=trial(6,1,{count:35,input(s,n){
    if(n===2)sim.check({op:'practice',route:sim.route,seat:s.foe,action:{Teleport:{x:s.A.x+172,y:s.A.y}}})
  }});
  assert.ok(names(inner).includes('DariusCleave_hit_inner'));
  assert.ok(!names(inner).includes('DariusCleave_hit_outter'))
});
