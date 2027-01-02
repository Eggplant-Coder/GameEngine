"""V6/V7 equivalence and matched, host-only latency measurements.

Run with -B on local, immutable R006 packages and a replay manifest. No AI,
model, GUI, or separate observation request participates in the timed loop.
"""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import platform
from time import perf_counter_ns as ns

import numpy as np
import psutil

from trusted_bench import packages
from trusted_compare import load_cases, create, actions, feed

SIZES = ((12, 'top', (1,6)), (32, 'top', (1,6)),
         (32, 'bot', (0,4)), (32, 'blue', tuple(range(5))),
         (32, 'all', tuple(range(10))), (32, 'none', ()))
PUBLIC = ('heroes','self_state','skills','inventory','summoners','attack_target',
          'attack_target_mask','ally_r_ready','units','projectiles','areas',
          'units_start','units_count','projectiles_start','projectiles_count',
          'areas_start','areas_count','team_kills','kill_feed','kill_feed_count')
SHARED = ('seats','events','units','missiles','areas','receipts','ghosts')


def update(d, array):
    d.update(array.tobytes())


def same_world(old, new, ws, p, counts):
    # Keep all gameplay columns. New history intentionally differs for unseen
    # enemies. Score and the new feed are checked against the actual ledger.
    for key in SHARED:
        assert getattr(old,key).tobytes() == getattr(new,key).tobytes(), (key,ws[0].tick)
    expected_teams = old.teams.copy()
    if p.API_VERSION >= 3:
        # A003 publishes the draft at tick zero. Each V6 team's own half
        # gives the independent reference for previously unknown enemies.
        for side in (0, 1):
            enemy = slice(5, 10) if side == 0 else slice(0, 5)
            expected = expected_teams[:, side]['tab_champions'][:, enemy]
            other = old.teams[:, 1-side]['tab_champions'][:, enemy]
            np.copyto(expected, other, where=expected == np.iinfo(np.uint32).max)
    assert expected_teams.tobytes()==new.teams.tobytes()
    for k in old.results.dtype.names:
        if k not in ('step_ns','encode_ns'):
            assert np.array_equal(old.results[k],new.results[k]), k
    a,b=old.raw,new.raw
    for k in PUBLIC[1:-3]:
        assert np.array_equal(getattr(a,k),getattr(b,k)),k
    assert np.array_equal(a.heroes[:,:,:,29],b.heroes[:,:,:,34])
    visible=b.heroes[:,:,:,34]>0
    assert np.array_equal(a.heroes[:,:,:,:28][visible],b.heroes[:,:,:,:28][visible])
    assert not (b.heroes[:,:,:,32]*b.heroes[:,:,:,34]).any()
    assert np.array_equal(b.heroes[:,:,:,32],b.heroes[:,:,:,33]>0)
    assert np.array_equal(b.team_kills,old.teams[:,0]['kills'])
    for side in range(2):
        own=slice(side*5,side*5+5)
        assert np.array_equal(b.heroes[:,side,:5,28:32],new.raw.self_state[:,own,18:22])
        for j,name in enumerate(('kills','deaths','assists','cs')):
            prop=b.heroes[:,side,5:,28+j]
            live=visible[:,side,5:]
            gold=old.seats[:,slice(5-5*side,10-5*side)][name]
            assert np.array_equal(prop[live],gold[live])
            assert (prop<=gold).all()
    known=a.heroes[:,:,:,30]>0
    assert np.array_equal(a.heroes[:,:,:,31][known],b.heroes[:,:,:,35][known])
    assert np.array_equal(a.heroes[:,:,:,:3][known],b.heroes[:,:,:,:3][known])
    counts['views']+=len(ws)*10
    counts['historical']+=int(known.sum())
    counts['events']+=len(new.events)
    counts['units']+=len(new.units)
    counts['receipts']+=len(new.receipts)
    counts['notices']+=int(b.kill_feed_count.sum())
    if len(b.meta.deaths):
        for i,side in np.ndindex(b.meta.teams.shape):
            t=b.meta.teams[i,side]
            start=int(t['death_start'])
            for rec in b.meta.deaths[start:start+int(t['death_count'])]:
                e=new.events[rec['event_row']]
                assert e['kind']==5 and int(e['target'])==int(new.seats[i,int(rec['victim_seat'])]['id'])
                counts['death_receipts']+=1
                if rec['killer_seat']!=255:
                    contacts=b.kill_feed[i,:b.kill_feed_count[i]]
                    assert any(int(k['killer_seat'])==int(rec['killer_seat']) and
                               int(k['victim_seat'])==int(rec['victim_seat']) and
                               int(k['assist_mask'])==int(rec['assist_mask']) for k in contacts)
    if ws[0].tick % 320==0:
        for seat in (1,6):
            for i,o in enumerate(p.observe(seat=seat)):
                assert o['team_kills']==b.team_kills[i,[seat//5,1-seat//5]].tolist()
                assert len(o['kill_feed'])==b.kill_feed_count[i]
                assert 'death_id' not in json.dumps(o)


def verify(v6,v7,cases,threads,total,baseline):
    from collections import Counter
    counts=Counter()
    digest=hashlib.sha256()
    with v6[0].Host.published(threads) as a, v7[0].Host.published(threads) as b:
        x,y=create(a,cases),create(b,cases)
        p=v7[1].PlayerAdapter(b,y)
        for _ in range(total):
            old=a.step_ticks(x,4,actions(x,cases))
            new=b.step_ticks(y,4,actions(y,cases))
            feed(p,new,y)
            same_world(old,new,y,p,counts)
            for name in PUBLIC:
                update(digest,getattr(new.raw,name))
            update(digest,new.raw.meta.deaths)
        replays=[b.recording_digest(w) for w in y]
        assert replays==[a.recording_digest(w) for w in x]
        if baseline is not None:
            assert replays==baseline['replay']
        for w in y[:3]:
            s=b.snapshot(w)
            assert s[:4]==b'LS14'
            for other in [b.restore(s),b.replay(b.tape(w))]:
                assert b.digest(w)==b.digest(other)
                left,right=(b.observe([a]).raw for a in [w,other])
                for name in PUBLIC:
                    assert np.array_equal(getattr(left,name),getattr(right,name)),name
                b.release(other)
    return dict(counts=dict(counts),fingerprint=digest.hexdigest(),replays=replays)


def check_pairs(versions):
    for client,other in [versions,versions[::-1]]:
        try:
            with client[0].Host(1,other[0].ROOT/'play/sim-host.exe'):
                raise AssertionError('accepted incompatible LSB version')
        except client[0].EngineError:
            pass


def measure(pkg, name, args, n, scenario, seats, workers, round_no, cases):
    using=1023 if seats else 0
    source=pkg[0]
    data=[]
    work_hash=hashlib.sha256()
    with source.Host.published(workers) as h:
        assert h.info['workers']==workers
        ws=create(h,cases[:n])
        p=pkg[1].PlayerAdapter(h,ws)
        proc=psutil.Process(h.pid)
        for step in range(args.warm+args.steps):
            commands=actions(ws,cases)
            ipc=h._id
            rx=h.bytes_received
            start=ns()
            batch=h.step_ticks(ws,4,commands,mask=using)
            stepped=ns()
            feed(p,batch,ws)
            cached=ns()
            if using:
                obs=p.observe_raw()
                for s in seats:
                    side=s//5
                    _=(obs.self_state[:,s],obs.skills[:,s],obs.inventory[:,s],obs.summoners[:,s],
                       obs.attack_target[:,s],obs.attack_target_mask[:,s],obs.heroes[:,side],
                       obs.ally_r_ready[:,side],obs.units_start[:,side],obs.units_count[:,side],
                       obs.projectiles_start[:,side],obs.areas_start[:,side])
                    if name=='V7':
                        _=obs.kill_feed_count,obs.kill_feed,obs.team_kills
            end=ns()
            assert h._id-ipc==1 and not batch.dropped and (batch.results['advanced']==4).all()
            for key in ('events','receipts','unit_values','shot_values','area_values'):
                update(work_hash,batch._sections[key])
            if step<args.warm:
                continue
            merge=batch.merge
            data.append(dict(version=name,n=n,scenario=scenario,workers=workers,round=round_no,
                step=step+1, tick=ws[0].tick,ipc=h._id-ipc,rx=h.bytes_received-rx,
                total_ms=(end-start)/1e6,host_ms=(stepped-start)/1e6,
                workers_ms=int(merge['workers_ns'])/1e6,sim_ms=batch.results['step_ns'].mean()/1e6,
                encode_ms=batch.results['encode_ns'].mean()/1e6,
                merge_ms=sum(int(merge[k+'_ns']) for k in ('offset','prepare','write'))/1e6,
                pipe_ms=h.last_transport_ns/1e6,decode_ms=h.last_decode_ns/1e6,
                cache_ms=(cached-stepped)/1e6,read_ms=(end-cached)/1e6))
        peak=getattr(proc.memory_info(),'peak_wset',proc.memory_info().rss)
        for w in ws:
            work_hash.update(bytes.fromhex(h.recording_digest(w)))
        return data,peak,work_hash.hexdigest()


def save_csv(path,rows):
    with path.open('w',encoding='utf8',newline='') as f:
        writer=csv.DictWriter(f,fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)


def paired(args,versions,cases):
    """Alternate the first caller every step to limit changes in CPU clocks."""
    from contextlib import ExitStack
    for n,name,seats in SIZES:
        if name not in ('top','all','none'):
            continue
        mask=1023 if seats else 0
        for workers in args.workers:
            if name!='top' and workers!=12:
                continue
            sample=[]
            for cycle in range(args.rounds):
                with ExitStack() as stack:
                    arms=[]
                    for api,lib in versions:
                        h=stack.enter_context(api.Host.published(workers))
                        ws=create(h,cases[:n])
                        arms.append((h,ws,lib.PlayerAdapter(h,ws)))
                    for step in range(args.warm+args.steps):
                        row={'cycle':cycle+1, 'step':step+1,'first':6+(step+cycle)%2}
                        for index in (0,1) if row['first']==6 else (1,0):
                            h,ws,player=arms[index]
                            pre=actions(ws,cases[:n])
                            count=h._id
                            t0=ns()
                            b=h.step_ticks(ws,4,pre,mask=mask)
                            t1=ns()
                            feed(player,b,ws)
                            if seats:
                                obs=player.observe_raw()
                                for seat in seats:
                                    team=seat//5
                                    _=(obs.self_state[:,seat], obs.skills[:,seat],obs.inventory[:,seat],
                                       obs.summoners[:,seat],obs.attack_target[:,seat],obs.attack_target_mask[:,seat],
                                       obs.heroes[:,team],obs.ally_r_ready[:,team],obs.units_start[:,team],
                                       obs.units_count[:,team],obs.projectiles_start[:,team],obs.areas_start[:,team])
                                if index:
                                    _=(obs.kill_feed,obs.kill_feed_count,obs.team_kills)
                            elapsed=ns()-t0
                            assert h._id==count+1 and not b.dropped
                            key=('v6','v7')[index]
                            row[key+'_total']=elapsed/1e6
                            row[key+'_host']=(t1-t0)/1e6
                            row[key+'_worker']=float(b.merge['workers_ns'])/1e6
                            row[key+'_decode']=h.last_decode_ns/1e6
                            row[key+'_encode']=float(b.results['encode_ns'].mean())/1e6
                        if step>=args.warm:
                            row['delta']=row['v7_total']-row['v6_total']
                            sample.append(row)
                    digests=[[h.recording_digest(w) for w in ws] for h,ws,_ in arms]
                    assert digests[0]==digests[1]
            save_csv(args.out/f'paired-{n}-{name}-{workers}.csv',sample)
            print(n,name,workers,'V6/V7/median paired change (ms)',
                  *(round(float(np.median([r[k] for r in sample])),4)
                    for k in ('v6_total','v7_total','delta')),flush=True)


def main(args):
    out=args.out
    out.mkdir(parents=True,exist_ok=True)
    versions=[packages(root,'frozen_'+name) for root,name in [(args.old,'v6'),(args.new,'v7')]]
    assert [v[0].VERSION for v in versions]==[(3,0),(4,0)]
    cases=load_cases(args.cases,args.tapes,32,4*(args.steps+args.warm))
    check_pairs(versions)
    if args.mode=='paired':
        return paired(args,versions,cases)
    if args.mode=='check':
        baseline=json.loads(args.reference.read_bytes()) if args.reference else None
        all_runs={}
        for t in args.workers:
            result=verify(*versions,cases,t,args.steps+args.warm,baseline)
            if all_runs:
                assert result==next(iter(all_runs.values()))
            all_runs[t]=result
            print('equivalence',t,result['counts'],result['fingerprint'],flush=True)
        (out/'equivalence.json').write_text(json.dumps(all_runs,indent=2),encoding='utf8')
        return
    manifest=dict(system=platform.platform(),python=platform.python_version(),numpy=np.__version__,
                  warm=args.warm,steps=args.steps,rounds=args.rounds,versions=[])
    for api,adapter in versions:
        v=json.loads((api.ROOT/'play/version.json').read_bytes())
        manifest['versions'].append({k:v[k] for k in ('binary','version','wire','schema','rules_fingerprint')})
    (out/'env.json').write_text(json.dumps(manifest,indent=2),encoding='utf8')
    results=[]
    for n,key,seats in SIZES:
        for workers in args.workers:
            if key not in ('none','top') and workers!=12:
                continue
            samples=[[],[]]
            digest=None
            for cycle in range(args.rounds):
                for index in ((0,1) if cycle%2==0 else (1,0)):
                    tag=('V6','V7')[index]
                    rows,peak,found=measure(versions[index],tag,args,n,key,seats,workers,cycle+1,cases)
                    if digest and digest!=found:
                        raise RuntimeError('replay, receipt or world workload mismatch')
                    digest=found
                    for row in rows:
                        row.update(peak_host_bytes=peak,workload=digest)
                    samples[index].extend(rows)
            save_csv(out/f'{n}-{key}-{workers}.csv',samples[0]+samples[1])
            summary=dict(n=n,scenario=key,workers=workers,views=n*len(seats),workload=digest)
            for tag,records in zip(('v6','v7'),samples):
                for k in records[0]:
                    if k.endswith('_ms') or k=='rx':
                        a=np.array([r[k]for r in records])
                        summary[tag+'_'+k+'_mean']=float(a.mean())
                        for q in (50,95):
                            summary[tag+'_'+k+'_p'+str(q)]=float(np.percentile(a,q))
                summary[tag+'_peak_bytes']=max(r['peak_host_bytes'] for r in records)
                summary[tag+'_round_p50']='/'.join(f"{np.median([r['total_ms'] for r in records if r['round']==j+1]):.3f}" for j in range(args.rounds))
                summary[tag+'_world_ticks_s']=n*4000/summary[tag+'_total_ms_mean']
            results.append(summary)
            save_csv(out/'summary.csv',results)
            print(n,key,workers,'P50',summary['v6_total_ms_p50'],summary['v7_total_ms_p50'],flush=True)


if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('mode',choices=('check','bench','paired'))
    for k in ('old','new','cases','tapes','out','reference'):
        p.add_argument('--'+k,type=Path,required=k!='reference')
    p.add_argument('--workers',nargs='+',type=int,default=[1,6,12])
    p.add_argument('--warm',type=int,default=600)
    p.add_argument('--steps',type=int,default=200)
    p.add_argument('--rounds',type=int,default=3)
    main(p.parse_args())
