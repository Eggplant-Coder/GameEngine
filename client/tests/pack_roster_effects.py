"""Additional skin0 emitters for the Client. Build with the local .cuda Python."""
import argparse
import base64
import gzip
import io
import json
import re
import struct
from pathlib import Path

import numpy as np
from convert_skin0 import names, animation, matrix, skeleton, records
from pack_spell_effects import (GAME, OUTPUT, Archive, Image, TexConverter, binfile,
                                 check, curve, emitter, files, path_id, sha, tile)

heroes=('Ashe','Garen','MasterYi','Ahri','Leona','Ezreal','Darius','Vi','Lux','Morgana')

def allsystems(h,game=None):
 ar=Archive(game or GAME,h);s=ar.read(f'data/characters/{h}/skins/skin0.bin')
 linked=binfile.BinReader(io.BytesIO(s[4:])).read_binfile_header()[1]
 byid={};resources={};errors=[]
 for f in [None]+linked:
  if f and 'skins' not in f.lower() and 'multi_'not in f.lower():continue
  if f and path_id(f)not in ar.files: continue
  blob=s if f==None else ar.read(f)
  if blob[:4]!=b'PROP':continue
  for lab,tp,chunk,reader in records(blob):
   try:r=reader.read_binfile_entry(tp).to_serializable()
   except Exception as exc:
    if b'Particles/'in chunk or b'particles/'in chunk:errors.append((lab,str(exc)[:35]))
    continue
   if 'resourceMap'in r and f==None:resources.update(r['resourceMap'])
   if 'particleName'in r:byid['{%08x}'%lab]=r
 data={v['particleName']:v for v in byid.values()}
 return ar,data,byid,resources,errors


def profiles(s):
    return (s.get('complexEmitterDefinitionData') or [])+(s.get('{6781e762}') or [])


def skills(h,data):
 out={}
 for k,v in data.items():
  short=re.sub('(?i)^'+h+'_Base_','',k).lower()
  match={
   "Ahri":"^(orb$|p$|p_heal_|p_tar$|p_orb_champion$|w_|r_mis|r_tar$|r_cas$|r_ready_aura|r_indicator_[123]$)",
   "Lux":"^(p_|r_|ba_mis$|ba_tar$)",
   "Garen":"^(p_heal|p_boost|q_|w_(buff|cas|deflect|shoulder)|e_(tar$|armorshred$)|r_(tar_impact|sword_tar|cas))",
   "Ashe":"^(freeze|q_(mis|ready|buf|tar)|w_|e_|r_|ba_(mis|tar))",
   "Leona":"^(p_|q_|w_(buf|cas_|tar)|e_(cas|mis|tar)|r_)",
   "MasterYi":"^(p_(trail_1|tar)|q_(mis|cas|tar|end|hit)|w_(buf|cas|dmg)|e_(sword|buff)|r_(cas|buf$|buf_lvl[23]$|onbuffkill))",
   "Vi":"^(armorshred($|_child|_hit_[12]$|_hold)|passive_(shield|buff$|backpack|ready)|q_(mis$|tar$|channel|fist)|e_(cas|activate|tar|shockwave_tar)|r_(cas|run|dash_tar|dunk|jump|land|target|fist_r|knockback_tar|pillar))",
   "Darius":"^(passive_overhead_max_stack|p_(enraged|axe)|hemo_(counter_0[1-5]$|bleed_indicator_hit)|q_(?!mis_axis)|w_(weapon_0[1-4]$|tar)|e_|r_(cast_axe|tar$|tar_02|tar_03|tar_04|refresh_01))",
   "Morgana":"^(p_heal|q_(cas$|mis_update|tar)|w_(cas$|tar_update|tar__enemy)|e_|r_(beam_level|buff_update|cas|initial|indicator|tar_explode))",
   "Ezreal":"^(p_glow|ba_cas$|q_|w_(cas|mis|hit$|tar$)|e_|r_)"
  }[h]
  if re.search(match,short)and profiles(v):out[short]=profiles(v)
 return out


def scb_mesh(b):
    major,minor=struct.unpack_from('<2H',b,8)
    n,f,flags=struct.unpack_from('<3I',b,140)
    old=major==2
    colors=0 if old else struct.unpack_from('<I',b,176)[0]
    start=176 if old else 180
    base=start+12*n
    first=base+4*n*colors+12
    check(b[:8]==b'r3d2Mesh' and major in (2,3) and minor==2 and flags in (1,2,5),'mesh version')
    check(len(b)==first+100*f+(flags&1)*9*f+(24 if flags==5 else 0),'mesh length')
    vertices=[];indices=[];seen={}
    for j in range(f):
        at=first+100*j
        uv=struct.unpack_from('<6f',b,at+76)
        for corner,i in enumerate(struct.unpack_from('<3I',b,at)):
            check(i<n,'invalid vertex')
            u,v=uv[corner],uv[corner+3]
            key=i,u,v
            if key not in seen:
                seen[key]=len(seen)
                xyz=struct.unpack_from('<3f',b,start+12*i)
                bgra=b[base+4*i:base+4*i+4] if colors else bytes([255]*4)
                vertices.extend([*xyz,u,v,bgra[2],bgra[1],bgra[0],bgra[3]])
            indices.append(seen[key])
    return dict(vertices=vertices,indices=indices,sha256=sha(b))


def articulated(ar,mesh):
    # Hawkshot's wings and Trueshot Barrage's bow use separate, tiny rigs.
    b=ar.read(mesh['{8c41a32e}'])
    skl=ar.read(mesh['{90595a15}'])
    anm=ar.read(mesh['mAnimationName'])
    nodes,labels,parents,inverse,influences=skeleton(skl,1)
    t,tracks=animation(anm)
    off=12+struct.unpack_from('<I',b,8)[0]*80
    _,ni,n,stride,_=struct.unpack_from('<5I',b,off)
    indices=np.frombuffer(b,'<u2',ni,off+60)
    check(stride==52 and indices.max()<n,'skin layout')
    lookup={j:h for h,j in labels.items()}
    frames=[]
    for frame in range(len(t)):
        world=[];mats=[]
        for j,node in enumerate(nodes):
            ref=lookup[j]
            def sample(key):
                seq=tracks.get((ref,key))
                return seq[frame] if seq is not None else node[key]
            local=matrix(sample('translation'),sample('rotation'),sample('scale'))
            world.append(local if parents[j]<0 else world[parents[j]]@local)
            mats.extend((world[-1]@inverse[j].reshape(4,4).T)[:3,:].ravel())
        frames.extend(mats)
    vertices=[];bones=[];weights=[]
    for i in range(n):
        v=struct.unpack_from('<3f4B4f3f2f',b,off+60+2*ni+i*stride)
        vertices.extend([*v[:3],*v[-2:],255,255,255,255])
        bones.extend([int(influences[j])if w>0 else 0 for j,w in zip(v[3:7],v[7:11])])
        weights.extend(v[7:11])
    return dict(vertices=vertices,indices=indices.tolist(),sha256=sha(b),animationSha256=sha(anm),
                skeletonSha256=sha(skl),skin=dict(bones=bones,weights=weights,matrices=frames,
                    size=len(nodes),frames=len(t),duration=float(t[-1])))


def read_level(raw):
    # Pick an authored level, never resize a parent or sample adjoining mips.
    w,h=struct.unpack_from('<HH',raw,4)
    level=0
    while max(w,h)>256 and min(w,h)>8 and raw[11] and raw[9] in (10,12,13,14,20):
        extent=(w*h*4 if raw[9]==20 else ((w+3)//4)*((h+3)//4)*(8 if raw[9]==10 else 16))
        w,h=w//2,h//2
        raw=raw[:4]+struct.pack('<HH',w,h)+raw[8:-extent]
        level+=1
    with Image.open(io.BytesIO(TexConverter.tex_to_dds(raw))) as im:
        check(im.size==(w,h),'dimension mismatch')
        return w,h,level,im.convert('RGBA').tobytes()


def atlas(ar,paths):
    pictures=[];tex={};seen={};placed=[]
    for name,path in paths.items():
        blob=ar.read(path)
        w,h,mip,data=read_level(blob)
        pictures.append((h,w,name,path,data,mip,sha(blob)))
    width=2048
    x=y=row=0
    for h,w,name,path,rgba,mip,digest in sorted(pictures,reverse=True):
        sig=(w,h,sha(rgba))
        if sig not in seen:
            if x+w>width:
                x,y,row=0,y+row,0
            seen[sig]=x,y
            placed.append((x,y,w,h,rgba))
            x+=w;row=max(row,h)
        px,py=seen[sig]
        tex[name]=dict(path=path,x=px,y=py,w=w,h=h,mip=mip,sha256=digest)
    height=y+row
    check(0<height<=2048,'sheet allocation '+str(height))
    pixels=bytearray(width*height*4)
    for x,y,w,h,rgba in placed:
        for i in range(h):
            at=(x+(y+i)*width)*4
            pixels[at:at+w*4]=rgba[i*w*4:(i+1)*w*4]
    return width,height,tex,pixels

def build(h,*,select=skills,game=None):
    ar,data,_,_,errors=allsystems(h,game)
    check(not errors,'unparsed particle blocks '+str(errors[:2]))
    selected=select(h,data)
    origins={k:next(n for n,v in data.items() if profiles(v)==particles) for k,particles in selected.items()}
    return pack_systems(h,ar,selected,origins)


def pack_systems(h,ar,selected,origins):
    systems={};textures={};meshes={};source_names={}
    def tex(path):
        path=path.lower()
        name=tile(path)
        if name in textures and textures[name]!=path:name+='_'+str(path_id(path))
        textures[name]=path
        return name
    for k,particles in sorted(selected.items()):
        out={}
        source_names[k]=origins[k]
        for j,p in enumerate(particles):
            if not p:continue
            p=dict(p)
            p.setdefault('emitterName','Child'+str(j))
            if '{a03664c8}' in p:
                p['{a03664c8}'].setdefault('{64fe08ec}',[])
            p.setdefault('texture','')
            e=emitter(p)
            if not p['texture']:
                e['tex']=None
            else:e['tex']=tex(p['texture'])
            if 'lookup'in e:e['lookup']=tex(p['particleColorTexture'])
            if 'mult'in e:e['mult']=tex(p['textureMult']['textureMult'])
            if 'erosion'in e:e['erosion']=tex(p['alphaErosionDefinition']['erosionMapName'])
            if 'mesh'in e and e['mesh'] not in meshes:
                desc=p['primitive']['mMesh']
                path=(desc.get('mSimpleMeshName')or desc['{8c41a32e}']).lower()
                m=scb_mesh(ar.read(path)) if path.endswith('.scb') else articulated(ar,desc)
                meshes[e['mesh']]=dict(path=path,**m)
            e['index']=j
            e['unculled']=bool(p.get('disableBackfaceCull',False))
            e['local']=bool(p.get('isLocalOrientation',True))
            if e['name'] in out:e['name']+='#'+str(j)
            out[e['name']]=e
        systems[k]=out
    width,height,sheet,rgba=atlas(ar,textures)
    label='roster-'+h.lower()
    meta=dict(version=1,hero=label,width=width,height=height,textures=sheet,
              systems=systems,meshes=meshes,sourceNames=source_names)
    encoded=json.dumps(meta,allow_nan=False,separators=(',',':')).encode()
    packed=gzip.compress(struct.pack('<I',len(encoded))+encoded+rgba,compresslevel=7,mtime=0)
    result=("// Client skin0. Rebuild with client/tests/pack_roster_effects.py.\n"
            "globalThis.RiftSpellPacks??=Object.create(null);\n"
            "RiftSpellPacks['"+label+"']='"+base64.b64encode(packed).decode()+"';\n")
    print(h,len(systems),'systems',sum(len(d) for d in systems.values()),'emitters',len(textures),'textures',
          len(meshes),'meshes',width,height,len(result),'bytes',flush=True)
    return OUTPUT/(label+'.js'),result.encode()


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game',type=Path,default=GAME)
    parser.add_argument('--check',action='store_true')
    parser.add_argument('hero',nargs='*')
    args=parser.parse_args()
    GAME=args.game
    names()
    for hero in args.hero or heroes:
        check(hero in heroes,'unexpected hero')
        path,content=build(hero)
        if args.check:check(path.read_bytes()==content,'stale '+path.name)
        else:path.write_bytes(content)
