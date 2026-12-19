"""Lifecycle and worker-count regression tests for the local native host."""
import argparse,json,gc
from time import perf_counter
from pathlib import Path
import psutil
from bench import orders
from rift import Host, ALL, SCHEMA

def workers():
    runs=[]
    for n in (1,2,4,8):
        with Host(n) as h:
            worlds=h.create(range(7111,7131))
            for i in range(6):
                rows=worlds if (n+i)%2 else list(reversed(worlds))
                f=h.step_ticks(rows,900,[orders(w) for w in rows],mask=ALL,required=ALL)
                assert f.dropped==0
            for _ in range(16):
                h.step_decision(worlds,[orders(w) for w in worlds],required=ALL)
            hashes=[h.digest(w) for w in worlds]
            if runs:assert hashes==runs[0]['hashes'],(n,hashes,runs[0]['hashes'])
            runs.append(dict(workers=n,pid=h.pid,tick=worlds[0].tick,hashes=hashes))
            print(n,'workers',worlds[0].tick,'ticks',hashes[0][:14],flush=True)
    return runs
def isolation():
    """Recreate each seed alone after switching the view and replacing one of 20 worlds."""
    seeds=list(range(7111,7131))
    removed=9
    swap_seed=88009
    with Host(4) as h:
        worlds=h.create(seeds)
        pid=h.pid
        switches=[]
        def advance(rows,n):
            batch=h.step_ticks(rows,n,[orders(w) for w in rows],required=ALL)
            assert not batch.dropped, batch.dropped
        def view(index,seat):
            w=worlds[index]
            digest=h.digest(w)
            frame=h.render(w,seat)
            assert frame['tick']==w.tick and frame['seat']==seat
            assert digest==h.digest(w)
            switches.append([index,seat,w.tick])
        for step in range(6):
            if step==2:
                paused=worlds[removed]
                running=h.digest(paused)
                h.pause(paused,True)
                saved=h.digest(paused)  # paused is itself a hashed state field
                rows=[w for i,w in enumerate(worlds) if i!=removed]
            else:rows=worlds
            advance(rows if step%2==0 else rows[::-1],900)
            view((step*7)%20,step)
            if step==2:
                assert h.digest(paused)==saved and paused.tick==1800
                view(removed,6)
                h.pause(paused,False)
                assert h.digest(paused)==running
                old=paused.generation
                h.reset(paused,swap_seed)
                assert paused.generation!=old and paused.tick==0
                h.pause(paused,False)
        together=[h.digest(w) for w in worlds]
        ends=[w.tick for w in worlds]
        for w in worlds:h.release(w)
        isolated=[]
        for index,seed in enumerate(seeds):
            w=h.create([swap_seed if index==removed else seed])[0]
            for _ in range(3 if index==removed else 6):advance([w],900)
            digest=h.digest(w)
            assert w.tick==ends[index] and digest==together[index],(index,w.tick,digest,together[index])
            isolated.append(digest)
            h.release(w)
        assert h.pid==pid
        print('isolation',len(isolated),'world hashes equal to individual runs, watched',len(switches),flush=True)
        return dict(pid=pid,workers=4,seeds=seeds,replaced_index=removed,replacement_seed=swap_seed,
                    paused_tick=1800,watched=switches,end_ticks=ends,together=together,isolated=isolated)
def lifecycle(cycles=200):
    samples=[]
    with Host(4) as h:
        start=perf_counter()
        proc=psutil.Process(h.pid)
        base=h.create([7111,7112])
        h.step_ticks(base,3600,[orders(w) for w in base],mask=0)
        saved=h.snapshot(base[0])
        key=h.digest(base[0])
        for k in range(cycles):
            games=h.create(range(7701,7717))
            branch=h.restore(saved)
            assert h.digest(branch)==key
            h.step_decision(games,[orders(w) for w in games],required=ALL)
            h.reset(games[k%len(games)],k+1)
            h.release(branch)
            for w in games:h.release(w)
            if k%10==9:
                gc.collect()
                mem=proc.memory_info()
                samples.append(dict(cycle=k+1,rss=mem.rss,private=getattr(mem,'private',None)))
        assert h.digest(base[0])==key
        m=h.inspect(base[0])
        s=dict(pid=h.pid,rules=h.rules.hex(),created=cycles*16+2,restores=cycles,resets=cycles,
               releases=cycles*17,remaining=2,untouched_hash=key,stats=m,
               fields=SCHEMA['peak_labels'],pools=SCHEMA['pool_labels'],samples=samples,wall=perf_counter()-start)
        for w in base:h.release(w)
        print('recycled',cycles*17,'samples',samples[:2],samples[-2:],flush=True)
        return s
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--cycles',type=int,default=200)
    p.add_argument('--out',type=Path,default=Path('reports/lifecycle.json'));args=p.parse_args()
    out=dict(workers=workers(),isolation=isolation(),lifecycle=lifecycle(args.cycles))
    args.out.parent.mkdir(parents=True,exist_ok=True)
    args.out.write_text(json.dumps(out,indent=2)+'\n',encoding='utf8')
