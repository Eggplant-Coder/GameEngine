"""Two identically configured champions cross attack range at equal speed."""
from pathlib import Path
import sys,json,argparse
ENG=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ENG/'python'))
from rift import Host,SCHEMA
from multiplay import atomic_report

def measure(exe=None):
    with Host(2,exe) as h:
        results=[]
        for i,name in enumerate(SCHEMA['champions']):
            w=h.create([7740],map_name='Fixture',roster=[i]*10)[0]
            started=h.observe([w])
            pair=[2,7]
            a,b=[(float(started.seats[0,k]['x']),float(started.seats[0,k]['y']))for k in pair]
            assert a[0]==-b[0] and a[1]==b[1]==0
            cmd=[w.command(2,'AttackMove',point=b),w.command(7,'AttackMove',point=a)]
            batch=h.step_ticks([w],720,[cmd])
            first={}
            for team in pair:
                for event in batch.since(0,team):
                    if int(event['kind'])==SCHEMA['events'].index('Basic') and event['source'] in pair:
                        first.setdefault(int(event['source']),int(event['tick']))
            assert len(first)==2
            x,y=(float(batch.seats[0,k]['x'])for k in pair)
            row=dict(champion=name,blue=first[2],red=first[7],offset=x+y)
            results.append(row)
            h.release(w)
        return dict(seed=7740,worlds=len(results),pid=h.pid,rules=h.rules.hex(),results=results,
                    simultaneous=sum(v['red']==v['blue'] for v in results))
if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('--exe',type=Path)
    p.add_argument('--out',type=Path,default=ENG/'reports/mirror-attacks.json')
    args=p.parse_args()
    out=measure(args.exe)
    atomic_report(args.out,out)
    print(out)
    if out['simultaneous']!=out['worlds']:raise SystemExit(1)
