"""Development-only paired run between two installed native revisions.

Use the same admitted orders up to the first different publicly visible
result. The recorded tape stays unmodified. This is not a replay pass.
"""
import json,hashlib,argparse
from pathlib import Path
from phase_bench import order,Host,SCHEMA,ENGINE,ALL
from multiplay import atomic_report
from first_diff import first

def record(row):
    return {k:row[k].tolist()for k in row.dtype.names}
def find(a,b):
    for name in ('events','seats','units','missiles','areas','ghosts'):
        lhs=getattr(a,name).reshape(-1);rhs=getattr(b,name).reshape(-1)
        if lhs.tobytes()==rhs.tobytes():continue
        for i in range(min(len(lhs),len(rhs))):
            x,y=record(lhs[i]),record(rhs[i])
            if x!=y:
                detail=first(x,y)
                if name=='events':
                    for row in (x,y):row['kind_name']=SCHEMA['events'][row['kind']]
                return dict(table=name,index=i,field=detail['field'],previous=x,corrected=y)
        i=min(len(lhs),len(rhs))
        def first_missing(rows):
            if i>=len(rows):return None
            v=record(rows[i])
            if name=='events':v['kind_name']=SCHEMA['events'][v['kind']]
            return v
        return dict(table=name,field='count',index=i,previous=len(lhs),corrected=len(rhs),
               previous_record=first_missing(lhs),corrected_record=first_missing(rhs))
    return None

def probe(p,old,new):
    raw=p.read_bytes()
    tape=json.loads(raw)
    seed=tape['seed']
    assert 7001<=seed<=7020,'use development data only'
    cmds=tape['commands']
    def trial(limit,single_from):
        with Host(1,old) as x,Host(1,new) as y:
            assert list(x.rules)==tape['rules'] and x.rules!=y.rules
            a=x.create([seed],roster=tape.get('roster'))[0]; b=y.create([seed],roster=tape.get('roster'))[0]
            info=dict(before=x.rules.hex(),after=y.rules.hex(),fingerprint=hashlib.sha256(raw).hexdigest(),seed=seed)
            cursor=0
            while a.tick<limit:
                t=a.tick
                start=cursor
                while cursor<len(cmds) and cmds[cursor]['submitted']==t:cursor+=1
                n=min(limit-t,1 if t>=single_from else 60)
                if cursor<len(cmds):n=min(n,cmds[cursor]['submitted']-t)
                if t<single_from:n=min(n,single_from-t)
                def play(host,w):
                    return host.step_ticks([w],n,[[order(w,c) for c in cmds[start:cursor]]],mask=ALL)
                left=play(x,a);right=play(y,b)
                assert not left.dropped and not right.dropped
                delta=find(left,right)
                if delta or a.tick!=b.tick:
                    return dict(**info,start=t,end=a.tick,first=delta,orders=cursor,recent=cmds[max(0,cursor-5):cursor])
            return dict(**info,end=a.tick,orders=cursor,first=None)
    window=trial(tape['until'],tape['until'])
    if not window['first']:return window
    result=trial(window['end'],window['start'])
    assert result['end']==result['start']+1 and result['first']
    return result

if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('--old',type=Path,default=ENGINE/'target/release/sim-host.exe')
    p.add_argument('--new',type=Path,default=ENGINE/'target/debug/sim-host.exe')
    p.add_argument('--seed',type=int,default=7001)
    revision=p.add_mutually_exclusive_group()
    revision.add_argument('--lane',action='store_true',help='compare fixed-wave candidate with the previous development recordings')
    revision.add_argument('--movement',action='store_true',help='compare start-of-phase movement sampling against the previous recordings')
    args=p.parse_args()
    directory='v2-dev' if args.movement else 'v1-dev' if args.lane else 'release-dev'
    result=probe(ENGINE/'reports'/directory/(str(args.seed)+'.rift'),args.old,args.new)
    print(result,flush=True)
    name='motion-delta-' if args.movement else 'lane-delta-' if args.lane else 'order-delta-'
    atomic_report(ENGINE/'reports'/(name+str(args.seed)+'.json'),result)
