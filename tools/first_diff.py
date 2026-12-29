"""Diagnose the first cross-backend divergence without modifying either tape.

Use only with local trusted .rift recordings from the same ruleset. Each
endpoint replays admitted inputs with no reference controller in the process.
"""
from pathlib import Path
import json,subprocess,argparse
from acceptance import atomic_report
from fixed_inputs import CAP,ticks
BASE=Path(__file__).resolve().parents[1]
def version():return json.loads((BASE/'play/version.json').read_bytes())

def first(a,b,path=''):
    if isinstance(a,dict) and isinstance(b,dict):
        for key in sorted(set(a)|set(b)):
            diff=first(a.get(key),b.get(key),path+'.'+key)
            if diff:return diff
    elif isinstance(a,list) and isinstance(b,list):
        for k,(u,v) in enumerate(zip(a,b)):
            diff=first(u,v,path+'['+str(k)+']')
            if diff:return diff
        if len(a)!=len(b):return dict(field=path+'.length',native=len(a),wasm=len(b))
    elif a!=b:return dict(field=path.lstrip('.'),native=a,wasm=b)
    return None

class Stream:
    def __init__(self,wasm):
        args=['node.exe','reference/stream.cjs'] if wasm else [str(BASE/'target/release/sim-host.exe'),'json']
        self.p=subprocess.Popen(args,cwd=BASE,stdin=subprocess.PIPE,stdout=subprocess.PIPE,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
        self.route=None
    def call(self,op,**params):
        row=dict(op=op,**params)
        if self.route:row['route']=self.route
        self.p.stdin.write(json.dumps(row,allow_nan=False,separators=(',',':')).encode('utf8')+b'\n')
        self.p.stdin.flush()
        raw=self.p.stdout.readline()
        if not raw:raise RuntimeError('Diagnostic process terminated')
        v=json.loads(raw)
        if 'error'in v:raise RuntimeError(str(row)[:500]+' '+v['error'])
        return v
    def restart(self,tape):
        if self.route:self.call('close')
        self.route=None
        self.route=self.call('create',seed=tape['seed'],map=tape['map'],roster=tape['roster'],limit=tape['limit'],record=True)['route']
        self.tape=tape
        self.tick=0
        self.cursor=0
        self.call('trace')
    def step(self,end):
        n=end-self.tick
        while n:
            m=self.call('step',ticks=min(n,3600))
            if m['tick']<=self.tick:raise RuntimeError('terminal before intended comparison at '+str(self.tick))
            self.tick=m['tick']
            n=end-self.tick
    def advance(self,until):
        rows=self.tape['commands']
        limit=until+int(until==self.tape['until'])
        while self.cursor<len(rows) and rows[self.cursor]['submitted']<limit:
            c=rows[self.cursor]
            self.step(c['submitted'])
            self.call('submit',**{k:c[k]for k in ('tick','seq','seat','kind')})
            self.cursor+=1
        self.step(until)
        return dict(hash=bytes(self.call('replay_digest')['hash']).hex(),trace=self.call('trace'))
    def close(self):
        self.p.stdin.close()
        try:self.p.wait(5)
        except subprocess.TimeoutExpired:
            self.p.kill()
            self.p.wait()
        self.p.stdout.close()
    def __enter__(self):return self
    def __exit__(self,*args):self.close()

def explain(x,y):
    # Compare visible entities by their world slot and generation.
    first_event=None
    for seat in (0,5):
        a=x.call('observe',seat=seat);b=y.call('observe',seat=seat)
        def index(view):return {(u['id']['slot'],u['id']['generation']):u for u in view['units']}
        left=index(a);right=index(b)
        for name in sorted(set(left)|set(right)):
            if name not in left or name not in right:
                return dict(seat=seat,entity=name,field='present',native=name in left,wasm=name in right)
            d=first(left[name],right[name])
            if d:return dict(seat=seat,entity=name,**d)
        if not first_event:
            first_event=first(a['events'],b['events'],'events')
            if first_event:first_event['seat']=seat
    for seat in range(10):
        a=x.call('observe',seat=seat,after=2**53-1)['me']
        b=y.call('observe',seat=seat,after=2**53-1)['me']
        d=first(a,b,'me')
        if d:return dict(seat=seat,entity=a['id'],**d)
    return first_event or dict(field='internal state or resolved contact only')

def compare(tapes):
    current=version()
    for v in tapes:
        if (v.get('version')!=3 or v.get('digest_version')!=current['formats']['replay_digest'] or v.get('r')!=current['release']['r']
                or bytes(v['rules_fingerprint']).hex()!=current['rules_fingerprint'] or not (0<v['until']<=CAP)):
            raise ValueError('Unsupported recording version, rules or duration')
        ts=[c['submitted'] for c in v['commands']]
        if any(type(t)!=int or t<0 or t>v['until'] for t in ts) or ts!=sorted(ts):raise ValueError('command ordering')
    if tapes[0]['seed']!=tapes[1]['seed']:raise ValueError('different seeds')
    until=min(t['until'] for t in tapes)
    result=dict(seed=tapes[0]['seed'],rules=current['rules_fingerprint'],limit=until)
    with Stream(False) as x,Stream(True) as y:
        left,right=x,y
        def restart():
            for pipe,t in zip((left,right),tapes):pipe.restart(t)
        restart()
        low=0
        while low<until:
            high=min(until,low+ticks(30000))
            a,b=left.advance(high),right.advance(high)
            if a!=b:break
            low=high
        if low==until:
            if tapes[0]['until']!=tapes[1]['until']:raise ValueError('matching prefix but different lengths')
            for t,q in zip(tapes,(a,b)):
                if t.get('hash') and t['hash']!=q['hash']:raise ValueError('Both backends agreed but did not reproduce the recorded hash')
            return dict(**result,match=True,final=a)
        # Replay one tick at a time inside the earliest failing interval.
        # This also catches a transient mismatch that resolves before its end.
        restart()
        left.advance(low);right.advance(low)
        for t in range(low,high):
            a,b=left.advance(t+1),right.advance(t+1)
            if a==b:continue
            return dict(**result,match=False,tick=t,after_tick=t+1,detail=explain(x,y),
                orders=[[c for c in tape['commands'] if c['submitted']==t or c['tick']==t]for tape in tapes],
                native=a,wasm=b)
        raise AssertionError('The first mismatching checkpoint did not reproduce at tick resolution')
def main():
    p=argparse.ArgumentParser()
    p.add_argument('native',nargs='?',type=Path)
    p.add_argument('wasm',nargs='?',type=Path)
    p.add_argument('--self-test',action='store_true')
    p.add_argument('--out',type=Path,default=BASE/'reports'/'first-difference.json')
    args=p.parse_args()
    if args.self_test:
        def fixture(kind):
            m=version()
            return dict(seed=4242,rules_fingerprint=list(bytes.fromhex(m['rules_fingerprint'])),version=3,until=145,
                 digest_version=m['formats']['replay_digest'],r=m['release']['r'],map='Rift',limit=CAP,roster=m['roster'],
                 commands=[dict(submitted=15,tick=15,seat=0,seq=1,kind=kind)])
        same=fixture('Stop')
        changed=fixture(dict(Move={'x':0,'y':0}))
        assert compare([same,same])['match']
        row=compare([same,changed])
        assert not row['match'] and row['tick']==15 and 'entity'in row['detail'],row
        row['synthetic']=True
        args.out=BASE/'reports/diagnostic-self-test.json'
    else:
        if not args.native:p.error('Supply a .rift recording or --self-test')
        if args.out.resolve() in {args.native.resolve(),(args.wasm or args.native).resolve()}:p.error('cannot overwrite input')
        row=compare([json.loads(x.read_bytes())for x in (args.native,args.wasm or args.native)])
    atomic_report(args.out,row)
    print({k:row[k] for k in ('seed','match','tick','detail')if k in row})
    if not args.self_test and not row['match']:raise SystemExit(1)
if __name__=='__main__':main()
