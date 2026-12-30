"""Build ordinary attack audio from local champion banks, one named event per phase."""
import argparse
import io
import json
from pathlib import Path
import struct
from tempfile import TemporaryDirectory
import wave

import numpy as np

from build_rift_world import bank, event_key, save
from build_last_hit import decode, RATE
from convert_skin0 import names, records
from pack_spell_effects import Archive, CLIENT, GAME, binfile, check, sha

OUT = CLIENT/'assets/audio/attacks'
HEROES = ['Ashe','Garen','MasterYi','Ahri','Leona','Ezreal','Darius','Vi','Lux','Morgana',
          'Nasus','Amumu','Kassadin','Blitzcrank','Veigar']
MATERIALS = ('Flesh','Metal','Stone','Wood')
# Existing packs already contain native hits for these four skins. Only
# reuse a file if it belongs to the actual selected event and switch value.
CACHED = {
    'Ahri':['ahri-attack/547941247.wav','ahri-attack/429489127.wav'],
    'Garen':['garen-aa-63889480.wav','garen-aa-206316614.wav'],
    'MasterYi':['masteryi-aa-16380216.wav','masteryi-aa-112126905.wav'],
    'Leona':['leona-aa-162063785.wav']
}


def skin_bank(ar,hero):
    raw = ar.read(f'data/characters/{hero}/skins/skin0.bin')
    for _,kind,_,reader in records(raw):
        if kind != binfile.compute_binhash('SkinCharacterDataProperties'):continue
        data = reader.read_binfile_entry(kind).to_serializable()
        tag = hero+'_Base_SFX'
        unit, = (u for u in data['skinAudioProperties']['bankUnits'] if u['name']==tag)
        paths = tuple(next(s for s in unit['bankPath'] if s.endswith('_'+role+'.bnk'))
                      for role in ('events','audio'))
        check(data['armorMaterial'] in MATERIALS,hero+' missing base material')
        return unit,bank(ar,tag,paths),data['armorMaterial']
    raise ValueError(hero+' missing base SFX bank')


def groups(table,media,event):
    kind,data = table[event_key(event)]
    check(kind==4 and len(data)==1+4*data[0],'invalid event '+event)
    result = {}
    def pool(key,node):
        kind,record = table[node]
        check(kind==5 and key not in result,event+' expected one random container')
        children = []
        for child,(k,obj) in table.items():
            if k!=2 or len(obj)<27 or struct.unpack_from('<I',obj,23)[0]!=node:continue
            check(struct.pack('<I',child) in record,'missing child link')
            mid, = struct.unpack_from('<I',obj,5)
            check(mid in media and media[mid][:4]==b'RIFF','missing embedded SFX')
            children.append(mid)
        check(len(children)>=2,event+' empty container')
        result[key]=children
    for action, in struct.iter_unpack('<I',data[1:]):
        k,a=table[action]
        if k!=3 or a[1]!=4:continue
        target,=struct.unpack_from('<I',a,2)
        typ,b=table[target]
        if typ!=6:
            pool('Default',target)
            continue
        # A Wwise switch maps each material to its own random container.
        # Do not flatten the four branches into a common variation pool.
        check(struct.pack('<II',1559186049,event_key('Flesh')) in b,event+' unexpected hit switch')
        for mat in MATERIALS:
            branch=struct.pack('<II',event_key(mat),1)
            check(b.count(branch)==1,event+' missing '+mat)
            node,=struct.unpack_from('<I',b,b.index(branch)+len(branch))
            pool(mat,node)
    check(result,event+' unbound')
    return result


def render(samples):
    # Preserve timbre, sample rate, pitch and the original time envelope.
    # Per-sample gain uses the louder 20 ms blocks to balance long tails.
    check(len(samples)>RATE*.045 and len(samples)<RATE*7,'unexpected length')
    width=RATE//50
    levels=np.sqrt(np.mean(samples[:len(samples)//width*width].reshape(-1,width)**2,axis=1))
    peak=np.max(abs(samples))
    check(peak>.0001,'silent source')
    gain=min(.84/peak,.21/max(.001,np.percentile(levels,94)))
    data=np.rint(samples*gain*32767).astype('<i2')
    out=io.BytesIO()
    with wave.open(out,'wb') as w:
        w.setparams((1,2,RATE,len(data),'NONE','NONE'))
        w.writeframes(data.tobytes())
    return out.getvalue()


def build(game,tool):
    names()
    binfile.hashfile_binfields.hashes[binfile.compute_binhash('armorMaterial')]='armorMaterial'
    registry={};profiles={}
    with TemporaryDirectory(prefix='client-attacks-') as work:
        for hero in HEROES:
            ar=Archive(game,hero)
            unit,(table,media),armor=skin_bank(ar,hero)
            slug=hero.lower()
            row=profiles[hero]={'armor':armor}
            prefix='Play_sfx_'+hero+'_'+hero+'BasicAttack_'
            eventset=unit['events']
            launch=prefix+'OnMissileLaunch'
            phases={'release':launch if launch in eventset else prefix+'OnCast','impact':prefix+'OnHit'}
            for phase,event in phases.items():
                check(event in eventset,hero+' missing declared '+event)
                pools=groups(table,media,event)
                for mat,options in pools.items():
                    slot=phase if mat in ('Flesh','Default') else mat
                    paths=row[slot]=[]
                    if phase=='impact' and slot=='impact':
                        for path in CACHED.get(hero,[]):
                            mid=int(Path(path).stem.split('-')[-1])
                            if mid not in options:continue
                            raw=(CLIENT/'assets/audio'/path).read_bytes()
                            paths.append(path)
                            registry[path]=dict(event=event,material=mat,bank=unit['name'],media=mid,
                                                original=sha(media[mid]),sha256=sha(raw))
                            options.remove(mid)
                    target_count=2 if slot in ('release','impact') else 1
                    for mid in options[:target_count-len(paths)]:
                        name=f'{slug}-{slot.lower()}-{len(paths)+1}.wav'
                        raw=render(decode(media[mid],tool,Path(work)))
                        path='attacks/'+name
                        paths.append(path)
                        registry[path]=dict(event=event,material=mat,bank=unit['name'],media=mid,
                                            original=sha(media[mid]),sha256=sha(raw))
                        yield OUT/name,raw
                    check(len(paths)==target_count,event+' no samples')
            print(hero,armor,phases['release'].split('_')[-1],list(row)[2:],flush=True)
    yield OUT/'sources.json',(json.dumps(registry,indent=1)+'\n').encode()
    yield OUT/'manifest.js',('globalThis.RiftAttackSounds='+json.dumps(profiles,indent=1)+';\n').encode()


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--game',type=Path,default=GAME)
    parser.add_argument('--vgmstream',type=Path,required=True)
    parser.add_argument('--check',action='store_true')
    args=parser.parse_args()
    save(build(args.game,args.vgmstream.resolve()),args.check)
