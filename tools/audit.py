"""Verify a folder of time-stamped local player tapes on a single native host."""
from __future__ import annotations
import json,os,sys,argparse,subprocess,time,hashlib
from pathlib import Path
import psutil
ENGINE=Path(__file__).resolve().parents[1]
EXE=ENGINE/'target/release'/('sim-host.exe' if os.name=='nt' else 'sim-host')
def audit(paths,threads=4,*,executable=EXE):
    if not paths:raise ValueError('empty input list')
    args=[str(executable),'audit',str(threads),*map(str,paths)]
    start=time.perf_counter()
    p=subprocess.Popen(args,cwd=ENGINE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
    proc=psutil.Process(p.pid)
    peak=0
    while True:
        try:
            m=proc.memory_info();peak=max(peak,getattr(m,'peak_wset',m.rss))
        except psutil.NoSuchProcess:pass
        try:
            data,errors=p.communicate(timeout=.25)
            break
        except subprocess.TimeoutExpired:continue
    if not data:raise RuntimeError(errors.decode('utf8','replace'))
    result=json.loads(data)
    rows=result['results']
    result.update(peak_rss=peak,check_seconds=time.perf_counter()-start,returncode=p.returncode,
        input_digest=hashlib.sha256(b''.join(hashlib.sha256(Path(p).read_bytes()).digest()for p in paths)).hexdigest(),
        completed=sum(bool(r.get('nexus_event')) for r in rows),timeouts=sum(bool(r.get('truncated')) for r in rows),
        replays=sum(bool(r.get('replay_equal'))for r in rows),failures=sum('error'in r for r in rows),
        distinct_contact_hashes=len({r.get('contact_sha256')for r in rows if r.get('contact_sha256')}))
    for r in rows:
        if 'error'in r or r.get('truncated'):print(r['seed'],r.get('error','time limit'),flush=True)
    print('verified',p.pid,'worlds',len(rows),'finished',result['completed'],'timeouts',result['timeouts'],
          'errors',result['failures'],'replays',result['replays'],'combat timelines',result['distinct_contact_hashes'],
          'elapsed',round(result['wall_s'],2),'peak MB',round(peak*1e-6,1),flush=True)
    return result
if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('folder',type=Path)
    parser.add_argument('--threads',type=int,default=4)
    parser.add_argument('--out',type=Path)
    args=parser.parse_args()
    files=sorted(args.folder.resolve().glob('*.rift'))
    doc=audit(files,args.threads)
    (args.out or args.folder/'native.json').write_text(json.dumps(doc,indent=2)+'\n',encoding='utf8')
    if doc['failures']:raise SystemExit(1)
