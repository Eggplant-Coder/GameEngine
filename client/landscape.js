// Offline scene adapter for the provided Web-LOL 16.18 map. Geometry and DXT mips are unmodified.
const RiftScene=(()=>{
 const T=THREE,base='./client/assets/maps/scene/';
 const data=new Map(),textures=new Map(),models=new Map(),fractures=new Map();
 let info,ground,source,ready=false;
 const decode=str=>Uint8Array.fromBase64?Uint8Array.fromBase64(str):Uint8Array.from(atob(str),c=>c.charCodeAt(0));
 async function inflate(str){
  const stream=new Blob([decode(str)]).stream().pipeThrough(new DecompressionStream('gzip'));
  return new Response(stream).arrayBuffer()
 }
 function loadPart(name){
  return new Promise((ok,fail)=>{
   const tag=document.createElement('script');
   tag.src=base+name+'.js';
   tag.onload=()=>{tag.remove();ok()};
   tag.onerror=()=>fail(Error('找不到 '+tag.src));
   document.head.append(tag)
  })
 }
 async function dds(key,bytes){
  const meta=info.textures[key],buffer=await inflate(bytes);
  const dxt1=meta.format==='DXT1',mips=[];
  let w=meta.width,h=meta.height,at=128;
  for(let i=0;i<meta.mipLevels;i++){
   const length=Math.ceil(w/4)*Math.ceil(h/4)*(dxt1?8:16);
   mips.push({width:w,height:h,data:new Uint8Array(buffer,at,length)});
   at+=length;w=Math.max(1,w>>1);h=Math.max(1,h>>1)
  }
  if(at!==buffer.byteLength)throw Error('Texture length mismatch '+key);
  const t=new T.CompressedTexture(mips,meta.width,meta.height,dxt1?T.RGBA_S3TC_DXT1_Format:T.RGBA_S3TC_DXT5_Format);
  t.name=key;t.colorSpace=T.SRGBColorSpace;t.flipY=false;t.anisotropy=4;
  t.wrapS=t.wrapT=key==='grasstint_srx'?T.ClampToEdgeWrapping:T.RepeatWrapping;
  t.magFilter=T.LinearFilter;t.minFilter=T.LinearMipmapLinearFilter;t.needsUpdate=true;
  textures.set(key,t)
 }
 function accessor(doc,buf,id){
  const a=doc.accessors[id],v=doc.bufferViews[a.bufferView],width={SCALAR:1,VEC2:2,VEC3:3,VEC4:4}[a.type];
  const C={5121:Uint8Array,5123:Uint16Array,5125:Uint32Array,5126:Float32Array}[a.componentType];
  const size=C.BYTES_PER_ELEMENT,off=(a.byteOffset||0),pos=(v.byteOffset||0),stride=v.byteStride||width*size;
  if(stride===width*size)return new T.BufferAttribute(new C(buf,pos+off,width*a.count),width,!!a.normalized);
  // Deinterleave mixed RGBA8/float records so color never causes another full VBO upload.
  const src=new C(buf,pos,v.byteLength/size),dst=new C(a.count*width);
  for(let i=0;i<a.count;i++)for(let k=0;k<width;k++)dst[i*width+k]=src[(off+i*stride)/size+k];
  return new T.BufferAttribute(dst,width,!!a.normalized)
 }
 function mesh(doc,buf,node,tex){
  const def=doc.meshes[node.mesh],root=new T.Group();root.name=node.name;
  if(node.translation)root.position.fromArray(node.translation);
  if(node.scale)root.scale.fromArray(node.scale);
  if(node.rotation)root.quaternion.fromArray(node.rotation);
  for(const prim of def.primitives){
   const geom=new T.BufferGeometry(),a=prim.attributes;
   for(const [key,attr] of [['POSITION','position'],['TEXCOORD_0','uv'],['COLOR_0','color']]){
    if(a[key]!=null)geom.setAttribute(attr,accessor(doc,buf,a[key]))
   }
   if(prim.indices!=null)geom.setIndex(accessor(doc,buf,prim.indices));
   geom.computeBoundingSphere();
   const m=doc.materials[prim.material],ref=doc.textures[m.pbrMetallicRoughness.baseColorTexture.index];
   const image=ref.source??ref.extensions.EXT_texture_webp.source;
   const map=tex?tex[image]:textures.get(doc.images[image].name);
   if(!map)throw Error('Missing texture '+image);
   const material=new T.MeshBasicMaterial({map,side:m.doubleSided?T.DoubleSide:T.FrontSide,
    alphaTest:m.alphaMode==='MASK'?(m.alphaCutoff??.5):0,vertexColors:a.COLOR_0!==undefined,fog:false});
   if(m.name.endsWith('/VertexDeform_inst')){
    material.onBeforeCompile=shader=>{
     shader.uniforms.tintAtlas={value:textures.get('grasstint_srx')};
     shader.vertexShader='varying vec2 vLocalGround;\n'+shader.vertexShader.replace('#include <begin_vertex>',
       '#include <begin_vertex>\nvLocalGround = (modelMatrix * vec4(transformed, 1.)).xz / 14850. + .5;');
     shader.fragmentShader='varying vec2 vLocalGround; uniform sampler2D tintAtlas;\n'+shader.fragmentShader.replace('#include <map_fragment>',
       '#include <map_fragment>\ndiffuseColor.rgb *= texture2D(tintAtlas,vLocalGround).rgb;');
    };
    material.customProgramCacheKey=()=>'grass-tint'
   }
   root.add(new T.Mesh(geom,material))
  }
  return root
 }
 // Broken3 is invisible during normal play. Partition its rigid triangles
 // once, retaining the original map UVs and material for both tower teams.
 function pieces(doc,buf,node,tex){
  const skin=doc.skins[node.skin],parts=new Map();
  const root=mesh(doc,buf,node,tex);
  for(const [i,prim] of doc.meshes[node.mesh].primitives.entries()){
   const shape=root.children[i],geometry=shape.geometry;
   const joints=accessor(doc,buf,prim.attributes.JOINTS_0),indices=geometry.index.array;
   const groups=new Map();
   for(let j=0;j<indices.length;j+=3){
    const bone=joints.getX(indices[j]);
    if(joints.getX(indices[j+1])!==bone||joints.getX(indices[j+2])!==bone)throw Error('Invalid turret rigid mesh');
    if(!groups.has(bone))groups.set(bone,[]);
    groups.get(bone).push(indices[j],indices[j+1],indices[j+2])
   }
   for(const [bone,triangles] of groups){
    const part=new T.BufferGeometry();
    for(const [key,value] of Object.entries(geometry.attributes))part.setAttribute(key,value);
    part.setIndex(triangles);
    const id=doc.nodes[skin.joints[bone]].name;
    parts.set(id,new T.Mesh(part,shape.material))
   }
  }
  return parts
 }
 async function building(name,encoded){
  const buf=decode(encoded).buffer,head=new DataView(buf);
  if(head.getUint32(0,true)!==0x46546c67)throw Error('Bad GLB '+name);
  const n=head.getUint32(12,true),doc=JSON.parse(new TextDecoder().decode(new Uint8Array(buf,20,n)));
  const bin=buf.slice(28+n);
  const images=await Promise.all(doc.images.map(async img=>{
   const v=doc.bufferViews[img.bufferView],start=v.byteOffset||0;
   const bitmap=await createImageBitmap(new Blob([new Uint8Array(bin,start,v.byteLength)],{type:img.mimeType}),
    {premultiplyAlpha:'none',colorSpaceConversion:'none'});
   const tex=new T.Texture(bitmap);tex.colorSpace=T.SRGBColorSpace;tex.flipY=false;tex.needsUpdate=true;return tex
  }));
  const group=new T.Group();
  if(name.endsWith('-turret')){
   // On the blue statue the generic weapon marker is behind the crystal.
   // joint2 lies inside the colored emitter on both supplied tower rigs.
   const socket=doc.nodes.findIndex(node=>node.name==='joint2');
   if(socket>=0){
    const point=new T.Vector3();
    for(let j=socket;j>=0;j=doc.nodes.findIndex(node=>node.children?.includes(j))){
     const n=doc.nodes[j];
     if(n.scale)point.multiply(new T.Vector3().fromArray(n.scale));
     if(n.rotation)point.applyQuaternion(new T.Quaternion().fromArray(n.rotation));
     if(n.translation)point.add(new T.Vector3().fromArray(n.translation))
    }
    group.userData.muzzle=point.toArray()
   }
  }
  for(const node of doc.nodes){
   if(node.name==='Broken3'&&name.endsWith('-turret')){
    fractures.set(name,pieces(doc,bin,node,images));continue
   }
   if(node.mesh==null||node.extras?.initiallyHidden&&!node.extras?.destroyedVisible)continue;
   const part=mesh(doc,bin,node,images);
   part.userData.dead=!!node.extras?.destroyedVisible;group.add(part)
  }
  models.set(name,group)
 }
 async function load(renderer,progress){
  if(ready)return;
  if(!renderer.extensions.has('WEBGL_compressed_texture_s3tc'))throw Error('需要支援 S3TC 的 WebGL 2 顯示卡');
  await loadPart('scene');
  let cursor=0,loaded=0;
  async function loadNext(){
   while(cursor<info.parts){
   const i=cursor++;
   await loadPart(i);
   const chunk=data.get(i);data.delete(i);
   await Promise.all(Object.entries(chunk).map(async([key,str])=>{
    if(key==='geometry')source=await inflate(str);
    else if(info.textures[key])await dds(key,str);
    else await building(key,str)
   }));
   progress(++loaded,info.parts)
   }
  }
  await Promise.all([loadNext(),loadNext(),loadNext()]);
  ground=new T.Group();
  const doc=info.doc;
  function place(i){
   const node=doc.nodes[i];
   if(node.mesh!=null)return mesh(doc,source,node);
   const p=new T.Group();
   if(node.scale)p.scale.fromArray(node.scale);
   for(const j of node.children||[])if(!info.hidden.includes(doc.nodes[j].name))p.add(place(j));
   return p
  }
  for(const i of doc.scenes[doc.scene].nodes)ground.add(place(i));
  source=null;ground.scale.set(1,1,-1);ground.position.set(-Ridge.half,0,Ridge.half);
  ready=true
 }
 function draw(view,world){
  if(!view.rift){
   const layer=new T.Group();layer.add(ground.clone());
   view.fortModels=Ridge.structures.map(v=>{
    const key=(v.team?'red-':'blue-')+v.model;
    const obj=models.get(key).clone();
    obj.matrixAutoUpdate=false;
    obj.matrix.fromArray(v.transform)
     .premultiply(new T.Matrix4().makeScale(1,1,-1))
     .premultiply(new T.Matrix4().makeTranslation(-Ridge.half,0,Ridge.half))
     .multiply(new T.Matrix4().makeScale(100,100,100));
    layer.add(obj);return obj
   });
   view.scene.add(layer);view.rift=layer;layer.updateWorldMatrix(true,true);
   layer.traverse(obj=>{obj.matrixAutoUpdate=false;obj.matrixWorldAutoUpdate=false})
  }
  view.rift.visible=true;
  for(const u of world.forts)for(const part of view.fortModels[u.site].children)part.visible=part.userData.dead===(u.hp<=0)
 }
 function wild(view,u){
  const A=view.add.bind(view),x=u.x,z=u.y,k=1+u.camp.rank*.2;
  const glow=u.camp.rank===2?0xe3b6ff:0xffcb74;
  const bob=Math.sin(view.seconds*3+u.id)*4;
  const p=u.swing?Math.sin((1-u.swing.left/u.swing.total)*Math.PI):0;
  A('flat',0x081918,x+10,5,z,91*k,1,87*k);
  A('rock',0x40384d,x,(68+bob)*k,z,72*k,78*k,67*k,u.id);
  A('gem',glow,x,(122+bob)*k,z,53*k,84*k,48*k,.2,0,0,true);
  for(const s of [-1,1]){
   A('rock',0x786887,x+s*68*k,(63+bob+78*p)*k,z,42*k,54*k,46*k,s*.2);
   A('gem',glow,x+s*63*k,(104+bob+78*p)*k,z,20*k,43*k,23*k,0,s*.4,0,true)
  }
 }
 return {load,wild,draw,pieces:side=>fractures.get(side+'-turret'),
  index:v=>{info=v},receive:(k,v)=>data.set(k,v),get ready(){return ready}}
})();
