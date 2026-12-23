"""Prepare the signed-by-digest local asset manifest and JS byte envelopes.
Keeps all geometry, embedded textures and skeleton clips from the provided GLBs.
The playable entry uses no HTTP requests, CDN, npm, or network service.
"""
import base64,gzip,hashlib,json,re,sys,subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
ENG=ROOT; PLAY=ENG/'play'; MODELS=PLAY/'models'
CLIENT=ENG/'client'
SOURCE=CLIENT/'assets'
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
    for name in model_files():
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
        CLIENT/'controller.js',CLIENT/'player-input.js',CLIENT/'core.js',CLIENT/'worker.js']))
    tables={f:load(ENG/('content/'+f+'.json')) for f in ('champions','abilities','items','geometry','lane','jungle','general','objectives','coverage','selection')}
    if '--groups' in sys.argv:
        groups=Path(sys.argv[sys.argv.index('--groups')+1])
    else:
        candidates=list((ENG/'target/wasm32-unknown-unknown/release/build').rglob('unit_groups.json'))
        if len(candidates)!=1:raise RuntimeError('Use tools/release.py to select matching unit groups')
        groups=candidates[0]
    tables['unit_groups']=load(groups)
    names=load(ENG/'protocol/schema.json')['champions']
    tables['champions'],tables['abilities']=playable_tables(tables['champions'],tables['abilities'],names)
    tables['default_roster']=load(groups.with_name('roster.json'))
    # Same build output as the unit groups and native rules pack.
    with groups.with_name('rules.ldb').open('rb') as src:
        header=src.read(12)
    if header[:4]!=b'LDB\0' or int.from_bytes(header[4:8],'little')!=10:raise ValueError('Invalid rules pack')
    tables['tick_ms']=int.from_bytes(header[8:12],'little')
    tables['models']=records
    tables['champion_display']=load(SOURCE/'models/champion-display.json')
    tables['icons']=[p.stem for p in sorted((SOURCE/'icons').glob('*.png'))]
    tables['kernel_sha256']=hashlib.sha256(wasm).hexdigest()
    tables['controller_sha256']=hashlib.sha256((CLIENT/'controller.js').read_bytes()).hexdigest()
    maps=SOURCE/'maps'
    meta=load(maps/'rift-nav.json')
    nav=(maps/'rift-nav.bin').read_bytes()
    if hashlib.sha256(nav).hexdigest()!=meta['output']['sha256']:
        raise ValueError("Invalid height grid")
    offset,size=meta['sections']['heights']
    terrain=dict(meta=meta,heights=encode(nav[offset:offset+size]),layout=load(maps/'rift-layout.json'))
    store_text(PLAY/'terrain.js','globalThis.RiftTerrainData='+compact(terrain)+';\n')
    store_text(PLAY/'data.js','globalThis.RiftContent='+compact(tables)+';\n')
    store_text(PLAY/'runtime.js','globalThis.RiftRuntime='+compact(dict(wasm=encode(wasm),worker=runtime))+';\n')
    print('offline runtime',len(wasm),'WASM bytes',len(runtime),'JS characters',tables['kernel_sha256'][:16])
if __name__=='__main__':main()
