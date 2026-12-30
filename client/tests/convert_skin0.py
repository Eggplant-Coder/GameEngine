"""Portable skin0 GLB conversion for local Client replacement and preview rigs.

Same inputs and scaling convention as Practice's convert-roster-base.mjs.
Only reads the selected local champion archives. No install, game process
or network connection. Requires the existing workspace .cuda environment.
"""
import argparse
import base64
from collections import defaultdict
import gzip
import io
import json
from pathlib import Path
import re
import struct

import numpy as np
from pack_spell_effects import (Archive, CLIENT, GAME, REFERENCE, Image, TexConverter,
                                binfile, check, load_names, path_id, sha)

ROOT = CLIENT / "assets/skin0"
HEROES = ("Darius", "Ezreal", "Morgana", "Vi")
# Local graph nodes (names in braces are exact graph keys, not filenames).
# Use the ordinary attack / locomotion branches. Directional casts face
# their selected direction in the Client, so choose their zero-degree clip.
CHOICES = {
    "Darius": dict(idle1="Idle1", run="Run", attack1="Attack1", attack2="Attack2",
                   spell1="Spell1", spell2="Spell2", spell3="Spell3", spell4="Spell4",
                   spell1_windup="Spell1Windup_Base", spell2_run="Spell2_Run", spell2_idle="Spell2_Idle"),
    # The particle event on Spell2 is Vi_Base_E_Cas, not Denting Blows.
    "Vi": dict(idle1="Idle1_Base", run="{86e0eed3}", attack1="Attack1", attack2="Attack2",
               spell1="Spell1", charge="Spell1_Run", spell3="Spell2", attack3="Attack3",
               spell4="Spell4", r_run="{c072c49d}", r_land="{ca5cde0d}"),
    "Ezreal": dict(idle1="{862df511}", run="{ea90ebd8}", attack1="{bf12379f}", attack2="{ef193ef4}",
                   spell1="Spell1", spell2="Spell2", spell3="Spell3_0", spell4="Spell4"),
    "Morgana": dict(idle1="Idle1", run="{03d87d39}", attack1="Attack1", attack2="Attack2",
                    spell1="Spell1_0", spell2="Spell2", spell3="Spell3", spell4="Spell4")
}


def names():
    load_names(REFERENCE)
    for n in ('initialSubmeshToHide', 'materialOverride', 'Material', 'submesh', 'mClipName',
              'mClipNameList', 'mAnimationFilePath', 'mCascadeBlendValue'):
        binfile.hashfile_binfields.hashes[binfile.compute_binhash(n)] = n
    states = ['Idle1_Base','Spell1_Run','Spell2_Run','Spell2_Idle','Spell1_0','Spell3_0','Attack3']
    states.append('Spell1Windup_Base')
    for n in states:
        binfile.hashfile_binhashes.hashes[binfile.compute_binhash(n)] = n


def read_asset(ar, key):
    ident = int(key[1:-1],16) if key.startswith('{') else path_id(key)
    with ar.file.open('rb') as stream:
        return ar.wad.read_file_data(stream, ar.files[ident])


def records(blob):
    # Inspect individual PROP entries. This isolates mesh properties from
    # version-specific material techniques elsewhere in the same file.
    stream = io.BytesIO(blob)
    check(stream.read(4)==b'PROP','invalid character property file')
    reader = binfile.BinReader(stream)
    _,linked,types = reader.read_binfile_header()
    for kind in types:
        start = stream.tell()
        length,label = struct.unpack_from('<II',blob,start)
        end = start+4+length
        check(end <= len(blob), 'invalid record extent')
        yield label,kind,blob[start:end],reader
        stream.seek(end)


def skin_info(blob):
    for _,kind,_,reader in records(blob):
        if kind==binfile.compute_binhash('SkinCharacterDataProperties'):
            data=reader.read_binfile_entry(kind).to_serializable()
            return data['skinMeshProperties']
    raise ValueError('skin0 mesh not found')


def diffuse(skin,blob,material):
    for item in skin.get('materialOverride',[]):
        if item.get('submesh','').lower()!=material.lower():
            continue
        if 'texture' in item:
            return item['texture']
        for label,_,chunk,_ in records(blob):
            if int(item['Material'].strip('{}'),16)==label:
                # Modern material sampler: label, texturePath field and u64.
                pos=chunk.index(b'Diffuse_Texture')+len(b'Diffuse_Texture')
                return '{%016x}'%struct.unpack_from('<Q',chunk,pos+5)[0]
        raise ValueError('unresolved material '+material)
    return skin['texture']


def clips_from(blob):
    data=binfile.BinFile(io.BytesIO(blob)).to_serializable()
    return next(v['mClipDataMap'] for v in data.values() if isinstance(v,dict) and 'mClipDataMap' in v)


def normalize(q):
    length=np.linalg.norm(q,axis=-1,keepdims=True)
    check(np.all(length>1e-8),'degenerate rotation')
    return q/length


def quat48(a):
    # ANM v5 and compressed v1 store the three smaller components in 48 bits.
    a=a.astype(np.uint64)
    bits=a[:,0] | (a[:,1]<<16) | (a[:,2]<<32)
    omit=(bits>>45)&3
    small=np.stack([(bits>>i)&32767 for i in (30,15,0)],axis=1)
    small=(small.astype(float)/32767-.5)*np.sqrt(2.)
    out=np.empty((len(a),4))
    is_large=np.arange(4)[None,:]==omit[:,None]
    out[~is_large]=small.ravel()
    out[is_large]=np.sqrt(np.maximum(0.,1.-np.sum(small*small,axis=1)))
    return normalize(out)


def continuous(q):
    result=normalize(q)
    signs=np.where(np.sum(result[:-1]*result[1:],axis=1)<0,-1.,1.)
    result[1:]*=np.cumprod(signs)[:,None]
    return result


def spline(t,keys,values,is_rotation):
    # Four point interpolation with time-weighted slopes. Duplicated border
    # keys define the clamped end points. Do not interpolate a quaternion
    # across the sign boundary.
    keys,first=np.unique(keys,return_index=True)
    y=values[first]
    if is_rotation:
        y=continuous(y)
    if len(keys)<2:
        return np.broadcast_to(y[0],(len(t),y.shape[1])).copy()
    i=(np.searchsorted(keys,t,side='right')-1).clip(0,len(keys)-2)
    a=np.maximum(0,i-1)
    d=np.minimum(len(keys)-1,i+2)
    s=(keys[i+1]-keys[i])[:,None]
    z=np.clip((t[:,None]-keys[i,None])/s,0,1)
    m1=(y[i+1]-y[a])*s/(keys[i+1]-keys[a])[:,None]
    m2=(y[d]-y[i])*s/(keys[d]-keys[i])[:,None]
    v=y[i]+(3-2*z)*z*z*(y[i+1]-y[i])+z*(1-z)*((1-z)*m1-z*m2)
    return normalize(v) if is_rotation else v


def distinct_joint(label, occurrences):
    """Retain both sides of a legacy rig when joint labels repeat."""
    serial=occurrences[label]
    occurrences[label]+=1
    return label if serial==0 else (label,serial)


def animation(b,legacy_joints=None):
    fmt,version=struct.unpack_from('<8sI',b)
    if (fmt,version)==(b'r3d2anmd',3):
        # Legacy records are named, joint-major frames, with no extent or
        # scale in the header. Validate the bone order against the source SKL.
        bones,count,fps=struct.unpack_from('<III',b,16)
        stride=36+count*28
        check(legacy_joints and len(legacy_joints)==bones and count>0 and fps>0 and
              len(b)==28+bones*stride,'legacy ANM layout')
        tracks={}
        for j,(token,joint) in enumerate(legacy_joints):
            at=28+j*stride
            name=b[at:at+32].split(b'\0',1)[0].decode('ascii')
            check(joint==name,'legacy ANM bone order '+name)
            values=np.frombuffer(b,'<f4',count*7,at+36).reshape(count,7).astype(float)
            tracks[token,'rotation']=continuous(values[:,:4])
            tracks[token,'translation']=values[:,4:]
        return np.arange(count,dtype=float)/fps,tracks
    check(struct.unpack_from('<I',b,12)[0]==len(b)-12,'ANM extent')
    tracks={}
    if (fmt,version)==(b'r3d2canm',1):
        bones,count,_,duration,fps=struct.unpack_from('<IIIff',b,24)
        fo,jo,ho=[12+x for x in struct.unpack_from('<III',b,116)]
        check(fo+count*10==jo and ho+bones*4==len(b),'invalid compressed ANM layout')
        names=np.frombuffer(b,'<u4',bones,ho)
        keys=np.frombuffer(b,'<u2',count*5,fo).reshape((-1,5))
        mins=np.frombuffer(b,'<f4',12,68).reshape((2,2,3)).astype(float)
        t=np.arange(round(duration*fps)+1,dtype=float)/fps
        t[-1]=duration
        groups=defaultdict(list)
        for j,code in enumerate(keys[:,1]):
            groups[int(code)].append(j)
        for code,ids in groups.items():
            prop=code>>14
            joint=code&16383
            check(joint<bones and prop<3,'invalid key')
            k=keys[ids]
            if prop==0:
                v=quat48(k[:,2:])
            else:
                lo,hi=mins[prop-1]
                v=lo+(hi-lo)*k[:,2:]/65535.
            tracks[int(names[joint]),('rotation','translation','scale')[prop]]=spline(
                t,k[:,0].astype(float)*(duration/65535),v,prop==0)
    else:
        check(fmt==b'r3d2anmd' and version in (4,5),'unsupported ANM version')
        bones,count,step=struct.unpack_from('<IIf',b,28)
        ho,_,_,vo,qo,fo= [12+x for x in struct.unpack_from('<6i',b,40)]
        vec=np.frombuffer(b,'<f4',(qo-vo)//4,vo).reshape((-1,3)).astype(float)
        if version==4:
            ids=np.frombuffer(b,'<u2',offset=fo).reshape(count,bones,6)
            names=ids[0,:,0].astype(np.uint32)|(ids[0,:,1].astype(np.uint32)<<16)
            check(np.all(ids[:,:,:2]==ids[0,:,:2]),'inconsistent frame order')
            ids=ids[:,:,2:5]
            rot=np.frombuffer(b,'<f4',(fo-qo)//4,qo).reshape((-1,4)).astype(float)
        else:
            names=np.frombuffer(b,'<u4',bones,ho)
            ids=np.frombuffer(b,'<u2',offset=fo).reshape(count,bones,3)
            rot=quat48(np.frombuffer(b,'<u2',3*((ho-qo)//6),qo).reshape((-1,3)))
        t=np.arange(count)*step
        seen=defaultdict(int)
        for j,n in enumerate(names):
            token=distinct_joint(int(n),seen)
            tracks[token,'translation']=vec[ids[:,j,0]]
            tracks[token,'scale']=vec[ids[:,j,1]]
            tracks[token,'rotation']=continuous(rot[ids[:,j,2]])
    return t,tracks


def matrix(p,q,s):
    x,y,z,w=normalize(np.array(q))
    v=np.eye(4)
    v[:3,:3]=np.array([[1-2*(y*y+z*z),2*(x*y-w*z),2*(x*z+w*y)],
                       [2*(x*y+w*z),1-2*(x*x+z*z),2*(y*z-w*x)],
                       [2*(x*z-w*y),2*(y*z+w*x),1-2*(x*x+y*y)]])*s
    v[:3,3]=p
    return v


def skeleton(b,unit,*,position_tolerance=.01):
    length,magic,version,_,count,ni,off,_,it=struct.unpack_from('<IIIHH4I',b)
    check(magic==0x22fd4fc3 and version==0 and length==len(b),'unsupported SKL')
    influences=np.frombuffer(b,'<u2',ni,it)
    nodes=[];ids={};parents=[];world=[];inverses=[];seen=defaultdict(int)
    for i in range(count):
        at=off+100*i
        _,idx,parent,_,label=struct.unpack_from('<HHhHI',b,at)
        check(idx==i and -1<=parent<i,'joint order')
        ptr=at+96+struct.unpack_from('<i',b,at+96)[0]
        name=b[ptr:b.index(0,ptr)].decode()
        params=np.frombuffer(b,'<f4',20,at+16).astype(float)
        p,s,q=params[:3]*unit,params[3:6],normalize(params[6:10])
        local=matrix(p,q,s)
        full=local if parent<0 else world[parent]@local
        world.append(full)
        inv=matrix(params[10:13]*unit,params[16:20],params[13:16])
        # Native inverse records are independently rounded. Check for a
        # wrong hierarchy, then invert the actual exported transform.
        # Keep the rotation/scale check independent of skin size. Positional
        # rounding also scales with the rig (e.g. the Elder wings at 1.75).
        error=np.abs(inv@full-np.eye(4))
        check(error[:3,:3].max()<.01 and error[:3,3].max()<max(position_tolerance,unit),
              'inconsistent bind matrix '+name)
        inverses.append(np.linalg.inv(full).T.reshape(-1))
        nodes.append(dict(name=name,translation=list(p),scale=list(s),rotation=list(q)))
        ids[distinct_joint(label,seen)]=i;parents.append(parent)
        if parent>=0:
            nodes[parent].setdefault('children',[]).append(i+1)
    check(len(ids)==count and int(influences.max())<count,'invalid joint table')
    return nodes,ids,parents,np.array(inverses),influences

def clean(v):
    return json.dumps(v,separators=(',',':'),allow_nan=False).encode('utf8')


class GLB:
    def __init__(self,hero,ar):
        self.ar=ar
        base=f'data/characters/{hero}/'
        self.skin=ar.read(base+'skins/skin0.bin')
        self.source=skin_info(self.skin)
        self.graph=clips_from(ar.read(base+'animations/skin0.bin'))
        self.hero=hero
        # These rigs face +Z here, but their source right hands are on +X.
        # Convert the whole rig once so the axe stays in the same hand
        # when blending into and out of a swing.
        self.reflect_x=hero in ('Darius','Nasus','Amumu','Kassadin','Blitzcrank','Veigar')
        self.unit=.01*self.source.get('skinScale',1)
        self.data=bytearray()
        self.keys={}
        self.tex={}
        self.info={'hero':hero,'scale':self.unit,'sources':{},'clips':{},'parts':{}}
        if self.reflect_x:self.info['basis']=['-X','Y','Z']
        self.g=dict(asset={'generator':'Local Client skin0 transport','version':'2.0'},
                    scene=0,scenes=[dict(name='SkinnedMesh',nodes=[0])],
                    nodes=[dict(name='skinned_mesh',mesh=0,skin=0)],skins=[],
                    meshes=[dict(primitives=[])],materials=[],images=[],textures=[],
                    extensionsUsed=['KHR_materials_unlit'],animations=[],buffers=[{}],
                    bufferViews=[],accessors=[])

    def source_data(self,path):
        b=read_asset(self.ar,path)
        self.info['sources'][path]=dict(bytes=len(b),sha256=sha(b))
        return b

    def view(self,raw):
        self.data.extend(bytes(-len(self.data)%4))
        i=len(self.g['bufferViews'])
        self.g['bufferViews'].append(dict(buffer=0,byteOffset=len(self.data),byteLength=len(raw)))
        self.data.extend(raw)
        return i

    def accessor(self,kind,values,fmt='<f4',bounds=False):
        v=np.ascontiguousarray(values,dtype=fmt)
        check(np.isfinite(v).all(),'invalid numeric attribute')
        raw=v.tobytes()
        k=(kind,fmt,sha(raw),bounds)
        if k in self.keys:
            return self.keys[k]
        component={'<f4':5126,'<u2':5123,'u1':5121}[fmt]
        entry=dict(type=kind,componentType=component,bufferView=self.view(raw),count=len(v))
        if bounds:
            flat=v.reshape((len(v),-1))
            entry.update(min=flat.min(0).tolist(),max=flat.max(0).tolist())
        i=len(self.g['accessors'])
        self.g['accessors'].append(entry)
        self.keys[k]=i
        return i

    def texture(self,ref):
        if ref in self.tex:return self.tex[ref]
        b=self.source_data(ref)
        out=io.BytesIO()
        with Image.open(io.BytesIO(TexConverter.tex_to_dds(b))) as im:
            im.convert('RGBA').save(out,format='PNG',compress_level=7)
        i=len(self.g['textures'])
        self.g['images'].append(dict(bufferView=self.view(out.getvalue()),mimeType='image/png'))
        self.g['textures'].append(dict(source=i))
        self.tex[ref]=i
        return i

    def geometry(self):
        b=self.source_data(self.source['simpleSkin'])
        magic,version,minor,parts=struct.unpack_from('<IHHI',b)
        check((magic,minor)==(0x112233,1) and version in (2,4),'unsupported SKN')
        off=12+parts*80
        if version==2:
            ni,n=struct.unpack_from('<II',b,off)
            stride,layout,first_index=52,0,off+8
        else:
            _,ni,n,stride,layout=struct.unpack_from('<5I',b,off)
            first_index=off+60
        check((stride,layout) in ((52,0),(56,1),(72,2)),'unexpected vertex layout')
        start=first_index+ni*2
        check(len(b)-start-n*stride in (0,12),'SKN extent')
        def data(at,size,dtype='<f4'):
            return np.ndarray((n,size),dtype=dtype,buffer=b,offset=start+at,
                              strides=(stride,np.dtype(dtype).itemsize)).copy()
        pos=data(0,3)*self.unit
        weights=data(16,4)
        joints=data(12,4,'u1')
        check(np.all(np.abs(weights.sum(1)-1)<.01) and np.min(weights)>=0,'skin weights')
        weights/=weights.sum(1,keepdims=True)
        joints[weights==0]=0
        check(joints.max()<len(self.influences),'influence index')
        joints=self.influences[joints]
        joints[weights==0]=0
        normals=data(32,3)
        norms=np.linalg.norm(normals,axis=1)
        normals[norms==0]=[0,1,0]
        normals/=np.linalg.norm(normals,axis=1,keepdims=True)
        if self.reflect_x:
            pos[:,0]*=-1
            normals[:,0]*=-1
        uv=data(44,2)
        hide=self.source.get('initialSubmeshToHide','').split()
        for i in range(parts):
            o=12+i*80
            name=b[o:o+64].split(b'\0')[0].decode()
            base,count,first,length=struct.unpack_from('<4I',b,o+64)
            index=np.frombuffer(b,'<u2',length,first_index+first*2)
            if self.reflect_x:
                index=index.reshape(-1,3)[:,[0,2,1]].reshape(-1)
            check(index.min()>=base and index.max()<base+count and length%3==0,'part index')
            tex=diffuse(self.source,self.skin,name)
            image=self.texture(tex)
            props=dict(baseColorTexture=dict(index=image),metallicFactor=0,roughnessFactor=1)
            self.g['materials'].append(dict(name=name,pbrMetallicRoughness=props,doubleSided=True,
                extensions={'KHR_materials_unlit':{}},extras=dict(sourceSubmesh=name,defaultHidden=name in hide)))
            self.info['parts'][name]=dict(texture=tex,hidden=name in hide,triangles=length//3)
            section=slice(base,base+count)
            attributes=dict(POSITION=self.accessor('VEC3',pos[section],bounds=True),
                            NORMAL=self.accessor('VEC3',normals[section]),
                            WEIGHTS_0=self.accessor('VEC4',weights[section]),
                            JOINTS_0=self.accessor('VEC4',joints[section],'<u2'),
                            TEXCOORD_0=self.accessor('VEC2',uv[section]))
            self.g['meshes'][0]['primitives'].append(dict(attributes=attributes,material=i,
                indices=self.accessor('SCALAR',index-base,'<u2')))

    def read_animation(self,label):
        record=self.graph[label]
        ref=record['mAnimationResourceData']['mAnimationFilePath']
        raw=self.source_data(ref)
        t,tracks=animation(raw,self.legacy_joints)
        return ref,raw,t,tracks

    def check_joints(self,name,bound):
        check(len(bound)>.7*len(self.ids),'insufficient joint coverage '+name)

    def animate(self,name,label):
        ref,raw,t,tracks=self.read_animation(label)
        clip=dict(name=name,channels=[],samplers=[])
        bound=set()
        for (h,path),value in tracks.items():
            if h not in self.ids:continue
            j=self.ids[h]
            bound.add(j)
            if path=='translation':value=value*self.unit
            if self.reflect_x:
                if path=='translation':value=value*[-1,1,1]
                if path=='rotation':value=value*[1,-1,-1,1]
            # Constant channels remain explicit when different from rest.
            # Remove interiors of constant runs, retaining both boundaries.
            value=value.astype('<f4')
            if np.allclose(value,value[0],atol=1e-6,rtol=0):
                if np.allclose(self.g['nodes'][j+1][path],value[0],atol=1e-6,rtol=0):continue
                keep=[0]
            else:
                changes=np.any(np.diff(value,axis=0)!=0,axis=1)
                keep=np.r_[True,changes[:-1]|changes[1:],True]
            src=self.accessor('SCALAR',t[keep],bounds=True)
            dst=self.accessor('VEC4' if path=='rotation' else 'VEC3',value[keep])
            clip['channels'].append(dict(sampler=len(clip['samplers']),target=dict(node=j+1,path=path)))
            clip['samplers'].append(dict(input=src,output=dst,interpolation='LINEAR'))
        self.check_joints(name,bound)
        check(clip['channels'],'empty animation '+name)
        self.g['animations'].append(clip)
        self.info['clips'][name]=dict(source=ref,key=label,duration=float(t[-1]),frames=len(t),
            animatedJoints=len(bound),format=raw[:8].decode()+str(raw[8]))

    def convert(self,choices=None,avatar=None):
        raw=self.source_data(self.source['skeleton'])
        nodes,self.ids,parents,inv,self.influences=skeleton(raw,self.unit)
        self.legacy_joints=[(token,nodes[j]['name']) for token,j in self.ids.items()]
        for token,j in self.ids.items():
            if isinstance(token,tuple):
                nodes[j]['name']+='_'+str(token[1]+1)
        if self.reflect_x:
            # S M S for every joint and inverse bind, S = diag(-1,1,1,1).
            # Keep quaternion time and scale intact. UVs follow the mesh.
            for node in nodes:
                node['translation'][0]*=-1
                node['rotation'][1]*=-1
                node['rotation'][2]*=-1
            inv=inv*np.outer([-1,1,1,1],[-1,1,1,1]).reshape(16)
        self.info['joints']=len(nodes)
        self.g['nodes'].extend(nodes)
        self.g['nodes'][0]['children']=[j+1 for j,p in enumerate(parents) if p<0]
        links=[child for i,node in enumerate(self.g['nodes']) for child in node.get('children',[]) if child>i]
        check(sorted(links)==list(range(1,len(nodes)+1)),'invalid GLB joint tree')
        self.g['skins'].append(dict(joints=list(range(1,len(nodes)+1)),
                                     inverseBindMatrices=self.accessor('MAT4',inv)))
        self.geometry()
        if avatar is not None:
            # A second diffuse on the same skin. Keep a single set of joints,
            # vertex buffers and animation tracks, including in exported GLBs.
            check(len(self.g['materials'])==1,'avatar requires a single base material')
            extension='KHR_materials_variants'
            self.g['extensionsUsed'].append(extension)
            self.g['extensions']={extension:dict(variants=[dict(name='R_Avatar')])}
            self.g['meshes'][0]['primitives'][0]['extensions']={
                extension:dict(mappings=[dict(material=1,variants=[0])])}
            self.g['materials'].append(dict(name='R_Avatar',doubleSided=True,
                extensions={'KHR_materials_unlit':{}},pbrMetallicRoughness=dict(
                    baseColorTexture=dict(index=self.texture(avatar)),metallicFactor=0,roughnessFactor=1)))
            self.info['avatar']=avatar
        if choices is None:
            choices={**CHOICES[self.hero],'death':'Death','recall_loop':'Recall'}
        for name,label in choices.items():
            self.animate(name,label)
        self.g['buffers'][0]['byteLength']=len(self.data)
        info=clean(self.g)
        info+=b' '*(-len(info)%4)
        self.data.extend(bytes(-len(self.data)%4))
        glb=struct.pack('<4sIII4s',b'glTF',2,28+len(self.data)+len(info),len(info),b'JSON')
        glb+=info+struct.pack('<I4s',len(self.data),b'BIN\0')+self.data
        self.info.update(bytes=len(glb),sha256=sha(glb))
        return glb


def build(hero,*,choices=None,game=None,root=ROOT,avatar=None):
    converter=GLB(hero,Archive(game or GAME,hero))
    glb=converter.convert(choices,avatar)
    stem=hero.lower()+'-base'
    js=('RiftModels.receive("'+stem+'","').encode()+base64.b64encode(gzip.compress(glb,7,mtime=0))+b'");\n'
    print(hero,converter.info['joints'],'joints,',len(converter.info['clips']),'clips,',len(glb),'GLB bytes,',len(js),'transport bytes')
    return {root/(stem+'.glb'):glb,root/(stem+'.json'):json.dumps(converter.info,indent=2).encode()+b'\n',
            root/'models'/(stem+'.js'):js}


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check',action='store_true')
    parser.add_argument('--game',type=Path,default=GAME)
    args=parser.parse_args()
    GAME=args.game
    names()
    artifacts={}
    for hero in HEROES:artifacts.update(build(hero))
    manifest={k.stem:dict(bytes=len(v),sha256=sha(v)) for k,v in artifacts.items()if k.suffix=='.glb'}
    artifacts[ROOT/'manifest.js']=b'globalThis.RiftSkin0Models='+clean(manifest)+b';\n'
    for path,b in artifacts.items():
        if args.check:check(path.read_bytes()==b,'stale '+path.name)
        elif not path.is_file() or path.read_bytes()!=b:
            path.parent.mkdir(parents=True,exist_ok=True)
            path.write_bytes(b)
