"""Pack the supplied line, cone and circular targeting artwork for offline WebGL."""
import base64
import io
import json
from pack_spell_effects import Archive, CLIENT, GAME, Image, REFERENCE, TexConverter, Wad, binfile, load_names, path_id

# Global.wad.client TEX entries. Keep the original RGB for additive rendering.
SPRITES = {
    'range': '3e46c3c0376da039',
    'circle': 'd7b6fcc058a2bc0b',
    'cone': '2ea7f1973438645c',
    'shaft': '2f8389a9b89868cb',
    'tip': '9f78d7056cf52b08',
    'globalBase': 'a08e3d1c5f526272',
    'globalTip': '907ba073f9941a36',
}


def targeters():
    load_names(REFERENCE)
    for field in ('mScriptName mSpell mClientData mTargeterDefinitions mLineWidth castRange castRadius '
                  'castRangeDisplayOverride castConeAngle lineWidth overrideBaseRange overrideRadius '
                  'hideWithLineIndicator useGlobalLineIndicator arrowSize mPerLevelValues spellNames').split():
        binfile.hashfile_binfields.hashes[binfile.compute_binhash(field)]=field
    for kind in ('Range','Aoe','Cone','Line','Minimap'):
        name='TargeterDefinition'+kind
        binfile.hashfile_bintypes.hashes[binfile.compute_binhash(name)]=name

    def value(data):
        if isinstance(data,dict):
            data=data.get('mPerLevelValues')
        if isinstance(data,list):
            return data[0] if data else None
        return data

    out={}
    heroes='Ashe Garen MasterYi Ahri Leona Ezreal Darius Vi Lux Morgana Nasus Amumu Kassadin Blitzcrank Veigar'
    for h in heroes.split():
        archive=Archive(GAME,h)
        raw=archive.read(f'data/characters/{h}/{h}.bin')
        entries=binfile.BinFile(io.BytesIO(raw)).to_serializable()
        rows=[v for v in entries.values() if isinstance(v,dict)]
        names=next(v['spellNames'] for v in rows if 'spellNames' in v)
        spells={v['mScriptName'].lower():v['mSpell'] for v in rows if 'mSpell' in v and 'mScriptName' in v}
        for slot,path in zip('QWER',names,strict=True):
            s=spells.get(path.split('/')[-1].lower(),{})
            defs=s.get('mClientData',{}).get('mTargeterDefinitions',[])
            types={}
            for item in defs:
                if item:
                    types.setdefault(item['__type'].removeprefix('TargeterDefinition'),[]).append(item)
            display=value(s.get('castRangeDisplayOverride')) or value(s.get('castRange'))
            spec={}
            if 'Range' in types:
                rng=types['Range'][0]
                spec['range']=value(rng.get('overrideBaseRange')) or display
                spec['hideRange']=rng.get('hideWithLineIndicator')
            if 'Line' in types:
                line=types['Line'][0]
                spec['length']=value(line.get('overrideBaseRange')) or value(line.get('{48c5308d}')) or display
                spec['line']=value(line.get('lineWidth')) or s.get('mLineWidth')
                spec['fan']=len(types['Line'])>1
                spec['global']=line.get('useGlobalLineIndicator')
                if spec['global']:
                    spec['arrowSize']=line.get('arrowSize') or 500
            if 'Aoe' in types:
                spec['radii']=[value(d.get('overrideRadius')) or value(s.get('castRadius')) for d in types['Aoe']]
            if 'Cone' in types:
                cone=types['Cone'][0]
                spec['half']=cone.get('{fe497a32}',s.get('castConeAngle'))
                spec['length']=cone.get('{eb34d5d7}',display)
            if 'Minimap' in types:
                spec['minimap']=value(types['Minimap'][0].get('overrideBaseRange')) or display
            out[h.lower()+'.'+slot]={k:v for k,v in spec.items() if v}
    return out


def pack():
    toc='data/final/global.wad.subchunktoc'
    archive=GAME.parent/'Global.wad.client'
    wad=Wad(archive,{path_id(toc):toc})
    entries={e.path_hash:e for e in wad.files}
    result={}
    with archive.open('rb') as stream:
        for name,key in SPRITES.items():
            data=wad.read_file_data(stream,entries[int(key,16)])
            img=Image.open(io.BytesIO(TexConverter.tex_to_dds(data)))
            assert img.size==((1024,1024) if name=='range' else (512,512))
            png=io.BytesIO()
            img.convert('RGB').save(png,'PNG',optimize=True)
            result[name]='data:image/png;base64,'+base64.b64encode(png.getvalue()).decode()
    dest=CLIENT/'assets/indicators.js'
    dest.write_bytes(('globalThis.RiftTargeters='+json.dumps(targeters(),separators=(',',':'))+';\n'
                      'globalThis.RiftIndicatorTextures='+json.dumps(result,separators=(',',':'))+';\n').encode())
    print(dest,dest.stat().st_size)


if __name__=='__main__':
    pack()
