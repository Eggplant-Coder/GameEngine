"""Profile a complete recorded match through the native Python batch API.

Admission ticks and sequence gaps are preserved, including between decision
boundaries. Classification and SHA-256 validation are outside measured calls.
No tactical decisions or control code is run.
"""
from pathlib import Path
import argparse,json,sys,time,subprocess,os
import numpy as np
ENGINE=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ENGINE/'python'))
from rift import Host, SCHEMA, ALL
from multiplay import atomic_report
from bench import percentiles
def xy(p):return (p['x'],p['y'])
def ref(entity):return (entity['slot'],entity['generation'])if entity else None
def order(w,c):
    kind=c['kind']
    op,x=next(iter(kind.items())) if isinstance(kind,dict) else (kind,None)
    spec={}
    if op in ('Move','AttackMove','Ward','Flash','Heal'):spec=dict(point=xy(x))
    elif op in ('Smite','Attack'):spec=dict(target=ref(x))
    elif op in ('Learn','Sell'):spec=dict(slot=x)
    elif op=='Buy':spec=dict(item=x)
    elif op=='Cast':spec=dict(slot=x['slot'],point=xy(x['point']),target=ref(x['target']))
    elif op=='UseItem':spec=dict(slot=x['slot'],point=xy(x['point']))
    elif op not in ('Stop','Recall','Hold'):raise ValueError(op)
    w.seq[c['seat']]=c['seq']-1
    return w.command(c['seat'],op,tick=c['tick'],**spec)
def start_recorded(h,tape):
    h.player_data()
    if (tape.get('version')!=3 or tape.get('digest_version')!=1 or tape.get('r')!=h.release_version['r']
            or bytes(tape.get('rules_fingerprint',[])).hex()!=h.rules_fingerprint):
        raise ValueError('Incompatible replay format or rules')
    w=h.create([tape['seed']],roster=tape['roster'],map_name=tape['map'],limit_ms=tape['limit']*h.tick_ms)[0]
    h.record(w)
    return w

def finish_recorded(h,w,tape,cursor):
    tail=tape['commands'][cursor:]
    if w.tick!=tape['until'] or any(c['submitted']!=w.tick for c in tail):
        raise ValueError('Replay timing mismatch')
    if tail:
        h.submit([w],[[order(w,c) for c in tail]])
    actual=h.recording_digest(w)
    if actual!=tape['hash']:
        raise ValueError('Replay digest mismatch')
    return actual

def profile(tape):
    cmds=tape['commands']
    checks={c['tick']:c['hash'] for c in tape.get('checks',[])}
    cursor=0;rate=0;rows=[];dropped=0
    geo=json.loads((ENGINE/'content/geometry.json').read_bytes())
    camps={v['id']:xy(v['members'][0]['pos']) for v in geo['camps'] if v['id'] in ('baron','dragon')}
    pit_areas=np.asarray(list(camps.values()))
    victory=tape['until']
    with Host(4) as h:
        w=start_recorded(h,tape)
        def ticks(seconds):return h.ticks_for_ms(seconds*1000)
        boundaries=iter(sorted(checks))
        checkpoint=next(boundaries,victory)
        while w.tick<victory:
            t=w.tick
            until=min(victory,t+4,checkpoint)
            if t<victory-ticks(60):until=min(until,victory-ticks(60))
            orders=[]
            started=time.perf_counter_ns()
            while cursor<len(cmds) and cmds[cursor]['submitted']==t:
                orders.append(order(w,cmds[cursor]))
                cursor+=1
            if cursor<len(cmds):until=min(until,cmds[cursor]['submitted'])
            raw=h.step_ticks([w],until-t,[orders],mask=ALL)
            rate+=float(np.sum(raw.seats['hp'])+np.sum(raw.units['x'],dtype=np.float64))
            elapsed=time.perf_counter_ns()-started
            if w.tick!=until or not np.isfinite(rate):raise ValueError((t,until,w.tick))
            dropped+=raw.dropped
            if w.tick in checks:
                assert h.recording_digest(w)==checks[w.tick],w.tick
                checkpoint=next(boundaries,victory)
            sx=raw.seats[0]
            positions=np.stack((sx['x'],sx['y']),axis=-1)
            near=np.linalg.norm(positions[None,:,:]-pit_areas[:,None,:],axis=2)<=1600
            present=near & (sx['hp']>0)[None,:]
            contested=(present[:,:5].any(axis=1)&present[:,5:].any(axis=1))
            units=raw.units
            bosses=units[(units['monster']>=12)&(units['monster']<22)&(units['hp']<units['max_hp'])&(units['hp']>0)]
            combat=False
            if len(bosses) and contested.any():
                loc=np.stack((bosses['x'],bosses['y']),axis=-1)
                combat=bool((np.linalg.norm(loc[None,:,:]-pit_areas[contested,None,:],axis=2)<1400).any())
            rows.append((t,until-t,elapsed,int(raw.results[0]['step_ns']),int(raw.results[0]['encode_ns']),
                     len(raw.events),len(raw.units),len(raw.missiles),int(combat)))
        finish_recorded(h,w,tape,cursor)
        assert not dropped
        data=np.asarray(rows,dtype='int64')
        def stage(which):
            idx=data[which]
            if not len(idx):return None
            ns=int(idx[:,2].sum())
            return dict(requests=len(idx),ticks=int(idx[:,1].sum()),exchange_s=ns/1e9,
              ticks_s=round(float(idx[:,1].sum())*1e9/ns,2),batch_ms=percentiles(idx[:,2]),
              step_ms=percentiles(idx[:,3]),encode_ms=percentiles(idx[:,4]),
              team_event_rows=int(idx[:,5].sum()),max_visible_rows=int(idx[:,6].max()),
              max_visible_shots=int(idx[:,7].max()),first_tick=int(idx[0,0]),last_tick=int(idx[-1,0]+idx[-1,1]))
        t=data[:,0]
        contested=data[:,8]!=0
        encounter=None
        if np.any(contested):
            start=max(0,min(victory-ticks(60),int(t[contested][0])-ticks(30)))
            encounter=stage((t>=start)&(t<start+ticks(60)))
        return dict(seed=tape['seed'],rules=h.rules_fingerprint,pid=h.pid,winner=tape.get('winner'),tick=w.tick,
           hash=tape['hash'],verified=len(checks),lost=dropped,read_checksum=rate,commands=len(cmds),
           opening=stage(t<ticks(180)),middle=stage((t>=ticks(900))&(t<ticks(1200))),
           contested=stage(contested),encounter=encounter,finish=stage(t>=victory-ticks(60)),whole=stage(t>=0),usage=h.inspect(w))
if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('tape',type=Path)
    p.add_argument('--wasm',action='store_true')
    p.add_argument('--repeat',type=int,default=3)
    p.add_argument('--out',type=Path,default=ENGINE/'reports'/'phases.json')
    args=p.parse_args()
    tape=json.loads(args.tape.read_bytes());results=[]
    for i in range(args.repeat):
        if args.wasm:
            result=json.loads(subprocess.check_output(['node.exe' if os.name=='nt'else 'node','reference/phases.cjs',
               str(args.tape.resolve())],cwd=ENGINE,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0)))
        else:result=profile(tape)
        results.append(result)
        atomic_report(args.out,results)
        print('verified',result['seed'],result['tick'],result['verified'],'checks, contested ticks',
            (result['contested']or{}).get('ticks'),result['whole']['ticks_s'],'ticks/s',flush=True)
