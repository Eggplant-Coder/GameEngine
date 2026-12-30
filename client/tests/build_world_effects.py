"""Extract the two Break3 tracks and the local Map11 presentation systems."""
import argparse
import base64
import gzip
import io
import json
import re
from pathlib import Path

import numpy as np

from build_rift_world import MapArchive,OUT,save
from convert_skin0 import names,records,skeleton,animation,matrix,skin_info
from pack_roster_effects import profiles,pack_systems
from pack_spell_effects import GAME,binfile,path_id,check,sha


def systems(ar,hero,index):
    blob=ar.read(f'data/characters/{hero}/skins/skin{index}.bin')
    links=binfile.BinReader(io.BytesIO(blob[4:])).read_binfile_header()[1]
    pairs={}
    for f in [None]+links:
        if f and path_id(f) not in ar.files:continue
        raw=ar.read(f) if f else blob
        if raw[:4]!=b'PROP':continue
        for _,kind,_,reader in records(raw):
            if kind!=binfile.compute_binhash('VfxSystemDefinitionData'):continue
            r=reader.read_binfile_entry(kind).to_serializable()
            if 'particleName' in r:pairs[r['particleName']]=r
    return pairs


def collapse(ar,emitter,i):
    # The map GLBs already contain the UVs, material, indices and rigid
    # Break3 groups. Only store their motion, not a second copy of the tower.
    mesh=emitter['primitive']['mMesh']
    check(mesh['mAnimationName'].lower().endswith('break3.anm'),'missing collapse')
    skin=skin_info(ar.read(f'data/characters/turret/skins/skin{i}.bin'))
    unit=.01*skin.get('skinScale',1)
    skl=ar.read(mesh['{90595a15}'])
    anm=ar.read(mesh['mAnimationName'])
    # Red tower's separately rounded inverse bind differs by up to 1.47
    # source units at its weapon. Recompute using the actual local matrices.
    nodes,ids,parents,ib,_=skeleton(skl,unit,position_tolerance=.015)
    t,tracks=animation(anm)
    labels={j:key for key,j in ids.items()}
    used={j:node['name'] for j,node in enumerate(nodes) if re.fullmatch(r'Break3_\d+',node['name'],re.I)}
    check(len(used)==(16 if i==0 else 17),'unexpected rubble pieces')
    check(np.allclose(np.diff(t),1/30,atol=.00001),'unexpected animation rate')
    poses=np.empty((len(t),len(used),3,4),dtype='<f4')
    for frame in range(len(t)):
        world=[]
        for j,node in enumerate(nodes):
            def sample(k):
                values=tracks.get((labels[j],k))
                if values is None:return node[k]
                return values[frame]*unit if k=='translation' else values[frame]
            local=matrix(sample('translation'),sample('rotation'),sample('scale'))
            world.append(local if parents[j]<0 else world[parents[j]]@local)
        for index,j in enumerate(used):
            poses[frame,index]=(world[j]@ib[j].reshape(4,4).T)[:3,:]
    check(np.isfinite(poses).all(),'non-finite rubble')
    return dict(joints=list(used.values()),rate=30,frames=len(t),source=mesh['mAnimationName'],
                sha256=sha(anm),rig=sha(skl),data=base64.b64encode(gzip.compress(poses.tobytes(),7,mtime=0)).decode())


def assets(ar):
    names()
    selected={};origins={};motion={}
    def add(key,pairs,full):
        group=profiles(pairs[full])
        # Character skins are already in the GLB layer. Bind only particle
        # textures and static particle meshes in the transparent pass.
        selected[key]=[p for p in group if p and not p.get('primitive',{}).get('mMesh',{}).get('mAnimationName')]
        origins[key]=full
    for side,faction,index in [('blue','Order',0),('red','Chaos',3)]:
        pairs=systems(ar,'Turret',index)
        burst=f'SRU_Turret_{faction}_Break3'
        motion[side]=collapse(ar,profiles(pairs[burst])[0],index)
        add(side+'_break',pairs,burst)
        prefix=f'SRU_{faction}_Turret_'
        for slot,name in [('sight','BA_LaserSight_beam'),('explode','Explode'),('hit','BA_Tar_Champ')]:
            add(side+'_'+slot,pairs,prefix+name)
        for level in range(1,5):
            add(side+'_aim'+str(level),pairs,prefix+'BA_Cas_Champ_0'+str(level))
            add(side+'_shot'+str(level),pairs,prefix+'BA_Champ_0'+str(level))
    herald=systems(ar,'SRU_RiftHerald',0)
    for tag,suffix in [('herald_eye','EyeGlow'),('herald_slam','BA_1_fistslam'),('herald_death','Death'),('herald_burst','Death_Child')]:
        add(tag,herald,'SRU_RiftHerald_Base_'+suffix)
    crab=systems(ar,'SRU_Crab',0)
    for tag,suffix in [('crab_wake','Z_FootSplashes_02'),('crab_spawn','Z_Spawn'),('crab_dash','Z_Dash'),('crab_splash','Ward_Splash')]:
        add(tag,crab,'SRU_Crab_Base_'+suffix)
    for tag,suffix in [('ally','Green'),('enemy','Red')]:
        add('shrine_'+tag,crab,'SRU_Crab_Base_Z_VisionRing_'+suffix)
    _,packed=pack_systems('World',ar,selected,origins)
    yield OUT/'world-effects.js',packed.replace(b'pack_roster_effects.py',b'build_world_effects.py')
    yield OUT/'collapse.js',('globalThis.RiftBreakTracks='+json.dumps(motion,separators=(',',':'))+';\n').encode()


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--maps',type=Path,default=GAME.parent/'Maps/Shipping')
    parser.add_argument('--check',action='store_true')
    args=parser.parse_args()
    save(assets(MapArchive(args.maps,'Map11')),args.check)
