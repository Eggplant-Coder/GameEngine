"""Read-only three-arm local benchmark. Run with -B. See protocol/README.md.

No policy writes, learning, client code changes or API traffic. The fixed
command tape (including original submit time and sequence) drives all worlds,
regardless of predictions. GPU mode requires the optional local R006 consumer.
"""
import argparse
from contextlib import ExitStack
import hashlib
import importlib
from pathlib import Path
import json
import os
import platform
import sys
from time import perf_counter_ns as now, process_time_ns
import types

import numpy as np
import psutil

from trusted_compare import load_cases, create, actions, feed
from trusted_numpy_reference import Reference, NAMES


def packages(root, name):
    ns = types.ModuleType(name)
    ns.__path__ = [str(root.resolve())]
    sys.modules[name] = ns
    return (importlib.import_module(name+'.python.rift'),
            importlib.import_module(name+'.player_adapter'))


def frozen(folder, lane_name):
    sys.path.insert(0,str(folder.resolve()))
    import lane
    import torch
    from trusted_features import FrozenInputs
    torch.set_num_threads(1)
    torch.manual_seed(7301)
    torch.backends.cuda.matmul.allow_tf32=False
    torch.backends.cudnn.allow_tf32=False
    path = lane.OUT/'migrated.pt'
    checkpoint = torch.load(path,weights_only=True,map_location='cpu')
    net = lane.build(checkpoint['net'])
    net.map.set_lane(lane_name,world=True)
    actor = lane.Acting(net,False)
    return lane,actor, FrozenInputs,hashlib.sha256(path.read_bytes()).hexdigest()


def old_input(lab, hist, views, seats, hp):
    for obj,obs in zip(hp,views,strict=True):
        obj.add(obs)
    x,u,m,l = hist.pack(views,seats)
    pad = 144-u.size(1)
    assert pad>=0
    return x[None],lab.F.pad(u,(0,0,0,pad))[None],lab.F.pad(m,(0,pad))[None],l[None]


class Arm:
    def __init__(self,args,arm,stack,cases,lab,features,reference):
        self.name=arm
        api,pa = packages(args.new if arm=='C' else args.old, 'arm_'+arm)
        h = self.h = stack.enter_context(api.Host.published(args.threads))
        assert api.VERSION == ((3,0) if arm=='C' else (2,2))
        assert h.info['workers']==args.threads
        self.ws = create(h,cases)
        self.n = len(self.ws)
        self.actors = list(args.seats)*self.n
        self.seats = args.seats
        self.reference=reference
        self.a = pa.PlayerAdapter(h,self.ws)
        self.proc = psutil.Process(h.pid)
        self.rows=[]
        self.encode_times=[]
        self.gains=hashlib.sha256()
        self.ops=hashlib.sha256()
        self.counts=hashlib.sha256()
        self.case=cases
        self.l = lab
        self.score = ()
        if lab:
            self.hist=lab.History(len(self.actors),world=True)
            self.hp=[lab.VisibleHealth(h.tick_ms) for _ in self.actors]
            self.pack=features(lab,api.SCHEMA,self.n,self.seats)
            if args.seats==(1,6):
                self.old=h.observe(self.ws)
                self.score=[lab.Race('top',i,self.seats,self.old) for i in range(self.n)]
        self.errors={}

    def step(self, iteration, actor, warm):
        h=self.h
        orders = actions(self.ws,self.case)
        ipc, rx, tx = h._id,h.bytes_received,h.bytes_sent
        start=now()
        b = h.step_ticks(self.ws,4,orders,mask=1023)
        stepped=now()
        feed(self.a,b,self.ws)
        cached=now()
        if self.name=='A':
            data=[o for pair in zip(*(self.a.observe(seat=j) for j in self.seats),strict=True) for o in pair]
        else:
            data=self.reference(b) if self.name=='B' else self.a.observe_raw()
            # Force every requested view, including all per-team dynamic ranges.
            for j in self.seats:
                t=j//5
                _=(data.self_state[:,j],data.heroes[:,t],data.skills[:,j],data.attack_target[:,j],
                   data.summoners[:,j],data.inventory[:,j],data.ally_r_ready[:,t],
                   data.units_start[:,t],data.projectiles_start[:,t],data.areas_start[:,t])
        ready=now()
        tensors=out=None
        if self.l:
            if self.name=='A':
                tensors=old_input(self.l,self.hist,data,self.actors,self.hp)
            else:
                tensors=self.pack.pack(data,self.hist)
        packed=now()
        if self.score:
            gains=[r.update(b,self.old,4*iteration) for r in self.score]
            self.old=b
        scored=now()
        if self.l:
            out=actor.step(tensors)
            if self.name!='A':
                self.hist.ids=tensors[0][0,:,897].long()
            self.hist.advance(out[0],out[1])
        gpu=now()
        if self.score:self.gains.update(np.array(gains).tobytes())
        if out is not None:self.ops.update(out[0].numpy().tobytes())
        assert not b.dropped and (b.results['advanced']==4).all() and h._id-ipc==1
        if self.name=='C':
            meta=b.raw.meta
            counts=[int(meta.teams['unit_count'].sum()),len(meta.projectiles),len(meta.areas),len(meta.ghosts)]
        else:
            counts=[len(b.units),len(b.missiles),len(b.areas),len(b.ghosts)]
        counts.extend((len(b.events),len(b.receipts)))
        self.counts.update(np.array(counts,dtype='<i8').tobytes())
        row=dict(step=iteration, world_ticks=4*len(self.ws), views=len(self.actors),
                 rx=h.bytes_received-rx,tx=h.bytes_sent-tx,ipc=h._id-ipc,
                 step_ms=(stepped-start)/1e6,transport_ms=h.last_transport_ns/1e6,
                 decode_ms=h.last_decode_ns/1e6,cache_ms=(cached-stepped)/1e6,
                 observe_ms=(ready-cached)/1e6,ready_ms=(ready-start)/1e6,
                 sim_mean_ms=b.results['step_ns'].mean()/1e6,encode_mean_ms=b.results['encode_ns'].mean()/1e6,
                 units=counts[0],shots=counts[1],areas=counts[2],events=counts[4])
        if self.l:
            row.update(pack_ms=(packed-ready)/1e6,input_ms=(packed-start)/1e6,
                       gpu_ms=(gpu-scored)/1e6)
            if self.score:
                row.update(score_ms=(scored-packed)/1e6,total_ms=(gpu-start)/1e6)
        if self.name=='C':
            for k in ('workers','offset','prepare','write'):
                row[k+'_ms']=int(b.merge[k+'_ns'])/1e6
            row['merge_ms']=row['offset_ms']+row['prepare_ms']+row['write_ms']
            row['capacity']=int(b.merge['capacity'])
            row['previous']=int(b.merge['previous_capacity'])
            row['pipe_residual_ms']=row['transport_ms']-row['workers_ms']-row['merge_ms']
        self.encode_times.append(b.results["encode_ns"].astype(np.float64)/1e6)
        self.rows.append(row)
        if iteration==warm:
            self.cpu0=sum(self.proc.cpu_times()[:2])
            self.py0=process_time_ns()
            self.wall=now()
        return data,tensors,out

    def report(self,args):
        wall=(now()-self.wall)/1e9
        cpu=sum(self.proc.cpu_times()[:2])-self.cpu0
        pycpu=(process_time_ns()-self.py0)/1e9
        rss=lambda p:getattr(p.memory_info(),'peak_wset',p.memory_info().rss)
        stats=dict(host_cpu_s=cpu,python_cpu_s=pycpu,wall_s=wall,
                   peak_host=rss(self.proc),peak_python=rss(psutil.Process()))
        assert all(w.tick==4*(args.warm+args.steps) for w in self.ws)
        return dict(meta=dict(arm=self.name,seats=self.seats,worlds=self.n,threads=args.threads,
                    fingerprint=self.h.rules_fingerprint,version=list(self.h.release_version.values()),
                    steps=args.steps,warm=args.warm,python=sys.version.split()[0],
                    platform=platform.platform(),cpu=platform.processor(),numpy=np.__version__,
                    replay=[self.h.recording_digest(w) for w in self.ws],
                    counts=self.counts.hexdigest(),score=self.gains.hexdigest(),
                    actions=self.ops.hexdigest(),memory=stats),
                    encode_quantiles_ms=np.percentile(self.encode_times[args.warm:],[50,95,99]).tolist(),
                    rows=self.rows[args.warm:],warmup_growth=sum(
                        r.get('capacity',0)>r.get('previous',0) for r in self.rows[:args.warm]))


def compare(a,b,errors,step):
    for key,x,y in zip(['x','u','valid','legal','op','xy','log_prob','value'],a,b,strict=True):
        lhs,rhs=x.numpy(),y.numpy()
        assert lhs.shape==rhs.shape and lhs.dtype==rhs.dtype
        if lhs.dtype.kind!='f':
            np.testing.assert_array_equal(lhs,rhs,err_msg=f'{key} step {step}')
            continue
        err=np.abs(lhs-rhs)
        errors[key]=max(errors.get(key,0.),float(err.max()))
        limit=2e-6 if key in ('x','u') else 1e-4
        if not np.allclose(lhs,rhs,atol=limit,rtol=limit):
            where=np.unravel_index(err.argmax(),err.shape)
            raise ValueError((key,step,where,lhs[where],rhs[where],np.flatnonzero(err>limit).size))


def main(args):
    check=args.arm=='check'
    cases=load_cases(args.cases,args.tapes,args.worlds,4*(args.warm+args.steps))
    lab=actor=features=weights=None
    with ExitStack() as stack:
        if args.consumer:
            lab,actor,features,weights=frozen(args.consumer,'top' if args.seats==(1,6) else 'bot')
            stack.enter_context(lab.torch.no_grad())
        ref=Reference(json.loads((args.old/'play/player-data.json').read_bytes()))
        arms=[Arm(args,c,stack,cases,lab,features,ref) for c in ('ABC' if check else args.arm)]
        errors={}
        for step in range(1,args.warm+args.steps+1):
            seed=actor.h.clone() if check and actor and actor.graph is not None else None
            samples=[]
            for arm in arms:
                if check and actor and actor.graph is not None:
                    if seed is None:actor.h.zero_()
                    else:actor.h.copy_(seed)
                samples.append(arm.step(step,actor,args.warm))
                if check and actor and arm.name=='A':
                    next_h=actor.h.clone()
            if check:
                if actor:
                    actor.h.copy_(next_h)
                    for other,arm in zip(samples[1:],arms[1:]):
                        compare(samples[0][1]+samples[0][2],other[1]+other[2],errors,step)
                        arm.hist.past=arms[0].hist.past.clone()
                for key in NAMES:
                    if not np.array_equal(getattr(samples[1][0],key),getattr(samples[2][0],key)):
                        raise ValueError(f'matrix {key} step {step}')
            if step%200==0:print('step', step,flush=True)
        reports=[a.report(args) for a in arms]
        for k in ('replay','counts','score','actions'):
            assert all(r['meta'][k]==reports[0]['meta'][k] for r in reports), k
        if lab:
            for r in reports:
                r['meta'].update(checkpoint=weights,gpu=lab.torch.cuda.get_device_name(),
                    torch=str(lab.torch.__version__),gpu_peak=lab.torch.cuda.max_memory_allocated())
        if check:
            result=dict(arms=[r['meta'] for r in reports],max_abs=errors)
        else:
            result=reports[0]
        args.out.parent.mkdir(exist_ok=True,parents=True)
        args.out.write_text(json.dumps(result,separators=(',',':')),encoding='utf8')
        print(args.out.name,errors,'ok',round(np.median([r['ready_ms'] for r in reports[0]['rows']]),3))


if __name__=='__main__':
    p=argparse.ArgumentParser()
    for k in ('old','new','cases','tapes','out','consumer'):
        p.add_argument('--'+k,type=Path,required=k!='consumer')
    p.add_argument('--arm',choices=['A','B','C','check'],required=True)
    p.add_argument('--seats',type=lambda s:tuple(map(int,s.split(','))),default=(1,6))
    for k,d in [('threads',12),('worlds',12),('warm',600),('steps',200)]:
        p.add_argument('--'+k,type=int,default=d)
    main(p.parse_args())
