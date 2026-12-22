"""Repeatable CPU + pipe load. Every seat submits a real order every decision.

This is a fixed, clock-only command tape for testing, not a policy. All
samples include validating receipts and reading NumPy observation fields.
"""
import argparse
import json
from pathlib import Path
from time import perf_counter_ns as clock
import numpy as np
import psutil
from rift import Host, ROOT, ALL

geo=json.loads((ROOT/'content/geometry.json').read_bytes())
SLOTS=(1,0,0,1,2,1,0,2,1,2)
ROUTES=[[(p['x'],p['y']) for p in path] for path in geo['paths']]

def orders(w):
    phase=w.tick*w.tick_ms//15000
    return [w.command(seat,'AttackMove',point=ROUTES[lane][(6,9,5,8)[(phase+int(seat>=5))%4]]) for seat,lane in enumerate(SLOTS)]

def percentiles(samples):
    return dict(zip(('p50','p95','p99','max'),np.round(np.percentile(samples,[50,95,99,100])*1e-6,5).tolist()))

def run(count,threads,seconds,warmup,scenario):
    t0=clock()
    with Host(threads) as h:
        proc=psutil.Process(h.pid)
        before=proc.memory_info().rss
        special=scenario in ('Teamfight','Barrage')
        worlds=h.create(range(7001,7001+count),map_name=scenario if special else 'Rift')
        def commands(w):
            if special:
                return [w.command(i,'Hold') for i in range(10)]
            return orders(w)
        setup=(clock()-t0)*1e-6
        start_mem=proc.memory_info().rss
        # Measure late phases from a real simulated start, without shifting any clock.
        left=h.ticks_for_ms(warmup*1000)
        while left:
            n=min(900,left)
            h.step_ticks(worlds,n,[commands(w) for w in worlds],mask=0)
            left-=n
        # Start event cursors at this measurement's boundary. Previous data is intentionally discarded.
        f=h.observe(worlds)
        for w,row in zip(worlds,f.teams):
            w.after=[int(a)-1 for a in row['next_event']]
        tick0=[w.tick for w in worlds]
        sent=h.bytes_sent;received=h.bytes_received
        delays=[];transport=[];decode=[];read=[];encode=[];step=[];dropped=0;observations=0;events=0
        wall=clock();summed=0.;num_events=0
        target=h.ticks_for_ms(seconds*1000)
        for t in range(0,target,4):
            count_ticks=min(4,target-t)
            a=clock()
            f=h.step_ticks(worlds,count_ticks,[commands(w) for w in worlds])
            b=clock()
            assert len(f.receipts)==count*10 and f.results['advanced'].min()==count_ticks
            assert np.all(f.seats['generation']>0)
            summed+=float(f.seats['hp'].sum()+f.units['x'].sum(dtype=np.float64))
            num_events+=len(f.events)
            assert np.isfinite(summed)
            observations+=f.seats.size
            dropped+=f.dropped;events+=len(f.events)
            encode.extend(f.results['encode_ns'].tolist());step.extend(f.results['step_ns'].tolist())
            transport.append(h.last_transport_ns);decode.append(h.last_decode_ns)
            now=clock();delays.append(now-a);read.append(now-b)
        wall=(clock()-wall)*1e-9
        ticks=[w.tick-base for w,base in zip(worlds,tick0)]
        memory=proc.memory_info()
        rate=sum(ticks)/wall
        return dict(pid=h.pid,worlds=count,workers=threads,scenario=scenario,shared_tables=h.info['rules_tables'],map_copies=h.info['geometry_tables'],
          rules=h.rules.hex(),setup_ms=round(setup,3),game_start=warmup,game_seconds=seconds,wall_s=round(wall,6),
          ticks_s=round(rate,1),decisions_s=round(len(delays)*count/wall,1),observations_s=round(observations/wall,1),
          slowest_hz=round(min(ticks)/wall,2),slowest_realtime=round(min(ticks)*h.tick_ms/wall/1000,3),batches=len(delays),
          bytes_sent=h.bytes_sent-sent,bytes_received=h.bytes_received-received,receive_MB_s=round((h.bytes_received-received)*1e-6/wall,1),
          event_count=num_events,lost=dropped,read_checksum=round(summed,3),
          rss_before=before,rss_per_world=(start_mem-before)//count,peak_rss=getattr(memory,'peak_wset',memory.rss),
          batch_ms=percentiles(delays),exchange_ms=percentiles(transport),decode_ms=percentiles(decode),read_ms=percentiles(read),
          per_world_step_ms=percentiles(step),per_world_encode_ms=percentiles(encode))

def main():
    p=argparse.ArgumentParser()
    p.add_argument('--worlds',type=int,nargs='+',default=[1,8,16,20,32,64])
    p.add_argument('--workers',type=int,nargs='+',default=[4])
    p.add_argument('--scenario',choices=['clocked-lanes','Teamfight','Barrage'],default='clocked-lanes')
    p.add_argument('--seconds',type=int,default=30)
    p.add_argument('--warmup',type=int,default=75)
    p.add_argument('--repeat',type=int,default=1)
    p.add_argument('--out',type=Path)
    args=p.parse_args()
    rows=[]
    for n in args.worlds:
        for workers in args.workers:
            for i in range(args.repeat):
                r=run(n,workers,args.seconds,args.warmup,args.scenario)
                rows.append(r)
                print(n,workers,i,'hz',r['ticks_s'],'steps',r['decisions_s'],'obs',r['observations_s'],'per_world_x',r['slowest_realtime'],
                      'p99_ms',r['batch_ms']['p99'],'peak_MB',round(r['peak_rss']/1e6,1),'MB/s',r['receive_MB_s'],'lost',r['lost'],flush=True)
                if args.out:
                    args.out.parent.mkdir(parents=True,exist_ok=True)
                    args.out.write_text(json.dumps(rows,indent=2)+'\n',encoding='utf8')
if __name__=='__main__':main()
