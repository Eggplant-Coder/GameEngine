const {test}=require('node:test');
const assert=require('node:assert/strict');
const {readFileSync}=require('node:fs');
const {join}=require('node:path');
function offline(key){
  const js=readFileSync(join(__dirname,'../../play',key+'.js'),'utf8');
  return JSON.parse(js.slice(js.indexOf('=')+1).trim().replace(/;$/,''))
}
globalThis.RiftContent=offline('data');
require('../core.js');
require('./roster_scenes.js');
require('../effects.js');
const w=new WasmRift(Buffer.from(offline('runtime').wasm,'base64'));
const {shotProfile,FlightHistory,areaSpell}=RiftEffects;
function cast(seat,slot){
  w.start(7001,null,{map:'Fixture',roster:RosterScenes.rows.map(([hero])=>hero)});
  w.submit(seat,{Learn:slot});w.run(1);
  const before=w.delta(seat);
  w.submit(seat,{Cast:{slot,point:{x:0,y:before.me.pos.y},target:null}});
}
test('Ahri Q has one outward phase, one observed return and no dormant trail',()=>{
  for(const stride of [1,4]){
    cast(3,'Q');
    const history=new FlightHistory(),phases=[];
    for(let i=0;i<68;i+=stride){
      w.run(stride);const f=w.delta(3);
      const before=JSON.stringify(f);
      history.observe(f);
      for(const p of f.projectiles){
        assert.equal(shotProfile(p),'Ahri.Q');
        const phase=history.returning(p);
        if(phase!==phases.at(-1))phases.push(phase);
      }
      assert.equal(JSON.stringify(f),before);
    }
    assert.deepEqual(phases,[false,true]);
    assert.equal(history.size,0);
  }
});
test('missing visibility, generation replacement and overlapping missiles never cross-link',()=>{
  cast(3,'Q');w.run(26);
  const first=w.delta(3);w.run(6);
  const second=w.delta(3),q=second.projectiles[0];
  assert.ok(q.dir.x<0);
  for(const change of [{owner:null},{owner:{...q.owner,generation:q.owner.generation+1}}]){
    const h=new FlightHistory();
    h.observe(first);const other={...q,...change};
    h.observe({...second,projectiles:[other]});
    assert.equal(h.returning(other),false);
  }
  const h=new FlightHistory();
  h.observe(first);h.observe({...second,projectiles:[q,{...q}]});
  assert.equal(h.returning(q),false);
  h.observe({...second,projectiles:[]});h.observe(second);
  assert.equal(h.returning(q),false);
  h.reset();assert.equal(h.size,0);
});
test('geometry-only area records are not mistaken for spells',()=>{
  for(const [seat,slot,expected] of [[8,'E','Lux.E'],[9,'W','Morgana.W']]){
    cast(seat,slot);w.run(42);const f=w.delta(seat);
    assert.ok(f.areas.some(a=>areaSpell(a)===expected));
    assert.ok(f.areas.filter(a=>a.kind<10).every(a=>!areaSpell(a)));
  }
});
test('fan, regular attacks, flurries and unseen owners preserve their visible kind',()=>{
  cast(0,'W');w.run(10);const f=w.delta(0);
  assert.equal(f.projectiles.length,7);
  assert.ok(f.projectiles.every(p=>shotProfile(p)==='Volley'));
  assert.equal(shotProfile({kind:'Attack'}),'Attack');
  assert.equal(shotProfile({kind:'Attack'},{kind:'Turret'}),null);
  assert.equal(shotProfile({kind:'Attack'},{champion:'Ashe'}),'Ashe.Attack');
  assert.equal(shotProfile({kind:'Flurry'}),'Flurry');
  assert.equal(shotProfile({kind:{Spell:['unknown','Q']}}),null);
});

// No dependency on the separate research tree or on native game files.
test('offline textures are unique, decodable PNGs within the shared 1 MiB budget',()=>{
  const source=join(__dirname,'../assets/effects/battle-textures.js');
  const bundle=readFileSync(source);
  assert.ok(bundle.length<=1024*1024);
  require(source);
  const textures=Object.entries(globalThis.RiftFxImages);
  assert.deepEqual(textures.map(([key])=>key),
    ['haze','aura','wisps','star','flare','spokes','globe','ice','chi','bind']);
  const distinct=new Set();
  for(const [key,data] of textures){
    const bytes=Buffer.from(data,'base64');
    assert.equal(bytes.subarray(0,8).toString('hex'),'89504e470d0a1a0a',key);
    assert.equal(bytes.subarray(12,16).toString(),'IHDR',key);
    const width=bytes.readUInt32BE(16),height=bytes.readUInt32BE(20);
    assert.ok(width>0&&height>=width,key);
    distinct.add(data)
  }
  assert.equal(distinct.size,textures.length);
});
