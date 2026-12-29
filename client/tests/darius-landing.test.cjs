// Feed the same visible releases through the real display clock and
// particle batches, including the sub-tick paints used by the 60 Hz reel.
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {readFileSync}=require('node:fs');
const {join}=require('node:path');
const {gunzipSync}=require('node:zlib');
function offline(name){
  const js=readFileSync(join(__dirname,'../../play/'+name+'.js'),'utf8');
  return JSON.parse(js.slice(js.indexOf('=')+1).trim().replace(/;$/,''))
}
globalThis.RiftContent=offline('data');
globalThis.THREE=require('../vendor/three.cjs');
globalThis.Ridge={grid:{heightAt:()=>0}};
for(const name of ['interpolate','core','effects','particle-renderer','spell-effects','skill-particles',
                   'roster-projectiles','roster-body','roster-effects','assets/effects/roster-darius'])
  require('../'+name+'.js');
require('./roster_scenes.js');
const wasm=Buffer.from(offline('runtime').wasm,'base64'),ms=RiftContent.tick_ms;
const raw=gunzipSync(Buffer.from(RiftSpellPacks['roster-darius'],'base64')),end=4+raw.readUInt32LE(0);

function trial({stride=1,buffer=1.25,speed=1,dropHits=false,repeat=false}={}){
  const w=new WasmRift(wasm);
  const scene=RosterScenes.setup(w,6,4),start=w.tick;
  const view={scene:new THREE.Scene(),camera:new THREE.PerspectiveCamera(),renderer:{initTexture(){}},
    actors:new Map(),triggers:new Map(),effectVisible:()=>true,team:'Red'};
  const motion=new RiftMotion(ms),fx=new RiftRosterEffects.Player(view);
  const g=RiftSkillBrush.Brush.create(view,JSON.parse(raw.subarray(4,end)),raw.subarray(end),6144);
  fx.packs.set('Darius',g);
  const quad=g.b.quad;
  const layers=new Set();
  g.b.quad=function(e,...args){
    if(e===g.fx.r_tar[4]||e===g.fx.r_tar[5])layers.add('rocks');
    if(e===g.fx.r_tar_03[2])layers.add('ground');
    if(e===g.fx.r_tar_03[4])layers.add('flash');
    if(e===g.fx.r_tar_02[2])layers.add('ring');
    if(e===g.fx.r_tar_04[2])layers.add('spray');
    return quad.call(this,e,...args)
  };
  const wall=t=>(start+t)*ms/speed;
  motion.setSpeed(speed,0,buffer);
  motion.add(scene.initial,wall(0),true);
  const landings=new Set(),releases=new Set(),complete=new Set();
  function draw(t,lookahead=0){
    while(scene.n<t+lookahead){
      const state=scene.step(stride);
      const frame=dropHits?{...state,events:state.events.filter(e=>e.kind!=='Hit')}:state;
      motion.add(frame,wall(frame.tick-start));
      if(repeat)motion.add(frame,wall(frame.tick-start))
    }
    const slice=motion.time(wall(t+buffer)),f=slice.frame;
    if(slice.reset)fx.reset();
    view.shown=new Map(f.units.map(u=>[u.id.slot,u]));
    for(const e of f.events)if(e.source?.slot===6&&e.kind?.Release==='R')releases.add(e.tick);
    layers.clear();
    fx.begin(slice);
    for(const p of fx.pulses){
      if(p.slot!=='R')continue;
      assert.ok(releases.has(p.start),'impact preceded or outlived the wrong release');
      landings.add(p);
      if(f.tick-p.start<=6&&layers.size===5)complete.add(p.start)
    }
    assert.equal(g.b.dropped,0);
    return f
  }
  draw(0);
  return {draw,fx,start,releases,landings,complete,layers}
}

test('a repeated release packet needs no damage report and cannot duplicate the effect',()=>{
  const run=trial({dropHits:true,repeat:true});
  for(let i=1;i<=400;i++)run.draw(i/2,1.25);
  assert.equal(run.releases.size,2);
  assert.equal(run.landings.size,2);
  assert.deepEqual([...run.complete],[...run.releases]);
  run.fx.reset();
  assert.equal(run.fx.pulses.length,0)
});

test('a saturated queue of minor hits cannot suppress a confirmed Darius R',()=>{
  const run=trial();
  for(let i=1;i<=251;i++)run.draw(i/2,1.25);
  assert.equal(run.releases.size,0);
  const p={x:0,y:0,z:0};
  for(let i=0;i<80;i++)run.fx.pulse('Darius','W',run.start+125,null,p);
  assert.equal(run.fx.pulses.length,80);
  run.draw(126.5,1.25);
  assert.equal(run.fx.pulses.length,80);
  assert.equal(run.landings.size,1);
  for(let i=127;i<=132;i++)run.draw(i,1.25);
  assert.equal(run.complete.size,1)
});

for(const opts of [{fps:60},{fps:144},{fps:60,stride:4,buffer:8},{fps:60,speed:2}]){
  test('Darius R draws all five layers once per kill and recast '+JSON.stringify(opts),()=>{
    const run=trial(opts),step=1000*(opts.speed||1)/(ms*opts.fps);
    for(let t=.15;t<214;t+=step)run.draw(t,opts.buffer??1.25);
    assert.equal(run.releases.size,2);
    assert.deepEqual([...run.complete],[...run.releases],'first kill and nonlethal recast must both show the full impact');
    assert.equal(run.landings.size,2,'bleeds and subsequent frames must not replay the strike');
    assert.equal(run.fx.pulses.filter(p=>p.slot==='R').length,0,'old landing remained after expiry')
  })
}
