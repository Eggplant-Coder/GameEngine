"""Probe actual public PlayerAdapter.step for legacy callers and coordinate input.

Drive the real first 600 recorded steps. Then isolate two input costs: 200
empty steps, or 200 steps repeating a fixed right-click at the first visible
enemy's position from that checkpoint. These are input microbenchmarks, not
gameplay claims or reconstructed mouse logs. No controller is loaded.
"""
import argparse
import json
from contextlib import ExitStack
from pathlib import Path
from time import perf_counter_ns as now
import statistics

from trusted_bench import packages
from trusted_compare import actions, create, feed, load_cases


def prepare(stack, package, cases):
    api, pa = package
    host = stack.enter_context(api.Host.published(12))
    ws = create(host,cases)
    player = pa.PlayerAdapter(host,ws)
    for _ in range(600):
        b = host.step_ticks(ws,4,actions(ws,cases))
        assert not b.dropped
    feed(player,b,ws)
    return host,ws,player


def click_points(player):
    commands=[]
    for pair in zip(player.observe(seat=1),player.observe(seat=6),strict=True):
        row={}
        for seat,obs in zip((1,6),pair,strict=True):
            enemy = next((u for u in obs['units'] if u['team']=='enemy'), None)
            if enemy:
                row[seat]=dict(op='RightClick',point=[enemy['x'],enemy['y']])
        commands.append(row)
    return commands


def run(args):
    old = packages(args.old,'legacy')
    new = packages(args.new,'current')
    cases = load_cases(args.cases,args.tapes,12,600*4)
    result = {}
    for kind in ('empty','click'):
        data = []
        for cycle in range(3):
            with ExitStack() as stack:
                arms=[prepare(stack,p,cases) for p in (old,new,new)]
                commands=click_points(arms[0][2]) if kind=='click' else [{} for _ in cases]
                if kind=='click':
                    assert sum(map(len,commands))>0
                for i in range(200):
                    current = {}
                    for offset in range(3):
                        key=(cycle+i+offset)%3
                        h,ws,p=arms[key]
                        before=h._id
                        start=now()
                        r=p.step(commands,ticks=4)
                        advanced=now()
                        if key==2:
                            raw=p.observe_raw()
                            selected=raw.self_state[:,1::5]
                        else:
                            selected=p.observe(seat=1),p.observe(seat=6)
                        end=now()
                        assert h._id==before+1
                        if key==2:
                            assert raw.valid.all()
                        assert all(x['advanced_ticks']==4 and x['status']==0 for x in r)
                        current[key]=(r,selected)
                        data.append(dict(cycle=cycle,step=i,arm=['old_dict','new_dict','new_raw'][key],
                               step_ms=(advanced-start)/1e6,read_ms=(end-advanced)/1e6,
                               total_ms=(end-start)/1e6))
                    assert current[0][0]==current[1][0]==current[2][0]
                    assert current[0][1]==current[1][1]
                    for j,views in enumerate(current[1][1]):
                        assert [o['me']['hp'] for o in views] == current[2][1][:,j,2].tolist()
                hashes=[[h.recording_digest(w) for w in ws] for h,ws,_ in arms]
                assert hashes[0]==hashes[1]==hashes[2]
            print(kind,'cycle',cycle,flush=True)
        medians={arm:{k:statistics.median(d[k] for d in data if d['arm']==arm)
                      for k in ('step_ms','read_ms','total_ms')}
                 for arm in ('old_dict','new_dict','new_raw')}
        result[kind]=dict(steps=data,summary=medians,inputs_per_batch=sum(map(len,commands)),replay=hashes[0])
        args.out.write_text(json.dumps(result,separators=(',',':')),encoding='utf8')
        print(kind,medians,flush=True)


if __name__=='__main__':
    p=argparse.ArgumentParser()
    for k in ('old','new','cases','tapes','out'):
        p.add_argument('--'+k,type=Path,required=True)
    run(p.parse_args())
