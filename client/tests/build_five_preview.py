"""Build an offline, practice-only client fixture with the existing P3.3 tool.
The registered runtime, shared play/ files and engine source stay untouched.
"""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

CLIENT = Path(__file__).resolve().parents[1]
ROOT = CLIENT.parent
DEST = CLIENT / "ready-five"
sys.path.insert(0, str(ROOT/"tools"))
from p3_preview.run import prepare, register
from package import compact, encode, load, project_abilities, playable_tables, validate_graphs

NAMES = ['Nasus','Amumu','Kassadin','Blitzcrank','Veigar']
KEYS = [name.lower() for name in NAMES]


def build(dst):
    prepare(dst)
    live = load(ROOT/'protocol/schema.json')['champions']
    if set(KEYS).intersection(name.lower() for name in live):
        raise RuntimeError('Preview list overlaps the current live roster')
    for key in KEYS:
        register(dst,key)
    roster = load(dst/'protocol/schema.json')['champions']
    if roster != live+NAMES:
        raise ValueError('Unexpected preview order')
    env = dict(os.environ,CARGO_INCREMENTAL='0',CARGO_TARGET_DIR=str(dst/'target'),
               CARGO_HOME=str(ROOT/'.cargo-cache'),CARGO_BUILD_JOBS='3')
    subprocess.run(['cargo','build','--locked','--offline','--release','-p','sim-web',
                    '--target','wasm32-unknown-unknown'],cwd=dst,env=env,check=True)
    release = dst/'target/wasm32-unknown-unknown/release'
    wasm = (release/'sim_web.wasm').read_bytes()
    groups, = (release/'build').rglob('unit_groups.json')
    out = groups.parent
    finger = (out/'rules.fingerprint').read_bytes().hex()
    digest = (out/'rules.hash').read_bytes().hex()
    heroes,kits = playable_tables(load(dst/'content/champions.json'),
                                  load(dst/'content/abilities.json'),roster)
    validate_graphs(kits,load(out/'skill_graphs.json'),digest)
    selected = [kit['key'] for kit in kits[-5:]]
    if selected!=KEYS or not all(len(k['spells'])==5 for k in kits[-5:]):
        raise ValueError('Missing preview kit')
    print('P3.3',selected,'rules',finger,'WASM',len(wasm),flush=True)
    return dict(names=NAMES,baseRoster=live,champions=heroes[-5:],abilities=project_abilities(kits[-5:]),
                fingerprint=finger,rules_hash=digest,sha256=hashlib.sha256(wasm).hexdigest(),wasm=encode(wasm))


def entry():
    html=(ROOT/'峽谷對戰.html').read_text('utf8')
    def swap(before,after):
        nonlocal html
        if html.count(before)!=1:raise RuntimeError('Review lobby template: '+before)
        html=html.replace(before,after)
    swap('<head>','<head>\n<base href="../../">')
    swap('<title>召喚峽谷 · 5v5 對戰</title>','<title>五位英雄 · 離線練習場</title>')
    swap('<h1>召喚峽谷</h1><small>SUMMONER’S RIFT</small>','<h1>英雄預驗</h1><small>五位候選英雄 · 練習模式</small>')
    swap('<span>進入峽谷</span>','<span>進入練習場</span>')
    swap('<button id="practiceStart"','<a class="outline" style="display:inline-flex;align-items:center;text-decoration:none;padding:0 14px" href="./client/ready-five/index.html">技能對照</a><button hidden id="practiceStart"')
    swap('<button id="openTape"','<button hidden id="openTape"')
    swap('5v5 &nbsp; / &nbsp; 33 ms / Tick','六級開局 &nbsp; · &nbsp; QWER 已學習 &nbsp; · &nbsp; 中路陪練')
    swap('<script src="./play/runtime.js"></script>',
         '\n'.join(f'<script src="./client/{file}.js"></script>' for file in
          ('assets/ready-five/manifest','ready-five/practice-data','ready-five/setup','ready-five/visuals')))
    swap('<script src="./client/live.js"></script>','')
    return html.encode()


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--check',action='store_true')
    parser.add_argument('--client-only',action='store_true',
                        help='sync the lobby and worker, keeping the verified P3.3 game and kit snapshots')
    args=parser.parse_args()
    output=DEST/'practice-data.js'
    if args.client_only:
        data=json.loads(output.read_text('utf8').split('globalThis.RiftReadySim=',1)[1].strip().removesuffix(';'))
        digest=hashlib.sha256(base64.b64decode(data['wasm'],validate=True)).hexdigest()
        if data['names']!=NAMES or digest!=data['sha256']:raise ValueError('invalid preview snapshot')
    else:
        (ROOT/'tmp').mkdir(exist_ok=True)
        with TemporaryDirectory(prefix='client-p33-',dir=ROOT/'tmp') as tmp:
            data=build(Path(tmp))
    data['worker']='\n'.join((CLIENT/name).read_text('utf8') for name in ('core.js','ready-five/exercise.js','worker.js'))
    content=('// P3.3 isolated fixture. Built by client/tests/build_five_preview.py.\n'
             'globalThis.RiftReadySim='+compact(data)+';\n').encode('utf8')
    for path,body in [(output,content),(DEST/'arena.html',entry())]:
        if args.check:
            if path.read_bytes()!=body:raise ValueError('Outdated preview fixture '+path.name)
        else:
            DEST.mkdir(parents=True,exist_ok=True)
            path.write_bytes(body)
