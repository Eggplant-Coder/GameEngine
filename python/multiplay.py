"""Single-process multi-world coordinator for playing, watching and acceptance.

The same pipe and commands are used by interactive mode and the wall-clock
checks. The foreground never enters the background task list. No AI code.
"""
from __future__ import annotations
import argparse
from datetime import datetime,timezone
import json
import math
import os
from pathlib import Path
import queue
import threading
import time
import traceback
import numpy as np
import psutil
from bench import orders,percentiles
from gateway import Gateway
from launch import play
from rift import Host,SCHEMA,ALL,ROOT,NA,EngineError

def utc():
    return datetime.now(timezone.utc).isoformat(timespec='seconds')
def atomic_report(path,doc):
    if not path:return
    p=Path(path);p.parent.mkdir(exist_ok=True,parents=True)
    temp=p.with_suffix('.writing')
    temp.write_text(json.dumps(doc,ensure_ascii=False,indent=2)+'\n',encoding='utf8')
    temp.replace(p)

class Spectator:
    """A separate sender prevents a stalled browser from stopping world steps."""
    def __init__(self,gate):
        self.gate=gate
        self.mail=queue.Queue(maxsize=1)
        self.stop=threading.Event()
        self.coalesced=0
        self.last=None
        self.history=[]
        self.debt=0
        self.sender=threading.Thread(target=self._send,daemon=True)
        self.sender.start()
    def _send(self):
        while not self.stop.is_set():
            try:task=self.mail.get(timeout=.25)
            except queue.Empty:continue
            key,after,frame=task
            if self.gate.emit(frame):
                self.last=(key,after)
    def publish(self,host,worlds):
        index=self.gate.index%len(worlds);seat=self.gate.seat
        w=worlds[index];key=(index,seat,w.generation)
        old=self.last
        first=old is None or old[0]!=key
        # A new subscription starts at a fresh frame; don't copy historical events.
        after=2**53-1 if first else old[1]
        view=host.render(w,seat,after)
        if not first:self.debt+=max(0,view['first_event']-after-1)
        if first and (not self.history or self.history[-1][:3]!=list(key)):
            self.history.append([*key,w.tick])
        msg=dict(type='frame',frame=view,initial=first,paused=False,index=index)
        try:self.mail.put_nowait((key,view['next_event']-1,msg))
        except queue.Full:self.coalesced+=1
    def close(self):
        self.stop.set();self.sender.join(2)

class PoolRun:
    def __init__(self,mode='headless',count=32,threads=4,rate=1.06,seat=0,seed=7001,scenario='Rift'):
        if mode not in ('headless','play','watch') or not (1<=count<=128 and 0<=seat<10) or not math.isfinite(rate) or rate<0:
            raise ValueError('invalid mode/count/rate/seat')
        self.count=count;self.mode=mode;self.rate=rate;self.seat=seat;self.seed=seed
        published=(ROOT/'play/version.json').is_file()
        self.host=h=Host.published(threads) if published else Host(threads)
        self.process=psutil.Process(h.pid)
        self.process_start=self.process.create_time()
        self.before=self.process.memory_info().rss
        self.foreground=self.stream=self.gate=self.viewer=None
        self.worlds=h.create(range(seed+1000,seed+1000+count))
        if mode=='play':
            self.foreground=h.create([seed],map_name=scenario)[0]
            self.stream=h.foreground(self.foreground)
            self.gate=Gateway(self.stream)
        if mode=='watch':
            self.gate=Gateway()
            self.viewer=Spectator(self.gate)
        self.end=threading.Event();self.ready=threading.Event()
        self.setup=self.process.memory_info().rss
        self.stats={'mode':mode,'pid':h.pid,'worlds':count+int(mode=='play'),'published':published,'background':count,'workers':threads,
            'tick_ms':h.tick_ms,'step_ticks':4,'rate':rate,'renderer':mode!='headless','read_only_tables':h.info['rules_tables'],'map_copies':h.info['geometry_tables'],
            'rules':h.rules.hex(),'spawned':utc(),'rss_before':self.before,'rss_after_create':self.setup,
            'world_incremental_bytes':(self.setup-self.before)//(count+int(mode=='play')),'route_seed_start':seed+1000,
            'pools':SCHEMA['pool_labels'],'peak_fields':SCHEMA['peak_labels']}
        self.thread=None;self.error=None;self.report_path=None;self.closed=False
    def url(self,measure=False,**extra):
        return self.gate.url(seat=self.seat,seed=self.seed,measure=measure,count=self.count,extra={'rate':self.rate,**extra})
    def run_thread(self,seconds,path=None):
        self.report_path=path
        self.thread=threading.Thread(target=self.run,args=(seconds,path),name='world-batches',daemon=True)
        self.thread.start()
    def run(self,seconds,path=None):
        self.report_path=path
        try:
            if self.gate and not self.gate.ready.wait(120):raise TimeoutError('local view did not connect')
            self._loop(seconds)
        except Exception as e:
            self.error=traceback.format_exc()
            self.stats['error']=str(e)
            print(self.error,flush=True)
        finally:
            self.end.set()
            atomic_report(path,self.stats)
    def _loop(self,seconds):
        h=self.host;worlds=self.worlds;proc=self.process
        peak=self.setup
        total=np.zeros(self.count,dtype='int64')
        decision=np.zeros(self.count,dtype='int64')
        read=0.;dropped=0;n=0;events=0;accepted=0;missed=0
        resumes=[];durations=[];exchange=[];lag=[];encode=[];compute=[];decoding=[];reads=[]
        highest={};sample=[];bad=0
        def account(w):
            stats=h.inspect(w)
            for key in ('peaks','capacity','allocations','queries','candidates','max_candidates','snapshot_bytes'):
                highest[key]=np.maximum(stats[key],highest.get(key,0)).tolist()
        sent=h.bytes_sent;received=h.bytes_received
        next_sample=0.
        period_s=4*h.tick_ms/1000
        started=time.perf_counter()
        self.ready.set()
        self.stats['started']=utc()
        while True:
            now=time.perf_counter()
            if self.end.is_set():break
            if self.rate>0:
                deadline=started+n*period_s/self.rate
                left=deadline-now
                if left>0 and self.end.wait(left):break
                lag.append(max(0.,time.perf_counter()-deadline)*1e9)
            now=time.perf_counter()
            if seconds>0 and now-started>=seconds:break
            if self.gate and self.gate.stream_error:raise EngineError(self.gate.stream_error)
            t0=time.perf_counter_ns()
            cmds=[orders(w) for w in worlds]
            batch=h.step_ticks(worlds,4,cmds)
            t1=time.perf_counter_ns()
            # Read actual per-seat resources, positions, ranges, mask, and entity arrays.
            if len(batch.receipts)!=10*self.count or len(batch.results)!=self.count:
                raise AssertionError('missing receipt or row')
            read+=float(np.sum(batch.seats['hp'],dtype=np.float64)+np.sum(batch.seats['x'],dtype=np.float64)+
                        np.sum(batch.units['y'],dtype=np.float64)+np.sum(batch.seats['actions'],dtype=np.float64))
            if not math.isfinite(read) or np.any(batch.results['mask']!=ALL) or np.any(batch.seats['generation']==0):
                raise ArithmeticError('invalid observation')
            total+=batch.results['advanced']
            decision+=1
            n+=1
            dropped+=batch.dropped;events+=len(batch.events)
            sub=batch.events['flags']==1
            accepted+=int((sub&(batch.events['kind']==0)).sum())
            bad+=int((sub&(batch.events['kind']==1)).sum())
            exchange.append(h.last_transport_ns);decoding.append(h.last_decode_ns)
            compute.append(int(np.max(batch.results['step_ns'])))
            encode.append(int(np.max(batch.results['encode_ns'])))
            reads.append(time.perf_counter_ns()-t1)
            if self.viewer:
                if self.gate.ready.is_set():self.viewer.publish(h,worlds)
                else:self.viewer.last=None
            elapsed=time.perf_counter_ns()-t0
            durations.append(elapsed)
            if elapsed>period_s*1e9:missed+=1
            done=np.nonzero((batch.results['winner']!=NA)|(batch.results['truncated']!=0))[0]
            for index in done.tolist():
                w=worlds[index];resumes.append((index,w.tick,int(batch.results[index]['winner']),w.generation))
                account(w)
                h.reset(w,self.seed+1000+index+100000*w.generation)
            elapsed=time.perf_counter()-started
            if elapsed>=next_sample:
                info=proc.memory_info();peak=max(peak,getattr(info,'peak_wset',info.rss))
                sample.append(dict(s=round(elapsed,2),batches=n,slowest=int(total.min()),rss=info.rss,
                                   private=getattr(info,'private',None),drops=dropped,
                                   view=self.gate.frames if self.gate else 0))
                if proc.create_time()!=self.process_start:raise RuntimeError('unexpected host restart')
                next_sample=elapsed+min(30.,max(3.,seconds/10 if seconds>0 else 30.))
                print(utc(),self.mode,h.pid,round(elapsed,1),'s',n,'batches, min',round(float(total.min())/elapsed,2),
                      'Hz, RSS',round(info.rss/1e6,1),'MB, missing',dropped,flush=True)
                if path:=self.report_path:
                    atomic_report(path,{**self.stats,'running':True,'samples':sample,'cycles':n,'ticks':total.tolist()})
        wall=time.perf_counter()-started
        if n==0:raise RuntimeError('no decision was measured')
        for w in worlds:account(w)
        slow=float(total.min())/wall
        self.stats.update(finished=utc(),wall_s=wall,requested_s=seconds,batches=n,per_world_ticks=total.tolist(),
            per_world_decisions=decision.tolist(),slowest_hz=slow,slowest_world=int(np.argmin(total)),
            slowest_steps_s=float(decision.min())/wall,slowest_observations_s=float(decision.min())*10/wall,
            hz=float(total.sum())/wall,decisions_s=self.count*n/wall,observations_s=self.count*n*10/wall,
            commands=self.count*n*10,committed=accepted,rejected_in_game=bad,
            bytes_in=h.bytes_sent-sent,bytes_out=h.bytes_received-received,
            MB_s=(h.bytes_received-received)/wall/1e6,read_checksum=read,lost=dropped,event_count=events,
            rss_peak=max(peak,getattr(proc.memory_info(),'peak_wset',0)),samples=sample,terminals=resumes,usage_max=highest,
            batch_ms=percentiles(durations),pipe_ms=percentiles(exchange),decode_ms=percentiles(decoding),
            slowest_encode_ms=percentiles(encode),slowest_compute_ms=percentiles(compute),read_ms=percentiles(reads),
            deadlines_over_step=missed,pacing_lag_ms=percentiles(lag) if lag else None,
            achieved_duration=seconds>0 and wall>=seconds,throughput_pass=slow>=1000/h.tick_ms and n/wall>=1/period_s and dropped==0)
        if self.viewer:
            self.stats.update(watched=self.viewer.history,coalesced=self.viewer.coalesced,watch_lost=self.viewer.debt)
        if self.gate:self.stats.update(viewer_packets=self.gate.frames,viewer_bytes=self.gate.sent)
        print('complete',self.mode,'min Hz',round(slow,2),'seconds',round(wall,2),'dropped',dropped,flush=True)
    def close(self):
        if self.closed:return
        self.end.set()
        if self.thread:self.thread.join(25)
        if self.viewer:self.viewer.close()
        if self.gate:self.gate.close()
        try:
            if self.foreground:
                self.stats['foreground']=self.host.detach(self.foreground,self.stream)
                self.stats['rejoin_hash_ok']=self.host.digest(self.foreground)==self.stats['foreground']['hash']
        finally:
            self.host.close();self.closed=True
            atomic_report(self.report_path,self.stats)
    def __enter__(self):return self
    def __exit__(self,*args):self.close()

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('mode',choices=['headless','play','watch'])
    parser.add_argument('--worlds',type=int,help='background world count')
    parser.add_argument('--threads',type=int,default=4)
    parser.add_argument('--rate',type=float,default=1.06,help='0 for unlimited acceleration')
    parser.add_argument('--seat',type=int,default=0)
    parser.add_argument('--seed',type=int,default=7001)
    parser.add_argument('--seconds',type=float,default=0,help='wall seconds; interactive keeps running until closed')
    parser.add_argument('--out',type=Path)
    args=parser.parse_args()
    if args.mode=='headless' and args.seconds<=0:parser.error('headless requires --seconds')
    n=args.worlds or (20 if args.mode=='play' else 32)
    with PoolRun(args.mode,n,args.threads,args.rate,args.seat,args.seed) as run:
        if args.mode=='headless':
            run.run(args.seconds,args.out)
        else:
            run.run_thread(args.seconds,args.out)
            play(run.url())
    if run.error:raise SystemExit(1)
if __name__=='__main__':main()
