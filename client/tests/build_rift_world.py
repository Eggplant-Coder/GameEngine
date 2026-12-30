"""Rebuild the river rigs and world SFX from the supplied local Map11/Common WADs.
No HTTP client, archive modifications, live client process or audio playback.
"""
import argparse
import base64
import gzip
import io
import json
from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory
import wave
import numpy as np

from convert_skin0 import GLB, names
from pack_spell_effects import Archive, CLIENT, GAME, Wad, check, path_id, sha

OUT=CLIENT/'assets/objectives'
AUDIO=CLIENT/'assets/audio/world'
# The three classic dragons share a mesh file but have different skin textures.
SPECIES={
    'Infernal':'Fire','Mountain':'Earth','Cloud':'Air','Ocean':'Water',
    'Hextech':'Hextech','Chemtech':'Chemtech','Elder':'Elder'
}
VOID_RIGS={
    'Grub':('SRU_Horde','sru-voidgrub-base',dict(
        idle1='{005d064b}',hover='{64ae7bbd}',run='Run',spawn='{b7f6bcfc}',
        attack1='{bf12379f}',attack2='{cb16c7b1}',attack3='{cb09fbbe}',attack4='{ef193ef4}',
        death='{43224a34}',death2='{46224eed}')),
    'Voidmite':('SRU_Horde_Mini','sru-voidmite-base',dict(
        idle1='Idle1',run='{5c335521}',attack1='{bf12379f}',attack2='{ef193ef4}',
        death='{43224a34}',death2='{46224eed}'))
}


class MapArchive(Archive):
    def __init__(self,folder,name):
        self.hero=name
        self.file=folder/(name+'.wad.client')
        toc='data/final/maps/shipping/'+name.lower()+'.wad.subchunktoc'
        self.wad=Wad(self.file,{path_id(toc):toc})
        self.files={v.path_hash:v for v in self.wad.files}


class RiverRig(GLB):
    def check_joints(self,name,bound):
        if self.hero!='SRU_Horde_Mini' or name!='idle1':
            return super().check_joints(name,bound)
        # The native idle shares its body and eye tracks with a larger rig.
        # These teeth and lip tips follow their parents in the SKL bind pose.
        rest={self.g['nodes'][j+1]['name'] for j in self.ids.values() if j not in bound}
        expected={side+'_'+part for side in ('L','R') for part in
                  ('MidLip','LoLip','UpLip','Teeth1','Teeth2','Teeth3','Teeth4','Teeth5')}
        check(len(bound)==13 and rest==expected,'unexpected Voidmite idle hierarchy')
        self.info['idleBindJoints']=sorted(rest)

    def read_animation(self,label):
        ref,raw,t,tracks=super().read_animation(label)
        if label=='Attack1' and self.hero.startswith('SRU_Dragon_'):
            # Attack1 is a delta track, starting with identity rotations
            # and zero offsets. Bake it on the authored hovering wing cycle.
            base,_,clock,pose=super().read_animation('Run')
            check(len(clock)>=len(t) and np.allclose(clock[:len(t)],t),'attack sample rate')
            for key,delta in tracks.items():
                natural=pose[key][:len(t)]
                if key[1]=='rotation':
                    a,b=natural[:,:3],delta[:,:3]
                    x,y=natural[:,3:4],delta[:,3:4]
                    tracks[key]=np.hstack((a*y+b*x+np.cross(a,b),x*y-np.sum(a*b,axis=1,keepdims=True)))
                elif key[1]=='translation':tracks[key]=natural+delta
                else:tracks[key]=natural*delta
            self.info['attackLayer']=dict(base=base,additive=ref)
        return ref,raw,t,tracks


def rig_specs():
    for kind,variant in SPECIES.items():
        # The standing breathing loop is in the Idle1 selector. Idle1_Base
        # on these dragon rigs is only a reference frame, not a loop.
        name='sru-elder-dragon-base' if kind=='Elder' else 'sru-dragon-'+kind.lower()+'-base'
        yield kind,'SRU_Dragon_'+variant,name,dict(idle1='{b6a527d3}',hover='{d0859eb0}',run='Run',
              attack1='Attack1',spawn='{e4cb0f58}',death='Death')
    yield 'Herald','SRU_RiftHerald','sru-riftherald-base',dict(
        idle1='{862df511}',hover='{b24ad809}',run='Run',attack1='Attack1',attack2='Attack2',
        attack3='Attack3',spawn='{3a224d98}',death='Death')
    for kind,(character,name,clips) in VOID_RIGS.items():
        yield kind,character,name,clips


def rig_files(archive):
    names()
    index={}
    for kind,character,name,choices in rig_specs():
        g=RiverRig(character,archive)
        glb=g.convert(choices)
        check(all(a['duration']>0 for a in g.info['clips'].values()),'empty clip '+kind)
        index[kind]=dict(key=name,bytes=len(glb),sha256=sha(glb),source='objectives',clips={})
        packed=base64.b64encode(gzip.compress(glb,7,mtime=0))
        print(kind,g.info['joints'],'joints',list(g.info['parts']),len(glb),len(packed),flush=True)
        yield OUT/(name+'.glb'),glb
        yield OUT/(name+'.json'),(json.dumps(g.info,indent=2)+'\n').encode()
        yield OUT/'models'/(name+'.js'),b'RiftModels.receive("'+name.encode()+b'","'+packed+b'");\n'
    yield OUT/'manifest.js',('globalThis.RiftWildRigs='+json.dumps(index,indent=1)+';\n').encode()


# Only these non-musical named events are exported. The bank index and media
# identity are kept in the sidecar so selection can be verified on rebuild.
SFX={
    'HUD_Global':{'tower-alert':'hud_Turret_targetingwarning'},
    'ENV_Global_Buildings_SFX':{
        'tower-charge':'Env_TurretChampionBasicAttack_cast',
        'tower-launch':'Env_TurretChampionBasicAttack_missilelaunch',
        'tower-hit':'Env_TurretChampionBasicAttack_hit',
        'tower-blue-fall':'ENV_OrderTurret_break03',
        'tower-red-fall':'ENV_ChaosTurret_break03',
        'tower-shatter':'Env_Turret_shatter',
    },
    'NPC_Map11_Crab_SFX':{
        'crab-spawn':'SRU_Crab_spawn_cast','crab-flee':'SRU_Crab_Sru_CrabDash_OnCast',
        'crab-death':'SRU_Crab_death_cast'},
    'NPC_Map11_RiftHerald_SFX':{
        'herald-spawn':'SRU_RiftHerald_spawn','herald-attack':'SRU_RiftHeraldBasicAttack_OnCast',
        'herald-hit':'SRU_RiftHeraldBasicAttack_OnHit','herald-death':'SRU_RiftHerald_death'},
    'NPC_Map11_Dragons_SFX':{
        'dragon-spawn':'SRU_Dragon_spawn_cast','dragon-death':'SRU_Dragon_death_cast'}
}
for dragon,event in {
    'Infernal':'Attack_OnMissileLaunch','Cloud':'Attack_OnCast',
    'Ocean':'Attack_OnCast','Mountain':'Attack_OnMissileLaunch','Hextech':'HextechAttack_cast',
    'Chemtech':'ChemtechAttack_buffactivate','Elder':'ElderDragonAttack_OnCast'
}.items():
    SFX['NPC_Map11_Dragons_'+dragon+'_SFX']={dragon.lower()+'-attack':'SRU_Dragon_'+dragon+'_'+event}


def event_key(name):
    # Wwise ShortID for a known event name, as in Practice's audio bindings.
    h=2166136261
    for c in name.lower().encode('ascii'):
        h=((h*16777619)&0xffffffff)^c
    return h


def chunks(b):
    pos=0
    while pos<len(b):
        label,n=struct.unpack_from('<4sI',b,pos)
        check(pos+8+n<=len(b),'invalid sound bank length')
        yield label,b[pos+8:pos+8+n]
        pos+=8+n


def bank(archive,tag,paths=None):
    filename='assets/sounds/wwise2016/sfx/shared/'+tag
    event_path,audio_path=paths or (filename+'_events.bnk',filename+'_audio.bnk')
    event=dict(chunks(archive.read(event_path)))
    audio=dict(chunks(archive.read(audio_path)))
    check(struct.unpack_from('<I',event[b'BKHD'])[0]==145,'unsupported Wwise format')
    data=event[b'HIRC']
    count,=struct.unpack_from('<I',data)
    pos=4
    table={}
    for _ in range(count):
        kind,size,identity=struct.unpack_from('<BII',data,pos)
        check(identity not in table and size>=4 and pos+5+size<=len(data),'invalid hierarchy')
        table[identity]=(kind,data[pos+9:pos+5+size])
        pos+=5+size
    check(pos==len(data),'unexpected HIRC tail')
    return table,{i:audio[b'DATA'][p:p+n] for i,p,n in struct.iter_unpack('<III',audio[b'DIDX'])}


def sources(table,media,event):
    kind,data=table[event_key(event)]
    check(kind==4 and len(data)==1+4*data[0],'invalid event '+event)
    def walk(owner,depth):
        check(depth<=6,'unexpected sound nesting')
        kind,b=table[owner]
        if kind==2:
            source,=struct.unpack_from('<I',b,5)
            if source in media:yield source
        elif kind==5:
            # Random containers refer to their children and each child
            # independently refers to its direct parent. Require both links.
            for child,(child_kind,record) in table.items():
                if (child_kind in (2,5) and struct.pack('<I',child) in b and
                    struct.pack('<I',owner) in record):
                    yield from walk(child,depth+1)
    for action, in struct.iter_unpack('<I',data[1:]):
        k,b=table[action]
        if k==3 and b[1]==4:
            yield from walk(struct.unpack_from('<I',b,2)[0],0)


def sound_files(map11,common,vgmstream):
    check(vgmstream.is_file(),'provide --vgmstream path to vgmstream-cli')
    index={}
    with TemporaryDirectory(prefix='client-sfx-') as work:
        src=Path(work)/'clip.wem'
        dest=Path(work)/'clip.wav'
        for tag,events in SFX.items():
            archive=common if tag.startswith(('ENV_','HUD_')) else map11
            table,media=bank(archive,tag)
            for slug,suffix in events.items():
                event='Play_sfx_'+suffix
                matches=list(sources(table,media,event))
                check(matches,'no playable source '+event)
                # Select one event-bound variation. No pitch/level baking.
                identity=matches[0]
                original=media[identity]
                check(original[:4]==b'RIFF' and original[8:12]==b'WAVE','unsupported sound data')
                src.write_bytes(original)
                subprocess.run([str(vgmstream),'-i','-o',str(dest),str(src)],check=True,
                               stdout=subprocess.DEVNULL,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
                raw=dest.read_bytes()
                with wave.open(io.BytesIO(raw),'rb') as stream:
                    length=stream.getnframes()/stream.getframerate()
                    check(0<length<=15 and stream.getsampwidth()==2,'invalid PCM clip '+event)
                index[slug]=dict(bank=tag,event=event,media=identity,source_sha256=sha(original),
                                 seconds=round(length,4),sha256=sha(raw))
                print(slug,identity,round(length,3),'s',len(raw),'bytes',flush=True)
                yield AUDIO/(slug+'.wav'),raw
    yield AUDIO/'sources.json',(json.dumps(index,indent=2)+'\n').encode()


def save(rows,verify):
    for path,content in rows:
        if verify:check(path.read_bytes()==content,'stale '+str(path))
        elif not path.exists() or path.read_bytes()!=content:
            path.parent.mkdir(parents=True,exist_ok=True)
            path.write_bytes(content)


if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('--maps',type=Path,default=GAME.parent/'Maps/Shipping')
    p.add_argument('--vgmstream',type=Path,default=Path('vgmstream-cli.exe'))
    p.add_argument('--check',action='store_true')
    p.add_argument('--only',choices=['models','audio'])
    args=p.parse_args()
    archive=MapArchive(args.maps,'Map11')
    if args.only!='audio':save(rig_files(archive),args.check)
    if args.only!='models':save(sound_files(archive,MapArchive(args.maps,'Common'),args.vgmstream.resolve()),args.check)
