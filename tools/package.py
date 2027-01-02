"""Prepare the signed-by-digest local asset manifest and JS byte envelopes.
Keeps all geometry, embedded textures and skeleton clips from the provided GLBs.
The playable entry uses no HTTP requests, CDN, npm, or network service.
"""
import base64,copy,gzip,hashlib,json,re,sys,subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
ENG=ROOT; PLAY=ENG/'play'; MODELS=PLAY/'models'
CLIENT=ENG/'client'
SOURCE=CLIENT/'assets'
RULES_PACK_VERSION=17
def load(path):return json.loads(path.read_bytes())
def compact(x):return json.dumps(x,ensure_ascii=False,separators=(',',':'))
def encode(data):return base64.b64encode(data).decode()
def store_text(path,text):
    buf=text.encode('utf8')
    if not path.is_file() or path.read_bytes()!=buf:path.write_bytes(buf)
def playable_keys(names):
    keys=[name.replace('_','').lower() for name in names]
    if not keys or len(set(keys))!=len(keys):
        raise ValueError("missing or duplicate playable ID")
    return keys

def playable_tables(stats,kits,names):
    """Join by content key. Only registered champions need gameplay assets."""
    ordered=playable_keys(names)
    by_key={row['key']:row for row in stats}
    by_kit={row['key']:row for row in kits}
    if len(by_key)!=len(stats) or len(by_kit)!=len(kits):
        raise ValueError('duplicate champion or ability key')
    if set(ordered)!=set(by_kit) or not set(ordered)<=set(by_key):
        raise ValueError('missing playable stats, missing kit or orphan kit')
    return [by_key[k] for k in ordered],[by_kit[k] for k in ordered]

def project_abilities(kits):
    """Derive the existing GUI/PlayerAdapter input fields only at publication.

    Authoring files and the Rust pack accept only the V3 spell schema.
    The client still reads target, target_kinds and ranked stat arrays.
    """
    public = copy.deepcopy(kits)
    for kit in public:
        for spell in kit['spells']:
            target = spell['target_type']
            if target == 'Unit':
                f = spell['target_filter']
                spell['target'], spell['target_kinds'] = f['team'], f['kinds']
            else:
                spell['target'] = 'SelfCast' if target == 'Self' else target
            stats = spell.setdefault('stats', {})
            def expose(key, value):
                if value is not None:
                    if key in stats:
                        raise ValueError(f"duplicate parameter {kit['key']} {spell['name']} {key}")
                    stats[key] = [value]
            if window := spell.get('recast'):
                expose('charges', window['initial_recasts'])
                expose('limit', window['max_recasts'])
                expose('window', window['window_ms']/1000)
                expose('period', window['period_ms']/1000)
            field = any('CreateArea' in op for e in spell['effects'] for op in e['basic_effects'])
            for effect in spell['effects']:
                for op in effect['basic_effects']:
                    if area := op.get('CreateArea'):
                        shape = area.get('shape')
                        if isinstance(shape, dict) and 'Ring' in shape:
                            expose('radius', area['radius'])
                            expose('inner', shape['Ring']['inner_radius'])
                    if dash := op.get('Dash'):
                        expose('range', dash.get('range'))
                        expose('dash', dash.get('speed', {}).get('base'))
                    if vision := op.get('Vision'):
                        if (vision.get('lifetime') == 'SourceArea'
                                or (field and effect['triggers'] == ['OnRelease'])
                                or (effect['triggers'] == ['OnCast'] and effect['target'] == 'Ground')):
                            expose('sight', vision.get('radius'))
                    if arm := op.get('EmpowerAttack'):
                        bonus = (arm.get('permissions') or {}).get('bonus_range')
                        # Older reserve drafts can still carry an identical
                        # display copy. Never mask a conflicting second value.
                        if bonus is not None and stats.get('range_bonus') != [bonus]:
                            expose('range_bonus', bonus)
                    if (mod := op.get('ModifyStat')) and effect.get('inherit_duration') and mod['stat'] == 'AttackRange':
                        if 'range_bonus' in stats:
                            raise ValueError(f"duplicate attack range in {kit['key']} {spell['name']}")
                        stats['range_bonus'] = list(mod['values'])
                    if p := op.get('SendProjectile'):
                        for key in ('range', 'speed', 'count'):
                            expose(key, p.get(key))
                        if isinstance(plan := p.get('selection'), dict):
                            expose('radius', plan['radius'])
                            expose('priority_range', plan.get('priority_radius'))
                        if acquire := p.get('acquire'):
                            expose('delay', acquire['delay_ms']/1000)
                            expose('orbit', acquire['deadline_ms']/1000)
                        expose('repeat', p.get('repeat_multiplier'))
                        if bonus := p.get('minion_below_hp'):
                            expose('minion_hp', bonus['fraction'])
                            expose('minion_multiplier', bonus['multiplier'])
    return public


GRAPH_SYSTEMS = frozenset({
    'SpellSystem', 'ProjectileSystem', 'MovementSystem', 'AreaSystem',
    'EffectSystem', 'StatSystem', 'VisionSystem', 'DamageSystem', 'ItemSystem',
})


def player_table(tables, fingerprint):
    """A001 projection, independent of the browser bundle and controller."""
    def spell(s):
        data = {k:s[k] for k in ('target','target_kinds','indicator') if k in s}
        data['stats'] = {k:v for k,v in s['stats'].items() if k in ('inner','angle','radius','range')}
        return data
    return {
        'schema': 1, 'rules_fingerprint':fingerprint, 'tick_ms':tables['tick_ms'],
        'unit_groups': tables['unit_groups'],
        'selection': {'units':{k:{'selection_radius':v['selection_radius']}
                               for k,v in tables['selection']['units'].items()}},
        'champions':[{k:c[k] for k in ('key','selection_radius')} for c in tables['champions']],
        'abilities': [dict(key=kit['key'],spells=[spell(s) for s in kit['spells'][1:]])
                      for kit in tables['abilities']],
    }

def validate_graphs(kits, graph, digest):
    """Match exactly one graph per source slot. No missing rows, stale or duplicate IDs."""
    if graph.get('schema_version') != 3 or graph.get('rules_hash') != digest:
        raise ValueError('skill graph version does not match rules')
    rows = {}
    for row in graph['spells']:
        key = row['champion'], row['slot']
        if key in rows:
            raise ValueError(f'duplicate skill graph {key}')
        rows[key] = row['rules']
    for kit in kits:
        if len(kit['spells']) != 5:
            raise ValueError(f"missing skill in {kit['key']}")
        for slot, spell in zip('PQWER', kit['spells'], strict=True):
            key = kit['key'], slot
            nodes = rows.pop(key, [])
            defs = spell['effects']
            if not nodes or len(nodes) != len(defs):
                raise ValueError(f'missing or incomplete skill graph {key}')
            ids = {e['key']: i for i, e in enumerate(defs)}
            for i, (node, e) in enumerate(zip(nodes, defs, strict=True)):
                ref = e['target'].get('ref') if isinstance(e['target'], dict) else None
                if (node['id'] != i or node['key'] != e['key']
                    or node['triggers'] != e['triggers']
                    or len(node['listeners']) != len(e['triggers'])
                    or not all(owner in GRAPH_SYSTEMS for owner in node['listeners'])
                    or node['from'] != ids.get(e.get('from'))
                    or node['target_ref'] != ids.get(ref)
                    or not all(op.get('system') in GRAPH_SYSTEMS for op in node['operations'])
                    or [op['kind'] for op in node['operations']] != [next(iter(op)) for op in e['basic_effects']]):
                    raise ValueError(f"graph mismatch {key} {e['key']}")
    if rows:
        raise ValueError(f'unexpected skill graphs {list(rows)}')


def load_reserve(build, live):
    # Authoring-only. Do not put these kits in the public input adapter or
    # in the list of protocol champions.
    path = ENG/'content/reserve'
    meta = load(path/'manifest.json')
    kits = load(path/'abilities.json')
    graphs = load(build/'reserve_graphs.json')
    if graphs['source_hash'] != hashlib.sha256((path/'abilities.json').read_bytes()).hexdigest():
        raise ValueError('reserve source changed after compilation')
    validate_graphs(kits, graphs, hashlib.sha256((build/'reserve.ldb').read_bytes()).hexdigest())
    expected = set(meta['labels'])
    found = {k['key'] for k in kits}
    if not found <= expected or expected.intersection(k['key'] for k in live):
        raise ValueError('reserve overlaps live roster or an unknown key')
    if len(found) != len(kits):
        raise ValueError('duplicate reserve kit')
    if not set(meta['notes']) <= {f'{key}.{slot}' for key in found for slot in 'PQWER'}:
        raise ValueError('note for a missing reserve slot')
    return dict(**meta, pending=sorted(expected-found), kits=kits, graphs=graphs)


def extra_models():
    # Already packaged by the asset pipeline. Keep the original transport and
    # verify each compressed GLB before combining it with the registered set.
    text=(SOURCE/'ready-five/manifest.js').read_text('utf8')
    rows=json.loads(text.split('=',1)[1].strip().removesuffix(';'))
    stats={c['key']:c for c in load(ENG/'content/champions.json')}
    heights=load(ENG/'content/selection.json')['champion_heights']
    models={}
    for row in rows:
        key=row['key']
        if (stats[key]['selection_radius']!=row['selection']['radius']
                or heights[key]!=row['selection']['height']):
            raise ValueError('Selection geometry mismatch for '+key)
        models[key+'-base']=dict(**row['model'],clips={},source='ready-five')
    return models


def model_files():
    for key in playable_keys(load(ENG/'protocol/schema.json')['champions']):yield key+'-base'
    for side in ['blue','red']:
        for k in ['melee','caster','siege','super']:yield side+'-'+k
    for k in ['blue','red','crab','gromp','krug','krugmini','krugminimini','murkwolf','murkwolfmini',
              'razorbeak','razorbeakmini','voidgrub','riftherald','baron','dragon','elder-dragon']:
        yield 'sru-'+k+'-base'
    yield 'controlward-base';yield 'sightward-base';yield 'ashe-q-arrow'
def clips(p):
    result={}
    if not p.is_file():return result
    clips=load(p).get('clips',[])
    for row in clips:
        if not isinstance(row,dict):continue
        code=row['name']
        result[code]=row.get('source','').rsplit('/',1)[-1].lower().replace('.anm','')
    return result
def main():
    subprocess.run([sys.executable,'-B',str(ROOT/'tools/storage.py'),'--check-gb','0.26'],check=True)
    PLAY.mkdir(exist_ok=True);MODELS.mkdir(exist_ok=True)
    records={}
    previous=load(PLAY/'models.json') if (PLAY/'models.json').exists() else {}
    extra=extra_models()
    for name in model_files():
        if name in extra:
            stamp=extra[name]
            script=(SOURCE/'ready-five/models'/(name+'.js')).read_text('utf8').strip()
            args=json.loads('['+script.removeprefix('RiftModels.receive(').removesuffix(');')+']')
            payload=gzip.decompress(base64.b64decode(args[1],validate=True))
            if args[0]!=name or len(payload)!=stamp['bytes'] or hashlib.sha256(payload).hexdigest()!=stamp['sha256']:
                raise ValueError('Invalid model '+name)
            records[name]=stamp
            continue
        path=SOURCE/'models'/(name+'.glb');raw=path.read_bytes()
        manifest=dict(sha256=hashlib.sha256(raw).hexdigest(),bytes=len(raw),clips=clips(path.with_suffix('.json')))
        records[name]=manifest
        dest=MODELS/(name+'.js')
        if previous.get(name)==manifest and dest.exists():continue
        data=encode(gzip.compress(raw,compresslevel=2,mtime=0))
        store_text(dest,'RiftModels.receive('+compact(name)+','+compact(data)+');\n')
    store_text(PLAY/'models.json',compact(records))
    print(len(records),'GLBs',sum(d['bytes'] for d in records.values()),'raw bytes')
    if '--models' in sys.argv:return
    wasm=(ENG/'target/wasm32-unknown-unknown/release/sim_web.wasm').read_bytes()
    runtime='\n'.join((p.read_text(encoding='utf8') for p in [
        PLAY/'controller.js',CLIENT/'controller.js',CLIENT/'player-input.js',CLIENT/'core.js',CLIENT/'worker.js']))
    tables={f:load(ENG/('content/'+f+'.json')) for f in ('champions','abilities','items','geometry','lane','jungle','general','objectives','coverage','selection')}
    if '--groups' in sys.argv:
        groups=Path(sys.argv[sys.argv.index('--groups')+1])
    else:
        candidates=list((ENG/'target/wasm32-unknown-unknown/release/build').rglob('unit_groups.json'))
        if len(candidates)!=1:raise RuntimeError('Use tools/release.py to select matching unit groups')
        groups=candidates[0]
    tables['unit_groups']=load(groups)
    tables['seat_roles']=load(ENG/'protocol/schema.json')['seat_roles']
    names=load(ENG/'protocol/schema.json')['champions']
    tables['champions'],tables['abilities']=playable_tables(tables['champions'],tables['abilities'],names)
    graphs=load(groups.with_name('skill_graphs.json'))
    digest=groups.with_name('rules.hash').read_bytes().hex()
    validate_graphs(tables['abilities'],graphs,digest)
    graphs['reserve']=load_reserve(groups.parent,tables['abilities'])
    graphs['kits']=tables['abilities']  # raw V3 data is only loaded by the catalog
    tables['rules_hash']=digest
    tables['abilities']=project_abilities(tables['abilities'])
    tables['default_roster']=load(groups.with_name('roster.json'))
    # Same build output as the unit groups and native rules pack.
    with groups.with_name('rules.ldb').open('rb') as src:
        header=src.read(12)
    if header[:4]!=b'LDB\0' or int.from_bytes(header[4:8],'little')!=RULES_PACK_VERSION:raise ValueError('Invalid rules pack')
    tables['tick_ms']=int.from_bytes(header[8:12],'little')
    player=player_table(tables,groups.with_name('rules.fingerprint').read_bytes().hex())
    store_text(PLAY/'player-data.json',json.dumps(player,sort_keys=True,separators=(',',':'))+'\n')
    tables['models']=records
    tables['champion_display']=load(SOURCE/'models/champion-display.json')
    tables['icons']=sorted({p.stem for folder in ('icons','ready-five/icons') for p in (SOURCE/folder).glob('*.png')})
    tables['kernel_sha256']=hashlib.sha256(wasm).hexdigest()
    tables['controller_sha256']=hashlib.sha256((PLAY/'controller.js').read_bytes()).hexdigest()
    maps=SOURCE/'maps'
    meta=load(maps/'rift-nav.json')
    nav=(maps/'rift-nav.bin').read_bytes()
    if hashlib.sha256(nav).hexdigest()!=meta['output']['sha256']:
        raise ValueError("Invalid height grid")
    offset,size=meta['sections']['heights']
    terrain=dict(meta=meta,heights=encode(nav[offset:offset+size]),layout=load(maps/'rift-layout.json'))
    store_text(PLAY/'terrain.js','globalThis.RiftTerrainData='+compact(terrain)+';\n')
    store_text(PLAY/'skill-graphs.js','globalThis.RiftSkillGraphs='+compact(graphs)+';\n')
    store_text(PLAY/'data.js','globalThis.RiftContent='+compact(tables)+';\n')
    store_text(PLAY/'runtime.js','globalThis.RiftRuntime='+compact(dict(wasm=encode(wasm),worker=runtime))+';\n')
    print('offline runtime',len(wasm),'WASM bytes',len(runtime),'JS characters',tables['kernel_sha256'][:16])
if __name__=='__main__':main()
