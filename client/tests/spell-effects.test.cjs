// These tests use only shipped Client files. No local game installation is needed.
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {gunzipSync}=require('node:zlib');
const {readFileSync}=require('node:fs');
const {join}=require('node:path');
function pack(champion){
  const file=join(__dirname,'../assets/effects/'+champion+'-spells.js');
  require(file);
  const bytes=gunzipSync(Buffer.from(globalThis.RiftSpellPacks[champion],'base64'));
  const end=4+bytes.readUInt32LE(0);
  const meta=JSON.parse(bytes.subarray(4,end).toString());
  assert.equal(meta.hero,champion);
  assert.equal(bytes.length-end,meta.width*meta.height*4);
  for(const [name,t] of Object.entries(meta.textures)){
    assert.ok(t.w>=1&&t.h>=1&&t.x>=0&&t.y>=0&&t.x+t.w<=meta.width&&t.y+t.h<=meta.height,name);
    assert.ok(t.path.toLowerCase().endsWith('/'+name+'.tex'),name);
  }
  return meta;
}
test('Ahri has distinct native outbound, swap and return elements, full-size trail UVs',()=>{
  const a=pack('ahri'),out=a.systems.Q_mis,back=a.systems.Q_mis_02;
  assert.equal(Object.keys(out).length,16);assert.equal(Object.keys(back).length,20);
  assert.ok(out.PreSwap&&back.Flash&&back.sparkles_burst);
  for(const [p,life] of [[out,.6],[back,.8]]){
    const ribbons=Object.values(p).filter(v=>v.name.startsWith('Trail'));
    assert.equal(ribbons.length,5);
    assert.ok(ribbons.every(v=>Math.abs(v.life-life)<1e-5));
    assert.equal(p.Trail3.tex,'ahri_base_q_trail_01');
    const tile=a.textures[p.Trail3.tex];
    assert.deepEqual([tile.w,tile.h],[512,256]);
  }
  assert.equal(out.Inner_Darkness.tex,'ahri_base_q_orbbackground');
  assert.equal(back.Inner_Light8.tex,'ahri_base_q_orbedge_3');
  assert.equal(out.Dissolve_SPHERE.mesh,back.DISSOLVE_SPHEREb.mesh);
  assert.equal(a.meshes[out.Dissolve_SPHERE.mesh].indices.length,480*3);
  assert.equal(back.Trail2.blend,4);assert.equal(out.Trail2.blend,1);
});
test('Charm uses the two passes of the 3D heart and three native ribbons',()=>{
  const a=pack('ahri'),p=a.systems.E_mis;
  assert.equal(p.HeartMesh_ADD1.tex,'ahri_base_heart_mesh_adjusted');
  assert.equal(p.HeartMesh_ADD1.mesh,p.HeartMesh_ALPHA2.mesh);
  assert.equal(a.meshes[p.HeartMesh_ADD1.mesh].indices.length,776*3);
  assert.ok(p.Trail6&&p.Trail7&&p.Trail8&&p.HeartMesh_WORLD1&&p.HeartMesh_WORLD3);
  assert.notEqual(p.HeartMesh_ADD1.tex,a.systems.E_buf.Hearts1.tex);
});
test('Lux separates orb, target, spinning staff joints, bubble and two field indicators',()=>{
  const a=pack('lux'),p=a.systems;
  assert.equal(p.Q_mis.Trail5.tex,'lux_base_q_trail');
  assert.equal(p.Q_tar.bars.tex,'runeprison');
  assert.ok(p.Q_tar.fireCircleTimer.mesh&&p.Q_tar.up_glow.mesh);
  for(const k of ['W_mis','W_mis_return']){
    assert.ok(p[k].Staff&&p[k].Staff1&&p[k+'_child'].Core_White);
    assert.equal(p[k].ball3.spin[1],700);
    const anchors=a.meshes[p[k].ball3.mesh].joints;
    assert.ok(anchors.joint2[0]-anchors.joint1[0]>280);
  }
  assert.equal(p.W_tar_shield.Bubble.tex,'lux_base_w_bw_shield_2d');
  assert.equal(p.W_tar_shield.Bubble.mult,'lux_base_w_rainbowmult');
  assert.equal(p.E_mis.Spinners.mesh,'lux_base_slash');
  assert.equal(p.E_tar_aoe_green.teamring_circle1.tex,'lux_base_e_indicator_blue');
  assert.equal(p.E_tar_aoe_red.teamring_circle.tex,'lux_base_e_indicator_red');
  assert.ok(p.E_tar_nova);
});

// Bind to real visible Frame data, without creating a WebGL context.
function offline(key){
  const src=readFileSync(join(__dirname,'../../play',key+'.js'),'utf8');
  return JSON.parse(src.slice(src.indexOf('=')+1).trim().replace(/;$/,''))
}
globalThis.RiftContent=offline('data');
require('../core.js');
require('../effects.js');
require('../particle-renderer.js');
require('../spell-effects.js');
const {FlightHistory}=RiftEffects;
const {Player,flight}=RiftSpellEffects;

test('a loaded champion does not give Q and E bindings to the rest of its kit',()=>{
  const fx=new Player({shown:new Map()});
  fx.packs.set('Ahri',{});fx.packs.set('Lux',{});
  for(const hero of ['Ahri','Lux','Ezreal','Morgana'])for(const letter of 'PQWER'){
    const kind=hero+'.'+letter;
    assert.equal(fx.has(kind),['Ahri.Q','Ahri.E','Lux.Q','Lux.W','Lux.E'].includes(kind),kind)
  }
});

function battle(seat,slot){
  const w=new WasmRift(Buffer.from(offline('runtime').wasm,'base64'));
  const opponent=(seat+5)%10,y=(seat%5-2)*220;
  require('./roster_scenes.js');
  w.start(7001,null,{map:'Fixture',roster:RosterScenes.rows.map(([hero])=>hero)});
  w.submit(seat,{Learn:slot});
  w.submit(seat,{Move:{x:-310,y}});w.submit(opponent,{Move:{x:310,y}});
  w.run(228);
  const view={shown:new Map()},fx=new Player(view),hist=new FlightHistory();
  fx.packs.set('Ahri',{batch:{reset(){}}});fx.packs.set('Lux',{batch:{reset(){}}});
  function show(raw){
    const copy=JSON.stringify(raw);
    view.shown=new Map(raw.units.map(u=>[u.id.slot,u]));
    hist.observe(raw);fx.observe({...raw,sampleTick:raw.tick},hist);
    assert.equal(JSON.stringify(raw),copy);
    return raw
  }
  const initial=show(w.delta(seat));
  const target=initial.units.find(u=>u.seat===opponent).pos;
  const cast=()=>w.submit(seat,{Cast:{slot,point:target,target:null}});
  cast();
  const advance=(n=1)=>{
    w.run(n);return show(w.delta(seat))
  };
  return {w,fx,hist,view,opponent,advance,cast,show}
}

test('visible history changes phase once, interpolates the real path and drops ambiguous ribbons',()=>{
  for(const [hero,slot]of [[3,'Q'],[8,'W']]){
    const {advance,hist,show}=battle(hero,slot);
    const incoming=[];
    for(let i=0;i<14;i++){
      const f=advance(3),p=f.projectiles[0];
      if(!p)continue;
      const t=hist.info(p),v=flight(p,t,f.tick,105);
      assert.equal(v.at(0).x,p.pos.x);
      assert.equal(v.at(2).x,t.path[0].x);
      if(t.path.length>1){
        const mid=v.at(RiftContent.tick_ms*1.5/1000);
        assert.ok(Math.abs(mid.x-(p.pos.x+t.path.at(-2).x)*.5)<1e-5);
      }
      if(incoming.at(-1)!==v.back)incoming.push(v.back);
      if(i===11){
        show({...f,projectiles:[p,{...p}]});
        assert.equal(hist.info(p),null);
        break
      }
    }
    assert.deepEqual(incoming,[false,true])
  }
});
test('binding records a real root while its projectile is still moving',()=>{
  const {advance,fx,opponent}=battle(8,'Q');
  let f;
  for(let i=0;i<17;i++)f=advance();
  assert.equal(fx.controls.get(opponent)?.kind,'Lux.Q');
  assert.equal(fx.controls.get(opponent).until,f.units.find(v=>v.seat===opponent).effects.rooted);
  assert.equal(f.projectiles.length,1);
  assert.ok(advance(3).projectiles[0].pos.x>f.projectiles[0].pos.x);
});
test('the charm impact can use the previous visible missile, unrelated stuns have no binding',()=>{
  const {advance,fx,opponent}=battle(3,'E');
  for(let i=0;i<18;i++)advance();
  assert.equal(fx.controls.size,0);
  const f=advance();
  assert.equal(f.projectiles.length,0);
  assert.equal(fx.controls.get(opponent)?.kind,'Ahri.E');
  assert.ok(fx.hits.find(hit=>hit.id===opponent));
  fx.reset();
  const v=fx.view;
  const target=f.units.find(u=>u.seat===opponent);
  v.shown=new Map([[opponent,target]]);
  fx.observe({...f,sampleTick:f.tick},new FlightHistory());
  assert.equal(fx.controls.size,0);
});
test('sparse charm updates can end between samples without forging a visible trajectory',()=>{
  for(const gap of [2,3,4,6]){
    const {advance,fx,hist,opponent}=battle(3,'E');
    advance(9);const frame=advance(10-gap),shot=hist.info(frame.projectiles[0]);
    const original=JSON.stringify(shot.path);
    advance(gap);
    assert.equal(fx.controls.get(opponent)?.kind,'Ahri.E');
    assert.equal(hist.size,0);
    assert.equal(JSON.stringify(shot.path),original);
    assert.equal(RiftSpellEffects.nearby(shot,{pos:{x:310,y:700}},125,frame.tick+gap),false)
  }
});
test('barrier is not a projectile sprite and both applications follow the shield amount',()=>{
  const {advance,fx,view,show}=battle(8,'W');
  advance(9);assert.equal(fx.shields.size,0);
  let f=advance();
  assert.ok(fx.shielded(view.shown.get(8)));
  assert.equal(fx.shields.get(8).stacked,false);
  for(let i=10;i<42;i++)f=advance();
  assert.equal(fx.shields.get(8).stacked,true);
  assert.equal(f.projectiles.length,0);
  fx.reset();
  show(f);
  assert.equal(fx.shields.size,0,'a lone shield snapshot is not proof of a Lux cast')
});
test('a clean disconnect or loss of sight drops particle history and does not invent an impact',()=>{
  const {advance,fx,show,hist}=battle(3,'Q');
  const f=advance(13),p=f.projectiles[0];
  show({...f,tick:f.tick+1,projectiles:[]});
  assert.equal(hist.info(p),null);
  assert.equal(fx.hits.length,0);
  show({...f,tick:f.tick+2,projectiles:[p]});
  assert.equal(hist.info(p).path.length,1);
  fx.reset();hist.reset();
  assert.equal(fx.casts.size+fx.hits.length+fx.controls.size+fx.shields.size+hist.size,0)
});

test('Lux E recast links a hit only to the visible arrival and corresponding allied area',()=>{
  const {advance,fx,opponent,cast,view}=battle(8,'E');
  view.team='Red';
  for(let n=1;n<=18;n++)advance();
  assert.equal(fx.areas.size,1);
  assert.equal([...fx.areas.values()][0].source,8);
  cast();advance();
  assert.equal(fx.areas.size,0);
  assert.ok(fx.hits.find(hit=>hit.kind==='Lux.E'&&hit.id===opponent))
});
