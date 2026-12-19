"""End-to-end view switching on a single live native MatchHost, with one UI."""
import argparse,sys,time
from browser import *
from display_bench import opens,enter
sys.path.insert(0,str(ENGINE/'python'))
from multiplay import PoolRun,atomic_report

def main():
    p=argparse.ArgumentParser()
    p.add_argument('--reconnect',action='store_true')
    p.add_argument('--worlds',type=int,default=32)
    p.add_argument('--seconds',type=int,default=30)
    p.add_argument('--threads',type=int,default=4);p.add_argument('--rate',type=float,default=1.06)
    p.add_argument('--out',type=Path,default=ENGINE/'reports'/'watch-check.json')
    args=p.parse_args()
    with sync_playwright() as driver:
        b=launch(driver)
        try:
            page=create_page(b);gpu=graphics(page)
            with PoolRun('watch',args.worlds,args.threads,args.rate) as r:
                r.run_thread(args.seconds,args.out)
                errors=opens(page,r.url(measure=False))
                page.wait_for_function("document.getElementById('lobby').hidden && document.getElementById('observing')")
                start=time.perf_counter();views=[];reconnect=None
                def text():return page.locator('#observing').text_content()
                def capture():
                    return page.evaluate("""()=>[document.getElementById('observing').textContent,document.getElementById('clock').textContent,document.getElementById('perf').textContent]""")
                interval=max(1.,min(args.seconds/6,45.))
                when=start+interval
                while not r.end.is_set():
                    if args.reconnect and reconnect is None and time.perf_counter()-start>args.seconds*0.5:
                        prior=(r.worlds[r.gate.index].tick,r.host.pid)
                        page.reload()
                        page.wait_for_function("document.getElementById('lobby').hidden && document.getElementById('observing')",timeout=20000)
                        reconnect=dict(before=prior,after=(r.worlds[r.gate.index].tick,r.host.pid))
                        assert reconnect['after'][0]>prior[0] and reconnect['after'][1]==prior[1]
                    if time.perf_counter()>=when and time.perf_counter()-start<args.seconds-1.5:
                        old=text();page.locator('#nextMatch').click()
                        page.wait_for_function("old=>document.getElementById('observing').textContent!==old",arg=old,timeout=5000)
                        views.append(capture())
                        when+=interval
                    page.wait_for_timeout(200)
                if r.error:raise RuntimeError(r.error)
                r.stats['ui']={'graphics':gpu,'errors':errors,'sampled_views':views,
                               'switches':len(views),'reconnect':reconnect,'end':capture(),'local_render_only':True}
                assert not errors,errors
                assert len(views)>=1 and len(r.viewer.history)>=2
            print('watched',len(r.viewer.history),'switches',len(views),'misses',r.viewer.debt)
            if not r.stats['throughput_pass'] or r.viewer.debt:raise SystemExit(1)
        finally:b.close()
if __name__=='__main__':main()
