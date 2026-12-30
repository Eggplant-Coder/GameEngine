// Run without a browser, game installation or access to any release server.
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {readFileSync,readdirSync}=require('node:fs');
const {join}=require('node:path');
const {createHash}=require('node:crypto');
const raw=path=>readFileSync(join(__dirname,'..',path));
const read=path=>raw(path).toString('utf8').replaceAll('\r\n','\n');
const digest=bytes=>createHash('sha256').update(bytes).digest('hex');
require('../../play/data.js');
require('../assets/ready-five/manifest.js');
require('../../play/runtime.js');
const names=RiftReadyRoster.map(row=>row.hero), worker=RiftRuntime.worker;
const abilities=RiftContent.abilities.slice(10,15);
const initial=RiftContent.default_roster.slice();
const live=RiftContent.champions.map(c=>c.key);
globalThis.location={search:'?hero=blitzcrank'};
globalThis.THREE=require('../vendor/three.cjs');
globalThis.Ridge={grid:{heightAt:()=>0}};
for(const path of ['ready-five/setup','core','particle-renderer','skill-particles','ready-five/visuals','tests/five_scenes'])
  require('../'+path+'.js');
const wasm=Buffer.from(RiftRuntime.wasm,'base64');

test('registered kits use one live engine and a separate exercise entry',()=>{
  assert.deepEqual(names,['Nasus','Amumu','Kassadin','Blitzcrank','Veigar']);
  assert.equal(live.length,15);
  assert.deepEqual(live.slice(10),names.map(n=>n.toLowerCase()));
  assert.doesNotMatch(read('../峽谷對戰.html'),/practice-data|RiftReadySim/);
  assert.match(read('ready-five/arena.html'),/play\/runtime\.js/);
  assert.doesNotMatch(read('ready-five/arena.html'),/client\/live\.js/);
  assert.equal(RiftRuntime.practiceOnly,undefined);
  assert.deepEqual(initial,RiftContent.default_roster);
  assert.equal(digest(wasm),RiftContent.kernel_sha256);
  require('../ready-five/practice-data.js');
  assert.ok(RiftRuntime.worker.startsWith(worker));
  assert.ok(RiftRuntime.worker.endsWith(read('ready-five/exercise.js')));
  assert.equal(RiftRuntime.practiceOnly,true);
  assert.equal(RiftFive.line[RiftRuntime.startSeat],'Blitzcrank');
  assert.equal(new Set(RiftContent.default_roster).size,10);
  const w=new WasmRift(wasm),desc=w.description;
  assert.equal(desc.seats,10);
  assert.deepEqual(desc.champions.slice(10),names);
  assert.equal(digest(Buffer.from(RiftRuntime.wasm,'base64')),RiftContent.kernel_sha256);
  assert.equal(Buffer.from(desc.rules).toString('hex'),RiftContent.rules_hash);
  for(const [i,hero]of RiftReadyRoster.entries()){
    assert.equal(hero.hero,names[i]);
    assert.equal(hero.key,abilities[i].key);
    assert.equal(abilities[i].spells.length,5);
    assert.equal(hero.spells.map(s=>s.slot).join(''),'PQWER');
    assert.ok(hero.selection.radius>0&&hero.selection.height>0);
    assert.equal(RiftContent.champions[i+10].selection_radius,hero.selection.radius)
  }
});

test('30 native portraits and icons are linked to 25 local clips and their evidence',()=>{
  const map=JSON.parse(read('assets/ready-five/icons.json'));
  const marks=JSON.parse(read('ready-five/motion-data.js').split('=')[1].trim().replace(/;$/,''));
  const results=JSON.parse(read('ready-five/evidence.json'));
  const icons=new Set(),missing=[];
  for(const [i,h]of RiftReadyRoster.entries()){
    icons.add(h.key);
    const board=raw('ready-five/'+h.key+'.webp');
    assert.equal(board.toString('ascii',8,12),'WEBP');
    for(const [j,spell]of h.spells.entries()){
      icons.add(spell.icon);
      const slug=h.key+'-'+spell.slot.toLowerCase(),index=i*5+j;
      const entry=marks[index],result=results[index];
      assert.equal(entry.slug,slug);
      assert.equal(result.label,h.hero+'.'+spell.slot);
      assert.equal(result.samples.length,3);
      assert.ok(result.peak>0&&result.used.length);
      assert.ok(entry.anchor>=0&&entry.anchor<entry.frames/60);
      assert.equal(entry.ref!=null,!!spell.video);
      if(!spell.video)missing.push(slug);
      const video=raw('ready-five/motion/'+slug+'.mp4');
      assert.equal(video.toString('ascii',4,8),'ftyp');
      assert.ok(video.includes(Buffer.from('avc1'))&&!video.includes(Buffer.from('soun\u0000\u0000\u0000\u0000')))
    }
  }
  assert.equal(marks.length,25);assert.equal(results.length,25);
  assert.equal(readdirSync(join(__dirname,'../ready-five/motion')).filter(s=>s.endsWith('.mp4')&&!s.includes('.tmp.')).length,25);
  assert.deepEqual(missing,['amumu-p','kassadin-p','veigar-p']);
  assert.equal(icons.size,30);
  assert.deepEqual(new Set(Object.keys(map)),icons);
  for(const name of icons){
    const png=raw('assets/ready-five/icons/'+name+'.png');
    const size=map[name].source.startsWith('v1/')?128:64;
    assert.equal(png.readUInt32BE(16),size);assert.equal(png.readUInt32BE(20),size);
    assert.equal(digest(png),map[name].sha256)
  }
});

function observerTrial(i,j,adjust=()=>{},filter=()=>true){
  const w=new WasmRift(wasm),scene=FiveScenes.trial(w,i,j);
  const view={actors:new Map(),triggers:new Map(),shown:new Map(),team:'Blue'};
  const fx=new RiftFiveEffects(view);
  fx.packs.set(scene.hero,{reset(){}});
  function frame(f){
    f.sampleTick=f.tick;
    f.events=f.events.filter(filter);
    view.shown=new Map(f.units.map(u=>[u.id.generation===1?u.id.slot:u.id.slot+':'+u.id.generation,u]));
    fx.observe(f)
  }
  frame(scene.initial);
  return {fx,scene,step(){
    adjust(w,scene,scene.n+1);
    const f=scene.step();frame(f);
    return f
  }}
}

test('two Blitzcrank marks keep the first timer and fire only on observed damage',()=>{
  function extra(w,s,n){
    const enemy=s.initial.units.find(u=>u.seat===s.foe);
    if(n===1)w.submit(s.i,{Learn:'E'});
    if(n===16)w.submit(s.i,{Cast:{slot:'E',point:enemy.pos,target:null}});
    if(n===21)w.submit(s.i,{Attack:enemy.id});
    if(n===38)w.submit(s.i,'Stop')
  }
  for(const hide of [false,true]){
    const {step,fx}=observerTrial(3,4,extra,e=>!hide||e.kind!=='Hit'||e.tick<40||e.tick>=82);
    const hits=[];
    for(let n=1;n<=88;n++){
      const f=step();
      for(const ev of f.events)if(ev.kind==='Hit')hits.push(ev.tick)
    }
    assert.deepEqual(fx.pulses.filter(p=>p.slot==='bolt').map(p=>p.start),hide?[]:hits.slice(2,4));
    assert.equal(fx.pulses.filter(p=>p.slot==='bolt').length,hide?0:2);
    assert.equal(fx.pulses.filter(p=>p.slot==='R').length,1);
    assert.equal(fx.pulses.filter(p=>p.slot==='E').length,1);
    assert.equal(fx.marks.size,0)
  }
});

test('a new round or loss of a visible target cannot leave a cage, curse or impact',()=>{
  for(const [i,j,n]of [[0,2,16],[1,0,17],[3,3,20],[4,2,15],[4,3,32]]){
    const {step,fx}=observerTrial(i,j);
    for(let t=0;t<n;t++)step();
    assert.ok(fx.marks.size+fx.fields.size>0);
    if(fx.marks.size){
      fx.view.shown.clear();
      fx.observe({sampleTick:fx.tick+1,events:[],areas:[],projectiles:[],me:{ap:0}});
      assert.equal(fx.marks.size,0)
    }
    fx.reset();
    for(const map of [fx.actors,fx.fields,fx.marks,fx.units])assert.equal(map.size,0);
    assert.equal(fx.pending.length+fx.shots.length+fx.pulses.length,0)
  }
});
