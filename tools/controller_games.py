"""Development runs of the bundled, unmodified reference seats.

The individual offline players run only in the test suite. The product
batch scheduler is tested separately using one native MatchHost process.
"""
from concurrent.futures import ThreadPoolExecutor,as_completed
from pathlib import Path
import argparse,json,os,subprocess,time
BASE=Path(__file__).resolve().parents[1]

def sample(seed,folder):
    out=folder/f'{seed}.json'
    tape=folder/f'{seed}.rift'
    start=time.perf_counter()
    p=subprocess.run(['node.exe' if os.name=='nt' else 'node','reference/controller.cjs','3600','-1',str(out),str(seed),str(tape)],cwd=BASE,
        capture_output=True,encoding='utf8',errors='replace',creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
    if p.returncode:
        return dict(seed=seed,error=p.stderr[-1500:],tail=p.stdout[-500:])
    row=json.loads(out.read_bytes())
    return dict(seed=seed,tick=row['results'][-1]['tick'],winner=row['winner'],commands=sum(row['submitted']),
                rejected=row['rejected'],hash=row['hash'],seconds=round(time.perf_counter()-start,3),
                level=[v[3]for v in row['results'][-1]['seats']])
def main():
    p=argparse.ArgumentParser()
    p.add_argument('--threads',type=int,default=3)
    p.add_argument('--count',type=int,default=20)
    p.add_argument('--first',type=int,default=7001)
    p.add_argument('--folder',default='dev-games')
    args=p.parse_args()
    target=BASE/'reports'/args.folder
    target.mkdir(parents=True,exist_ok=True)
    with ThreadPoolExecutor(max_workers=args.threads) as pool:
        results=[]
        pending=[pool.submit(sample,args.first+i,target) for i in range(args.count)]
        for f in as_completed(pending):
            row=f.result();results.append(row)
            print(row['seed'],row.get('winner'),row.get('tick'),row.get('commands'),row.get('error','')[:135],flush=True)
            (target/'summary.json').write_text(json.dumps(sorted(results,key=lambda row:row['seed']),indent=2),encoding='utf8')
    print(len(results),'completed',sum(bool(v.get('winner'))for v in results),'wins',sum('error'in v for v in results),'errors')
if __name__=='__main__':main()
