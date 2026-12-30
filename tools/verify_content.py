"""Offline integrity check of normalized stats, references and source assets."""
from pathlib import Path
import struct,hashlib,json,re,base64,gzip
from package import RULES_PACK_VERSION,project_abilities,validate_graphs
ENGINE=Path(__file__).resolve().parents[1]
ROOT=ENGINE
PLAY=ENGINE/'play'
ASSETS=ROOT/'client/assets'
def sha(raw):return hashlib.sha256(raw).hexdigest()
def load(path):return json.loads(path.read_bytes())
def verify():
    v=load(PLAY/'version.json')
    for name,digest in v['content'].items():
        assert sha((ENGINE/'content'/name).read_bytes())==digest,name
    for name,digest in v['browser_files'].items():
        assert sha((ROOT/name).read_bytes())==digest,name
    tables=json.loads((PLAY/'data.js').read_text('utf8').split('=',1)[1].strip().removesuffix(';'))
    assert set(tables['unit_groups'])==set(load(ENGINE/'protocol/schema.json')['units'])
    for name in v['content']:
        if name not in ('champions.json','abilities.json'):
            assert tables[Path(name).stem]==load(ENGINE/'content'/name),name
    assert tables['tick_ms']==v['tick_ms']==33
    assert tables['kernel_sha256']==v['wasm']
    assert tables['controller_sha256']==v['controller']
    assert sha((ENGINE/'protocol/schema.json').read_bytes())==v['schema']
    assert sha((PLAY/'sim-host.exe').read_bytes())==v['binary']
    assert sha((ENGINE/'client/player-input.js').read_bytes())==v['controller_adapter']
    api=json.loads((PLAY/'runtime.js').read_text('utf8').split('=',1)[1].strip().removesuffix(';'))
    assert sha(base64.b64decode(api['wasm']))==v['wasm']
    for name in ('controller.js','player-input.js','core.js','worker.js'):
        assert (ENGINE/'client'/name).read_text('utf8') in api['worker'],name
    assert (PLAY/'controller.js').read_text('utf8') in api['worker']
    assert sha((PLAY/'controller.js').read_bytes())==v['controller']
    terrain=json.loads((PLAY/'terrain.js').read_text('utf8').split('=',1)[1].strip().removesuffix(';'))
    assert terrain['layout']==load(ASSETS/'maps/rift-layout.json')
    assert terrain['meta']==load(ASSETS/'maps/rift-nav.json')
    start,size=terrain['meta']['sections']['heights']
    assert base64.b64decode(terrain['heights'])==(ASSETS/'maps/rift-nav.bin').read_bytes()[start:start+size]
    assert sha((ASSETS/'maps/rift-nav.bin').read_bytes())==v['nav']
    display=tables['champion_display']
    assert display==load(ASSETS/'models/champion-display.json')
    assert set(display)=={h['key'] for h in tables['champions']}
    for key,settings in display.items():
        assert all(0<settings[k]<float('inf') for k in ('model_scale','preview_scale','preview_height')),key
    models=load(PLAY/'models.json')
    for key,stamp in models.items():
        src=ASSETS/f'models/{key}.glb'
        extra=stamp.get('source')=='ready-five'
        model_dir=ASSETS/'ready-five/models' if extra else PLAY/'models'
        js=(model_dir/(key+'.js')).read_text('utf8').strip()
        literal=js.split(',',1)[1].removesuffix(');')
        unpacked=gzip.decompress(base64.b64decode(json.loads(literal)))
        assert sha(unpacked)==stamp['sha256'] and len(unpacked)==stamp['bytes'],key
        if not extra:
            assert sha(unpacked)==sha(src.read_bytes()),key
    ldb=(PLAY/'rules.ldb').read_bytes()
    magic,ver,tick_ms,n,digest=struct.unpack_from('<4sIII32s',ldb)
    assert (magic,ver,tick_ms,n)==(b'LDB\0',RULES_PACK_VERSION,v['tick_ms'],len(ldb)-48)
    assert hashlib.sha256(ldb[48:]).digest()==digest and sha(ldb)==v['ldb']
    wiki=v['wiki']
    for url,meta in wiki.items():
        assert url.startswith('https://wiki.leagueoflegends.com/en-us/')
        assert meta['page_id']>0 and meta['revision']>0 and meta['mode']=='SR'
    content=ENGINE/'content'
    abilities,items,heroes=(load(content/(key+'.json')) for key in ('abilities','items','champions'))
    keys=[name.replace('_','').lower() for name in load(ENGINE/'protocol/schema.json')['champions']]
    stats={h['key']:h for h in heroes}
    kits={row['key']:row for row in abilities}
    assert len(stats)==len(heroes) and len(kits)==len(abilities) and set(keys)==set(kits)
    assert tables['champions']==[stats[k] for k in keys]
    assert tables['abilities']==project_abilities([kits[k] for k in keys])
    assert tables['rules_hash']==v['rules']
    graph=json.loads((PLAY/'skill-graphs.js').read_text('utf8').split('=',1)[1].strip().removesuffix(';'))
    validate_graphs(abilities,graph,v['rules'])
    assert graph['kits']==[kits[k] for k in keys]
    reserve=graph['reserve']
    previews=reserve['graphs']
    assert reserve['kits']==load(content/'reserve/abilities.json')
    assert previews['source_hash']==sha((content/'reserve/abilities.json').read_bytes())
    assert reserve['labels']==load(content/'reserve/manifest.json')['labels']
    assert reserve['notes']==load(content/'reserve/manifest.json')['notes']
    validate_graphs(reserve['kits'],previews,previews['rules_hash'])
    roster=tables['default_roster']
    assert len(roster)==v['seats']==10 and all(0<=i<len(keys) for i in roster)
    assert [keys[i] for i in roster]==[s.lower() for s in v['roster']]
    assert [s.lower() for s in v['champions']]==keys and v['catalog_size']==len(heroes)
    assert all(len(c['spells'])==5 for c in abilities)
    effects=0
    for kit in abilities:
        for slot,spell in zip("PQWER", kit['spells']):
            where=(kit['key'],slot)
            assert not {'program','delivery','area'}.intersection(spell),where
            bindings=spell['effects']
            assert bindings and len({e['key'] for e in bindings})==len(bindings),where
            for effect in bindings:
                assert effect['basic_effects'],(where,effect['key'])
                assert 'trigger' not in effect and 'condition' not in effect, where
                tags = effect['triggers']
                assert tags and len(set(tags)) == len(tags), where
                if 'OnAreaPulse' in tags:
                    fields = [op['CreateArea'] for e in bindings for op in e['basic_effects'] if 'CreateArea' in op]
                    assert len(fields)==1 and fields[0]['interval_ms']>0 and effect['timing']=='Once',where
            effects+=len(bindings)
    by_id={i['id']:i for i in items}
    assert len(items)==len(by_id)
    item_effects=0
    specials=0
    for item in items:
        bindings=item.get('effects',[])
        if bindings:
            specials+=1
            item_effects+=len(bindings)
            assert len({(tuple(e['triggers']),e['target']) for e in bindings})==len(bindings),item['id']
            assert all(e['basic_effects'] for e in bindings),item['id']
        assert all(k in by_id and by_id[k]['cost']<item['cost'] for k in item['recipe'])
        assert sum(by_id[k]['cost']for k in item['recipe'])<=item['cost']
    result=dict(models=len(models),champions=len(keys),catalog_size=len(heroes),items=len(items),abilities=sum(len(c['spells']) for c in abilities),
         special_items=specials,item_effects=item_effects,companion_effects=len(tables['jungle']['companion_effects']),
         spell_effects=effects,skill_graphs=len(graph['spells']),reserve_graphs=len(previews['spells']),pending=len(reserve['pending']),sources=len(wiki),tables_bytes=len(ldb),map=v['map'],rules=v['rules'],wasm=v['wasm'])
    return result
if __name__=='__main__':print(json.dumps(verify(),indent=2))
