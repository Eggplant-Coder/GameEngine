"""Validate protocol, assets, rules and the two build targets before publishing."""
import hashlib,json,subprocess,sys,shutil
from pathlib import Path
ENG=Path(__file__).resolve().parents[1]; REPO=ENG
sys.path.insert(0,str(ENG/'python'))
from rift import Host, STAMP, SCHEMA
from versioning import label
def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
def main():
    exe=ENG/'target/release/sim-host.exe'
    wasm=ENG/'target/wasm32-unknown-unknown/release/sim_web.wasm'
    with Host(2,exe) as h:
        native=h.rules.hex()
        info={k:h.info[k]for k in ('tick_ms','seats','map','rules_bytes','roster','champions','catalog_size')}
    probe="""const fs=require('node:fs');require('./client/core.js');
    const wasm=fs.readFileSync('target/wasm32-unknown-unknown/release/sim_web.wasm');
    const d=new WasmRift(wasm).description;
    console.log(JSON.stringify(d));"""
    wc=json.loads(subprocess.check_output(['node.exe','-e',probe],cwd=ENG))
    nc=json.loads(subprocess.check_output([str(exe),'json'],input=b'{"op":"describe"}\n',cwd=ENG))
    spec=json.loads((ENG/'version.json').read_bytes())
    if nc!=wc or native!=bytes(wc['rules']).hex() or any(wc[k]!=v for k,v in spec.items()):
        raise RuntimeError('inconsistent native, WASM or release rules')
    fingerprint=bytes(wc['rules_fingerprint']).hex()
    data=next(p.with_name('rules.ldb')for p in (ENG/'target/release/build').rglob('rules.hash') if p.read_bytes().hex()==native)
    if data.stat().st_size!=info['rules_bytes']:raise RuntimeError('content pack length differs')
    if data.with_name('rules.fingerprint').read_bytes().hex()!=fingerprint:raise RuntimeError('content fingerprint differs')
    subprocess.run([sys.executable,'-B','tools/package.py','--groups',str(data.with_name('unit_groups.json'))],cwd=ENG,check=True)
    subprocess.run(['node.exe','reference/targeting.cjs'],cwd=ENG,check=True)
    dest=ENG/'play/sim-host.exe'
    if not dest.exists() or sha(dest)!=sha(exe):shutil.copyfile(exe,dest)
    pack=ENG/'play/rules.ldb'
    if not pack.exists() or sha(data)!=sha(pack):shutil.copyfile(data,pack)
    root=ENG/'content'
    sources={}
    for p in root.glob('*.json'):
        data=json.loads(p.read_bytes())
        if isinstance(data,dict):records=data.get('sources',{}).values()
        else:records=(v['source']for v in data if 'source'in v)
        for src in records:
            entry={key:src[key]for key in ('revision','page_id','mode','date')}
            if src['url']in sources:assert sources[src['url']]==entry
            sources[src['url']]=entry
    browser=[REPO/'峽谷對戰.html',REPO/'引擎數值.html',
           *(p for p in (ENG/'client/assets').rglob('*') if p.is_file() and p!=ENG/'client/assets/maps/scene/nav.js'),
           *(ENG/'client').glob('*.js'),*(ENG/'client').glob('*.css'),
           *(ENG/'client/ready-five'/name for name in ('setup.js','visuals.js','casts.js','practice-data.js','arena.html')),
           *(ENG/'rule_based_ai').rglob('*.js'),
           *(ENG/'play'/file for file in ('controller.js','three.js','data.js','skill-graphs.js','runtime.js','models.json','terrain.js'))]
    browser_files={p.relative_to(REPO).as_posix():sha(p) for p in browser}
    manifest=dict(**info,browser_files=browser_files,rules=native,schema=STAMP.hex(),wire=[SCHEMA['major'],SCHEMA['minor']],
        **spec,status='local',version=label(spec['release']),rules_fingerprint=fingerprint,
        player_data_hash=sha(ENG/'play/player-data.json'),wire_schema_hash=STAMP.hex(),
        readable_snapshots=['LS12',wc['formats']['snapshot']],formats=wc['formats'],
        binary=sha(dest),wasm=sha(wasm),ldb=sha(pack),controller=sha(ENG/'play/controller.js'),
        controller_adapter=sha(ENG/'client/player-input.js'),
        nav=sha(REPO/'client/assets/maps/rift-nav.bin'),
        content={p.name:sha(p)for p in sorted(root.glob('*.json'))},wiki=sources)
    stage=ENG/'play/version.writing'
    stage.write_text(json.dumps(manifest,indent=2,sort_keys=True,ensure_ascii=False)+'\n',encoding='utf8',newline='\n')
    stage.replace(ENG/'play/version.json')
    print('Built local package',manifest['version'],fingerprint,len(sources),'Wiki pages')
if __name__=='__main__':main()
