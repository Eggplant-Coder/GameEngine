"""Run the release acceptance workloads sequentially on this computer.

No downloads or background services. Browser tests use a temporary headless
profile on the local machine. Timed groups are intentionally run in series.
"""
from pathlib import Path
from datetime import datetime,timezone
import argparse, hashlib, json, os, platform, subprocess, sys, time, winreg
import psutil
from acceptance import atomic_report,version
ROOT=Path(__file__).resolve().parents[1]
def at():return datetime.now(timezone.utc).isoformat(timespec='seconds')
def hardware():
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE,r'HARDWARE\DESCRIPTION\System\CentralProcessor\0') as key:
        cpu=winreg.QueryValueEx(key,'ProcessorNameString')[0]
    return dict(cpu=cpu.strip(),physical=psutil.cpu_count(logical=False),logical=psutil.cpu_count(),
          os=platform.platform(),memory=psutil.virtual_memory().total,python=platform.python_version())
def workloads(group,dev):
    if group=='throughput':
        for out,config in [
         ('throughput','--worlds 1 8 16 20 32 64 --warmup 65 --workers 4'),
         ('scaling','--worlds 20 --warmup 65 --workers 1 2 4 8'),
         ('late','--worlds 1 32 --warmup 900 --workers 4'),
         ('teamfight','--scenario Teamfight --worlds 1 32 --warmup 4 --workers 4'),
         ('barrage','--scenario Barrage --worlds 1 32 --warmup 4 --workers 4')]:
            yield out,'python/bench.py '+config+' --seconds 30 --repeat 3'
    if group=='phases':
        choice=json.loads((ROOT/'reports/phase-selection.json').read_bytes())
        if choice['rules']!=version()['rules'] or not choice['accepted']:
            raise ValueError('run tools/choose_phase.py first')
        file='reports/'+dev+'/'+str(choice['accepted'])+'.rift'
        if hashlib.sha256((ROOT/file).read_bytes()).hexdigest()!=choice['probes'][-1]['input']:
            raise ValueError('the selected development recording has changed')
        yield 'phases','tools/phase_bench.py '+file+' --repeat 3'
        yield 'phases-wasm','tools/phase_bench.py '+file+' --repeat 3 --wasm'
    if group=='resources':
        yield 'lifecycle-final','python/lifecycle.py --cycles 2000'
    if group=='headless':
        yield 'soak-headless','python/multiplay.py headless --worlds 32 --threads 4 --rate 1.06 --seconds 1800'
    if group=='watch':
        yield 'soak-watch','tools/watch_bench.py --worlds 32 --threads 4 --rate 1.06 --seconds 1800 --reconnect'
    if group=='startup':
        yield 'startup','tools/startup.py'
    if group=='display':
        yield 'display-wasm','tools/display_bench.py --seconds 60'
        yield 'display-native','tools/display_bench.py --native --seconds 60 --rate 1.06'
def main():
    groups=['throughput','resources','phases','headless','watch','startup','display']
    p=argparse.ArgumentParser()
    p.add_argument('group',choices=groups+['all'])
    p.add_argument('--dir',type=Path,default=ROOT/'reports')
    p.add_argument('--dev',default='v3-dev')
    args=p.parse_args()
    out=args.dir.resolve()
    if not out.is_relative_to(ROOT/'reports'):p.error('Use a directory within engine/reports')
    if not args.dev.replace('-','').isalnum():p.error('invalid recording set')
    out.mkdir(parents=True,exist_ok=True)
    py=[sys.executable,'-B','-X','utf8']
    env=dict(os.environ,CARGO_HOME=str(ROOT/'.cargo-cache'),CARGO_INCREMENTAL='0')
    env['PATH']=str(Path.home()/'.cargo'/'bin')+os.pathsep+env['PATH']
    opts=dict(cwd=ROOT,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0),env=env)
    subprocess.run(py+['../tools/storage.py','--check-gb','0.6'],check=True,**opts)
    initial=version()
    failures=[]
    for group in (groups if args.group=='all'else [args.group]):
        log=out/('run-'+group+'.json')
        doc=dict(group=group,start=at(),hardware=hardware(),version=initial,tasks=[])
        atomic_report(log,doc)
        def execute(name,command,capture=False):
            t=time.perf_counter()
            f=out/(name+'.json')
            print(at(),name,flush=True)
            job=dict(name=name,start=at(),arguments=[Path(command[0]).name,*command[1:]])
            r=subprocess.run(command,stdout=subprocess.PIPE if capture else None,**opts)
            if not r.returncode and capture:atomic_report(f,json.loads(r.stdout))
            job.update(exit=r.returncode,elapsed=time.perf_counter()-t)
            if not r.returncode and f.is_file():job['sha256']=hashlib.sha256(f.read_bytes()).hexdigest()
            else:failures.append(name)
            doc['tasks'].append(job)
            atomic_report(log,doc)
        if group=='resources':
            execute('catalog-bench',['cargo.exe','run','--release','--locked','--offline','-q','-p','sim-core','--example','catalog_bench'],True)
        for name,params in workloads(group,args.dev):
            execute(name,py+params.split()+['--out',str(out/(name+'.json'))])
        if version()!=initial:raise RuntimeError('release changed during measurement')
        doc.update(finished=at(),passed=all(v['exit']==0 and 'sha256' in v for v in doc['tasks']))
        atomic_report(log,doc)
    if failures:raise SystemExit('Workloads that require investigation: '+', '.join(failures))
if __name__=='__main__':main()
