"""Immutable release records and replay gates. Only --seal allocates an official B."""
import argparse
import hashlib
import inspect
import json
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
PLAY = ROOT / 'play'
HISTORY = ROOT / 'releases'
sys.path.insert(0,str(ROOT))


def label(v):
    return 'R{r:03d}.A{a:03d}.B{b:04d}'.format(**v)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def check_change(old,new):
    v=new['release']
    if old is None:
        if v != dict(r=1,a=1,b=1):
            raise ValueError('First release must be R001.A001.B0001')
        return
    prev=old['release']
    if v['b']!=prev['b']+1 or any(v[k]-prev[k] not in (0,1) for k in ('r','a')):
        raise ValueError('B must increase by one. R and A may each increase once.')
    changed=new['rules_fingerprint']!=old['rules_fingerprint']
    if changed != (v['r']!=prev['r']):
        raise ValueError('R must track the effective rules fingerprint. Check rules_logic_revision.')
    check_contract(old,new)


def check_contract(old,new):
    if new['rules_logic_revision']<old['rules_logic_revision']:
        raise ValueError('rules_logic_revision cannot go backwards')
    if new['release']['a']==old['release']['a']:
        for name,values in old['api'].items():
            missing=set(values)-set(new['api'].get(name,[]))
            if missing:
                raise ValueError(f'Breaking PlayerAdapter change requires A bump: {sorted(missing)}')
    if new['wire']==old['wire'] and new['wire_schema_hash']!=old['wire_schema_hash']:
        raise ValueError('LSB schema changed without a wire version change')


def raw_contract():
    """Guard ordinal and byte layout changes independently of method names."""
    from python.rift import SCHEMA
    contract=['layout='+SCHEMA['layout'], 'seat_roles='+','.join(SCHEMA['seat_roles'])]
    for key, table in SCHEMA['sections'].items():
        if 'columns' in table:
            contract.extend(f"{table['enum']}.{i}={name}" for i,name in enumerate(table['columns']))
        if 'columns' in table or key in ('team_kills','kill_feed','kill_feed_count','meta_deaths'):
            shape=table.get('dims',table.get('world_dims',[]))
            contract.append(f"{key}={shape}/{table['stride']}:" + ','.join(f[0] for f in table['fields']))
            contract.extend(f"{key}.{name}={dtype}[{n}]" for name,dtype,n in table['fields'])
    contract.extend(['HeroF.CHAMPION=public_roster','HeroF.AGE_SECONDS.unknown=-1','HeroF.RESPAWN_SECONDS=ceil_seconds',
                     'kill_feed.absolute_seats','kill_feed.ttl_ms=5000'])
    return sorted(contract)


def contract(host):
    from player_adapter import PlayerAdapter
    w=host.create([183])[0]
    p=PlayerAdapter(host,w)
    ob=p.observe(seat=0)
    result=p.step({})
    fields=[]
    def collect(path,data):
        for name,value in data.items():
            key=path+'.'+name
            fields.append(key+':'+type(value).__name__)
            if isinstance(value,dict):
                collect(key,value)
    collect('observe',ob)
    collect('step',result)
    for key in ('units','tab'):
        if isinstance(ob.get(key),list) and ob[key] and isinstance(ob[key][0],dict):
            collect(key+'[]',ob[key][0])
    return dict(methods=[name+str(inspect.signature(getattr(PlayerAdapter,name)))
                         for name in ('__init__','observe','observe_raw','step')],raw=raw_contract(),
                fields=sorted(fields),capabilities=sorted(PlayerAdapter.CAPABILITIES))


def native_sample(host):
    # Same admission times as reference/versioning.cjs, including a pending command.
    w=host.create([183])[0]
    host.record(w)
    host.step_ticks([w],1801,[[w.command(0,'Buy',item=1036,tick=1),
                              w.command(0,'AttackMove',point=(0.,0.),tick=1)]])
    host.submit([w],[[w.command(0,'Stop',tick=1803)]])
    data=host.tape(w)
    if host.digest(host.replay(data))!=host.digest(w):
        raise ValueError('Native recording did not reproduce final state')
    return data


def validate_case(folder,host):
    tape=folder/'sample.rift'
    audit=subprocess.check_output([str(PLAY/'sim-host.exe'),'audit','1',str(tape)],cwd=ROOT)
    result=json.loads(audit)['results'][0]
    if not result['verified']:
        raise ValueError('Unverified browser replay')
    subprocess.run(['node','reference/trace.cjs',str(tape)],cwd=ROOT,
                   check=True,stdout=subprocess.DEVNULL)
    subprocess.run(['node','reference/version-worker.cjs',str(tape)],cwd=ROOT,check=True)
    binary=(folder/'sample.lrp').read_bytes()
    # Check the stable native envelope against the matching browser recording.
    if binary[:4]==b'LRP3' and binary[56:88].hex()!=result['hash']:
        raise ValueError('LSB and browser sample digests differ')
    host.release(host.replay(binary))
    print('Verified',folder.name,result['tick'],'ticks',result['hits'],'contacts',result['hash'])


def history():
    rows=[]
    for file in HISTORY.glob('*/baseline.json'):
        row=json.loads(file.read_bytes())
        if label(row['release'])!=file.parent.name:
            raise ValueError(f'Mislabeled release {file}')
        rows.append(row)
    rows.sort(key=lambda v:v['release']['b'])
    previous=None
    for row in rows:
        check_change(previous,row)
        previous=row
    return rows


def validate(seal=False):
    from python.rift import Host
    from player_adapter import PlayerAdapter
    version=PLAY/'version.json'
    m=json.loads(version.read_bytes())
    name=label(m['release'])
    if m['release']['a']!=PlayerAdapter.API_VERSION:
        raise ValueError('Adapter API version mismatch')
    if any(json.loads((ROOT/'version.json').read_bytes())[k]!=m[k] for k in ('release','rules_logic_revision')):
        raise ValueError('Rebuild the package before validation')
    for path,digest in m['browser_files'].items():
        if sha(ROOT/path)!=digest:
            raise ValueError(f'Inconsistent browser file {path}')
    if sha(PLAY/'rules.ldb')!=m['ldb']:
        raise ValueError('Inconsistent LDB')
    meta=json.loads(subprocess.check_output([str(PLAY/'sim-host.exe'),'json'],input=b'{"op":"describe"}\n'))
    if (any(meta[k]!=m[k] for k in ('formats','release','rules_logic_revision'))
            or bytes(meta['rules_fingerprint']).hex()!=m['rules_fingerprint']):
        raise ValueError('Release fields differ from the compiled host')
    old=history()
    same=bool(old and old[-1]['release']==m['release'])
    with Host.published(1) as host:
        row={k:m[k] for k in ('release','rules_logic_revision','rules_fingerprint','wire',
                               'formats','readable_snapshots','tick_ms','seats','player_data_hash')}
        row.update(api=contract(host),wire_schema_hash=m['schema'],
                   artifacts={key:m[key] for key in ('binary','wasm','ldb','rules')})
        for path in ('python/rift.py','player_adapter/__init__.py'):
            row['artifacts'][path]=sha(ROOT/path)
        row['artifacts']['browser']=hashlib.sha256(json.dumps(
            m['browser_files'],sort_keys=True,separators=(',',':')).encode()).hexdigest()
        if same:
            # A local rebuild may have different toolchain bytes, never overwrite the record.
            if old[-1]['rules_fingerprint']!=row['rules_fingerprint']:
                raise ValueError('Rules changed under an existing R')
            check_contract(old[-1],row)
        else:
            check_change(old[-1] if old else None,row)
        for baseline in old:
            if baseline['release']['r']==m['release']['r']:
                folder=HISTORY/label(baseline['release'])
                for key,digest in baseline['samples'].items():
                    if sha(folder/key)!=digest:
                        raise ValueError(f'Changed historical sample {folder/key}')
                validate_case(folder,host)
        (ROOT/'tmp').mkdir(exist_ok=True)
        with TemporaryDirectory(prefix='compat-',dir=ROOT/'tmp') as tmp:
            folder=Path(tmp)
            subprocess.run(['node','reference/versioning.cjs',str(folder/'sample.rift')],cwd=ROOT,check=True)
            (folder/'sample.lrp').write_bytes(native_sample(host))
            validate_case(folder,host)
            row['samples']={p.name:sha(p) for p in sorted(folder.iterdir())}
            if not seal:
                return
            if same and old[-1]!=row:
                raise ValueError(f'{name} already sealed with different contents. Allocate a new B.')
            if not same:
                (folder/'baseline.json').write_text(json.dumps(row,indent=2,sort_keys=True)+'\n',encoding='utf8',newline='\n')
                HISTORY.mkdir(exist_ok=True)
                folder.rename(HISTORY/name)
            m['status']='official'
            tmpfile=version.with_suffix('.writing')
            tmpfile.write_text(json.dumps(m,indent=2,sort_keys=True,ensure_ascii=False)+'\n',encoding='utf8',newline='\n')
            tmpfile.replace(version)
            print('Sealed',name)


if __name__=='__main__':
    cli=argparse.ArgumentParser()
    cli.add_argument('--seal',action='store_true')
    validate(cli.parse_args().seal)
