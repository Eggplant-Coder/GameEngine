// Shipped assets only. The original game installation is not needed.
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {readFileSync}=require('node:fs');
const {join}=require('node:path');
const {gunzipSync}=require('node:zlib');
const {createHash}=require('node:crypto');
const file=path=>readFileSync(join(__dirname,'../assets',path));
const digest=bytes=>createHash('sha256').update(bytes).digest('hex');
const heroes=['ashe','garen','masteryi','ahri','leona','ezreal','darius','vi','lux','morgana'];
const replacements={'darius-base':89,'ezreal-base':150,'morgana-base':183,'vi-base':72};
require('../assets/skin0/manifest.js');
require('../assets/ready-five/manifest.js');
const preview={'nasus-base':85,'amumu-base':40,'kassadin-base':73,'blitzcrank-base':46,'veigar-base':50};

function model(key){
  const dir=preview[key]?'ready-five/':'skin0/';
  const bytes=file(dir+key+'.glb');
  const manifest=globalThis.RiftSkin0Models[key]??RiftReadyRoster.find(h=>h.key+'-base'===key).model;
  const info=JSON.parse(file(dir+key+'.json'));
  assert.equal(bytes.length,manifest.bytes);
  assert.equal(digest(bytes),manifest.sha256);
  assert.equal(digest(bytes),info.sha256);
  const js=file(dir+'models/'+key+'.js').toString();
  const [name,encoded]=JSON.parse('['+js.match(/^RiftModels\.receive\((.*)\);\s*$/)[1]+']');
  assert.equal(name,key);
  assert.deepEqual(gunzipSync(Buffer.from(encoded,'base64')),bytes);
  assert.equal(bytes.toString('ascii',0,4),'glTF');
  assert.equal(bytes.readUInt32LE(4),2);
  assert.equal(bytes.readUInt32LE(8),bytes.length);
  const split=20+bytes.readUInt32LE(12);
  const g=JSON.parse(bytes.subarray(20,split).toString());
  const bin=bytes.subarray(split+8);
  assert.equal(bin.length,bytes.readUInt32LE(split));
  assert.ok(bin.length-g.buffers[0].byteLength<4&&bin.length>=g.buffers[0].byteLength);
  function view(index){
    const {byteOffset:offset=0,byteLength:length}=g.bufferViews[index];
    assert.ok(length>0&&offset+length<=bin.length);
    return bin.subarray(offset,offset+length)
  }
  for(const img of g.images){
    assert.equal(img.mimeType,'image/png');
    assert.equal(view(img.bufferView).readUInt32BE(0),0x89504e47);
  }
  const data=g.accessors.map(a=>{
    const v=view(a.bufferView),T=({5121:Uint8Array,5123:Uint16Array,5126:Float32Array})[a.componentType];
    const n=a.count*({SCALAR:1,VEC2:2,VEC3:3,VEC4:4,MAT4:16})[a.type];
    assert.equal(v.length,n*T.BYTES_PER_ELEMENT);
    const arr=new T(v.buffer,v.byteOffset,n);
    if(T===Float32Array)assert.ok(arr.every(Number.isFinite));
    return arr
  });
  return {g,data,info}
}

for(const [key,joints] of Object.entries({...replacements,...preview}))test(key+' GLB preserves the rig, UVs, influences and animation tracks',()=>{
  const {g,data,info}=model(key),skin=g.skins[0];
  assert.equal(info.joints,joints);
  assert.equal(skin.joints.length,joints);
  assert.equal(data[skin.inverseBindMatrices].length,16*joints);
  const children=g.nodes.flatMap(n=>n.children||[]).sort((a,b)=>a-b);
  assert.deepEqual(children,skin.joints);
  for(const mesh of g.meshes)for(const {attributes:a,indices,material} of mesh.primitives){
    const n=data[a.POSITION].length/3;
    assert.ok(g.materials[material].pbrMetallicRoughness.baseColorTexture);
    assert.equal(data[a.TEXCOORD_0].length,2*n);
    assert.ok(data[indices].every(v=>v<n));
    assert.ok(data[a.JOINTS_0].every(v=>v<joints));
    const weights=data[a.WEIGHTS_0];
    for(let i=0;i<weights.length;i+=4){
      assert.ok(Math.abs(weights[i]+weights[i+1]+weights[i+2]+weights[i+3]-1)<.0001)
    }
  }
  assert.deepEqual(g.animations.map(a=>a.name),Object.keys(info.clips));
  if(preview[key]){
    assert.equal(new Set(g.nodes.map(n=>n.name)).size,g.nodes.length);
    for(const clip of ['idle1','attack1','attack2','run','death','spell1','spell2','spell3','spell4'])
      assert.ok(info.clips[clip],key+' '+clip);
    if(key==='nasus-base'){
      const primitive=g.meshes[0].primitives[0];
      const variant=primitive.extensions.KHR_materials_variants.mappings[0].material;
      assert.equal(g.materials[variant].name,'R_Avatar');
      assert.notEqual(variant,primitive.material);
      assert.notEqual(info.avatar,Object.values(info.parts)[0].texture);
      assert.ok(info.sources[info.avatar]&&g.images.length===2)
    }
    if(key==='veigar-base'){
      const toes=g.nodes.map((n,i)=>/^toe(_2)?$/.test(n.name)?i:-1).filter(i=>i>0);
      assert.equal(toes.length,2);
      for(const node of toes)assert.ok(g.animations.some(a=>a.channels.some(ch=>ch.target.node===node)))
    }
  }
  for(const clip of g.animations){
    assert.ok(info.clips[clip.name].animatedJoints>.7*joints);
    const pairs=new Set();
    for(const {sampler,target}of clip.channels){
      const k=target.node+'/'+target.path;
      assert.ok(!pairs.has(k)&&skin.joints.includes(target.node),clip.name+' '+k);
      pairs.add(k);
      const {input,output}=clip.samplers[sampler];
      const times=data[input],values=data[output];
      assert.ok(times.every((t,i)=>t>=0&&(!i||times[i-1]<t)),clip.name);
      assert.equal(values.length,times.length*(target.path==='rotation'?4:3));
      if(target.path==='rotation')for(let i=0;i<values.length;i+=4)
        assert.ok(Math.abs(Math.hypot(values[i],values[i+1],values[i+2],values[i+3])-1)<.001,clip.name)
    }
  }
});

test('Darius preserves handedness, winding and the separate Q windup',()=>{
  const {Matrix4,Vector3}=require('../vendor/three.cjs');
  const {g,data,info}=model('darius-base'),skin=g.skins[0];
  assert.equal(info.clips.spell1_windup.key,'Spell1Windup_Base');
  assert.notEqual(info.clips.spell1_windup.source,info.clips.spell1.source);
  const bindX=name=>{
    const bone=skin.joints.findIndex(index=>g.nodes[index].name===name);
    assert.notEqual(bone,-1);
    return new Matrix4().fromArray(data[skin.inverseBindMatrices],bone*16).invert().elements[12]
  };
  assert.ok(bindX('R_Hand')<0&&bindX('L_Hand')>0);
  const {indices,attributes:a}=g.meshes[0].primitives[0];
  const ids=data[indices],pos=data[a.POSITION],norm=data[a.NORMAL];
  const x=new Vector3(),y=new Vector3(),z=new Vector3(),n=new Vector3();
  let facing=0;
  for(let i=0;i<ids.length;i+=3){
    x.fromArray(pos,3*ids[i]);y.fromArray(pos,3*ids[i+1]);z.fromArray(pos,3*ids[i+2]);
    n.fromArray(norm,3*ids[i]);
    if(y.sub(x).cross(z.sub(x)).dot(n)>0)facing++
  }
  assert.ok(facing>.95*ids.length/3,'reflection reversed the triangle winding')
});

for(const h of [...heroes,...RiftReadyRoster.map(c=>c.key)])test(h+' base-skin emitters have complete atlases and bounded geometry',()=>{
  const tag='roster-'+h;
  require('../assets/'+(heroes.includes(h)?'':'ready-five/')+'effects/'+tag+'.js');
  const raw=gunzipSync(Buffer.from(globalThis.RiftSpellPacks[tag],'base64')),end=4+raw.readUInt32LE(0);
  const m=JSON.parse(raw.subarray(4,end).toString());
  assert.equal(m.hero,tag);assert.equal(m.version,1);
  assert.equal(raw.length-end,m.width*m.height*4);
  for(const t of Object.values(m.textures)){
    assert.ok(t.w>0&&t.h>0&&t.x>=0&&t.y>=0&&t.x+t.w<=m.width&&t.y+t.h<=m.height,t.path);
    assert.match(t.sha256,/^[0-9a-f]{64}$/);
  }
  for(const [id,system] of Object.entries(m.systems)){
    assert.ok(m.sourceNames[id].toLowerCase().startsWith(h+'_base_'),id);
    for(const e of Object.values(system)){
      for(const use of ['tex','lookup','mult','erosion'])if(e[use])assert.ok(m.textures[e[use]],e[use]);
      if(e.mesh)assert.ok(m.meshes[e.mesh],e.mesh)
    }
  }
  for(const mesh of Object.values(m.meshes)){
    const count=mesh.vertices.length/9;
    assert.ok(Number.isInteger(count)&&count>0&&count<65536);
    assert.ok(mesh.vertices.every(Number.isFinite));
    assert.equal(mesh.indices.length%3,0);
    assert.ok(mesh.indices.every(i=>Number.isInteger(i)&&i>=0&&i<count),mesh.path);
    if(mesh.skin){
      const {size,frames,weights,bones,matrices}=mesh.skin;
      assert.equal(matrices.length,size*frames*12);
      assert.equal(weights.length,count*4);assert.equal(bones.length,count*4);
      assert.ok(bones.every((bone,i)=>weights[i]===0||bone<size));
    }
  }
});

test('60 icons have matching bindings in the HUD and in the comparison room',()=>{
  const map=JSON.parse(file('skin0/icons.json'));
  const script=readFileSync(join(__dirname,'roster/review-data.js'),'utf8');
  const heroes=JSON.parse(script.slice(script.indexOf('=')+1).trim().replace(/;$/,''));
  const names=new Set(heroes.flatMap(h=>[h.portrait,...h.spells.map(s=>s.icon)]));
  assert.equal(names.size,60);
  const hud=readFileSync(join(__dirname,'../hud.js'),'utf8');
  const custom=JSON.parse(hud.match(/const skin0Icons=(\[[\s\S]*?\]);/)[1].replaceAll("'",'"'));
  assert.equal(custom.length,29);
  for(const [key,icon] of Object.entries(map)){
    assert.equal(icon.file,(custom.includes(key)?'skin0/':'')+'icons/'+key+'.png');
    assert.ok(names.has(icon.file.slice(0,-4)));
    const png=file(icon.file),size=icon.source.startsWith('v1/')?128:64;
    assert.equal(png.readUInt32BE(16),size);assert.equal(png.readUInt32BE(20),size);
    if(custom.includes(key))assert.equal(digest(png),icon.sha256)
  }
});
