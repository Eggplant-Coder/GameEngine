"""Run the declared seed set without reading, filtering or substituting results."""
from pathlib import Path
import argparse,hashlib,sys,subprocess,json,os,time
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor,as_completed
import controller_games
import fixed_inputs
from audit import audit
ROOT=Path(__file__).resolve().parents[1]
BLIND_PROTOCOL_SHA='c69b68009bcf19605636440350675ca164214d261a3d2e2a15560e00d4adecd3'
MOTION_PROTOCOL_SHA='e2866d534ee650b364d7b171a9bee89c5229fea19654ce725078fb5180440465'
LANE_PROTOCOL_SHA='05f838b1cd8d324ec1e926c1feab6fe11021ea47273b34925d85d9e0b6e2cd53'
ORDER_PROTOCOL_SHA='382c25d8a04944ac5f0d322731624e6c774b3d47798a9159a2f0a42adda8f37c'
sys.path.insert(0,str(ROOT/'python'))
from multiplay import atomic_report

def fingerprint(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()
def version():
    manifest=json.loads((ROOT/'play/version.json').read_bytes())
    items=[('native',ROOT/'target/release/sim-host.exe'),('wasm',ROOT/'target/wasm32-unknown-unknown/release/sim_web.wasm'),
           ('adapter',ROOT/'client/player-input.js'),('decisions',ROOT/'play/controller.js'),
           ('offline clock',ROOT/'client/core.js'),('test',ROOT/'reference/controller.cjs'),('fixed_tape',ROOT/'tools/fixed_inputs.py')]
    files={name:fingerprint(f)for name,f in items}
    if files['wasm']!=manifest['wasm'] or files['native']!=manifest['binary'] or files['adapter']!=manifest['controller_adapter'] or files['decisions']!=manifest['controller']:
        raise RuntimeError('Release and test files differ')
    return dict(rules=manifest['rules'],files=files)
def timestamp():return datetime.now(timezone.utc).isoformat(timespec='seconds')
def blind_seeds():
    path=ROOT/'reports'/'blind-protocol.json'
    if fingerprint(path)!=BLIND_PROTOCOL_SHA:raise RuntimeError('blind seed commitment changed')
    plan=json.loads(path.read_bytes())
    current=version()
    if plan['version']!=current:raise RuntimeError('different executable, rules, or controller')
    seed_base=b'Rift-final-blind-seeds-v1'+bytes.fromhex(current['rules'])
    seeds=[2_000_000+int.from_bytes(hashlib.sha256(seed_base+i.to_bytes(4,'little')).digest()[:4],'little')%2_000_000_000 for i in range(100)]
    if seeds!=plan['seeds'] or len(set(seeds))!=100:raise RuntimeError('seed generation differs')
    return seeds
def main():
    ap=argparse.ArgumentParser()
    ap.add_argument('suite',choices=['dev','holdout','ordered','lane','motion','blind'])
    ap.add_argument('--input',choices=['reference','fixed'],default='reference')
    ap.add_argument('--label',required=True)
    ap.add_argument('--concurrency',type=int,default=3)
    ap.add_argument('--workers',type=int,default=4)
    ap.add_argument('--resume',action='store_true',help='resume only complete input files of the same release')
    opt=ap.parse_args()
    if not opt.label.replace('-','').isalnum():ap.error('invalid label')
    seeds=list(range(7001,7021)) if opt.suite=='dev' else list(range(91001,91101))
    if opt.suite in ('ordered','lane','motion'):
        protocol=ROOT/'reports'/'order-protocol.json'
        if fingerprint(protocol)!=ORDER_PROTOCOL_SHA:ap.error('predeclared protocol changed')
        plan=json.loads(protocol.read_bytes())
        if opt.input!=plan['input']:ap.error('record the existing controller only')
        if version()['rules']==plan['previous_release']:ap.error('expected corrected release')
        if any(version()['files'][key]!=value for key,value in plan['controller_files'].items()):
            ap.error('control input source has changed')
        seeds=plan['holdout']
        if len(set(seeds))!=100 or set(seeds).intersection(plan['dev']+plan['original_holdout']):
            ap.error('invalid held-out samples')
    if opt.suite in ('lane','motion'):
        prereg=ROOT/'reports'/'lane-protocol.json'
        if fingerprint(prereg)!=LANE_PROTOCOL_SHA:ap.error('documented source scope changed')
        note=json.loads(prereg.read_bytes())
        if note['before']==version()['rules'] or note['holdout']!=seeds or note['limit']!=fixed_inputs.CAP or note.get('tick_ms')!=fixed_inputs.TICK_MS:
            ap.error('must replay the identical complete sample after the isolated rule fixes')
    if opt.suite=='motion':
        motion=ROOT/'reports'/'movement-protocol.json'
        if fingerprint(motion)!=MOTION_PROTOCOL_SHA:ap.error('movement protocol changed')
        scope=json.loads(motion.read_bytes())
        if scope['before']==version()['rules'] or scope['holdout']!=seeds or scope['lane_check']!=LANE_PROTOCOL_SHA:
            ap.error('movement rules require identical openings')
    if opt.suite=='blind':
        if opt.input!='reference':ap.error('blind tests use only the supplied controller')
        seeds=blind_seeds()
    folder=ROOT/'reports'/opt.label
    subprocess.run([sys.executable,'-B',str(ROOT/'tools/storage.py'),'--check-gb','0.6'],check=True)
    folder.mkdir(parents=True,exist_ok=True)
    run=dict(version=version(),input=opt.input,suite=opt.suite,seeds=seeds,cap=fixed_inputs.CAP,tick_ms=fixed_inputs.TICK_MS)
    if opt.suite in ('ordered','lane','motion'):run['protocol']=ORDER_PROTOCOL_SHA
    if opt.suite in ('lane','motion'):run['lane_check']=LANE_PROTOCOL_SHA
    if opt.suite=='motion':run['motion_check']=MOTION_PROTOCOL_SHA
    if opt.suite=='blind':run['blind_protocol']=BLIND_PROTOCOL_SHA
    record=folder/'declaration.json'
    if record.exists():
        if not opt.resume or json.loads(record.read_bytes())!=run:
            raise SystemExit('This run name already exists. Evidence was left intact.')
    else:atomic_report(record,run)
    t=time.perf_counter()
    jobs=[];results=[];start=timestamp()
    progress=folder/'progress.json'
    previous=json.loads(progress.read_bytes())['results'] if opt.resume and progress.exists() else []
    for seed in seeds:
        existing=next((row for row in previous if row['seed']==seed),None)
        if existing and (folder/f'{seed}.rift').exists():
            if 'error' in existing:raise RuntimeError('cannot discard a recorded failure')
            results.append(existing)
        else:jobs.append(seed)
    print('declaration',record.name,run['version']['rules'][:16],opt.input,'jobs',len(jobs),flush=True)
    if opt.input=='reference':
        with ThreadPoolExecutor(max_workers=opt.concurrency) as pool:
            futures=[pool.submit(controller_games.sample,seed,folder) for seed in jobs]
            for f in as_completed(futures):
                result=f.result()
                results.append(result)
                results.sort(key=lambda r:seeds.index(r['seed']))
                atomic_report(progress,dict(start=start,results=results))
                print(len(results),result['seed'],result.get('winner'),result.get('tick'),result.get('error','')[-95:],flush=True)
    else:
        fixed_inputs.generate(folder,jobs)
    if version()!=run['version']:raise RuntimeError('engine changed during the run')
    paths=[folder/f'{seed}.rift' for seed in seeds]
    if not all(p.exists() for p in paths):raise RuntimeError('a declared match has no tape')
    native=audit(paths,opt.workers)
    atomic_report(folder/'native.json',native)
    checks=native['results']
    if native['rules']!=run['version']['rules']:raise RuntimeError('rules mismatch')
    ok=len(checks)==len(seeds) and all(row.get('nexus_event') and row.get('tick',0)<=fixed_inputs.CAP and
        row.get('replay_equal') and not row.get('truncated') and row.get('dual_ticks',0)>0 for row in checks)
    if opt.input=='reference':
        ok=ok and all(r.get('hash')==c.get('hash') and r.get('winner')==c.get('winner') and r['tick']==c.get('tick')
                      for r,c in zip(results,checks,strict=True))
    final=dict(start=start,end=timestamp(),elapsed_s=time.perf_counter()-t,passed=ok,completed=native['completed'],
        timeouts=native['timeouts'],errors=native['failures'],seeds=len(seeds),rules=native['rules'],input=opt.input,
        native_pid=native['pid'],native_workers=opt.workers,native_peak=native['peak_rss'],native_seconds=native['wall_s'],
        replays=native['replays'],distinct_combat=native['distinct_contact_hashes'],
        contacts=sum(c.get('hits',0) for c in checks),cross_checks=sum(c.get('validated_wasm_checkpoints',0) for c in checks),
        command_count=sum(c.get('commands',0) for c in checks))
    atomic_report(folder/'summary.json',final)
    print(json.dumps(final),flush=True)
    if not ok:raise SystemExit(1)
if __name__=='__main__':main()
