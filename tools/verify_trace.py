"""Cross-check every committed tick with no controllers or steering logic loaded."""
from concurrent.futures import ThreadPoolExecutor,as_completed
import argparse,json,hashlib,time,os,subprocess
from pathlib import Path
from acceptance import atomic_report,version,timestamp
ENGINE=Path(__file__).resolve().parents[1]

def verify(tape,control):
    seed=control['seed']
    result=subprocess.run(['node.exe' if os.name=='nt' else 'node','reference/trace.cjs',str(tape)],
         cwd=ENGINE,capture_output=True,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
    if result.returncode:
        return dict(seed=seed,error=result.stderr.decode('utf8','replace')[-1800:])
    measured=json.loads(result.stdout)
    if seed!=measured['seed']:return dict(seed=seed,error='Seed mismatch')
    last=0
    for i,(a,b) in enumerate(zip(control['trace_checks'],measured['trace_checks'],strict=True)):
        if a!=b:
            return dict(seed=seed,error='First unequal interval',index=i,from_tick=last,to_tick=a['ticks'],native=a,wasm=b)
        last=a['ticks']
    final=measured['tick_trace']
    if (final!=control['tick_trace'] or final['ticks']!=control['tick'] or final['contacts']!=control['hits']
            or final['ticks']!=last or final['ticks']<=0):
        return dict(seed=seed,error='Incomplete trace',native=control['tick_trace'],wasm=final)
    return dict(seed=seed,checkpoints=len(measured['trace_checks']),**final)

def run(folder,workers):
    folder=folder.resolve()
    before=version()
    plan=json.loads((folder/'declaration.json').read_bytes())
    if plan['input']!='reference' or plan['version']!=before:raise ValueError('Expected same version and recorded controls')
    native=json.loads((folder/'native.json').read_bytes())
    assert native['rules']==before['rules']
    assert plan['seeds']==[r['seed']for r in native['results']]
    tapes=[folder/f'{i}.rift' for i in plan['seeds']]
    if hashlib.sha256(b''.join(hashlib.sha256(p.read_bytes()).digest()for p in tapes)).hexdigest()!=native['input_digest']:
        raise ValueError('Input tape changed after native audit')
    output=folder/'tick-trace.json'
    report=dict(started=timestamp(),rules=native['rules'],input_digest=native['input_digest'],native_pid=native['pid'],
                script_sha256=hashlib.sha256((ENGINE/'reference/trace.cjs').read_bytes()).hexdigest(),
                jobs=workers,scheduled=len(tapes),results=[])
    start=time.perf_counter()
    rows=report['results']
    with ThreadPoolExecutor(max_workers=workers) as pool:
        futures=[pool.submit(verify,tape,c) for tape,c in zip(tapes,native['results'],strict=True)]
        for job in as_completed(futures):
            d=job.result()
            rows.append(d)
            rows.sort(key=lambda r:plan['seeds'].index(r['seed']))
            atomic_report(output,report)
            if 'error'in d or len(rows)%5==0:
                print(len(rows),d['seed'],d.get('error','trace ok'),flush=True)
    if version()!=before:raise RuntimeError('Version changed')
    valid=[r for r in rows if 'error' not in r]
    report.update(finished=timestamp(),seconds=time.perf_counter()-start,verified=len(valid),
        ticks=sum(r['ticks']for r in valid),contacts=sum(r['contacts'] for r in valid),
        events=[sum(r['events'][k] for r in valid) for k in (0,1)],
        checkpoints=sum(r['checkpoints'] for r in valid),passed=len(valid)==len(tapes)>0)
    atomic_report(output,report)
    print(json.dumps({k:v for k,v in report.items() if k!='results'}),flush=True)
    return report['passed']
if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('folder',type=Path)
    p.add_argument('--workers',type=int,default=3)
    opt=p.parse_args()
    if not run(opt.folder,opt.workers):raise SystemExit(1)
