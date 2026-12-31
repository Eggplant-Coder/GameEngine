"""Live Chromium/WASM and native-pipe measurements with a disposable profile."""
import argparse
import contextlib
import json
from pathlib import Path
import sys
import time

import numpy as np

from browser import ENGINE, launch, create_page, sync_playwright


def exercise(backend, dest, sample):
    sys.path.insert(0,str(backend.resolve()/'python'))
    import rift
    from display_bench import opens,enter
    from multiplay import PoolRun
    record = dict(version=rift.VERSION)
    with sync_playwright() as pw:
        for mode,n in [('offline',0),('play',20),('watch',32)]:
            with contextlib.ExitStack() as stack:
                if n:
                    run=stack.enter_context(PoolRun(mode,n,threads=4))
                    run.run_thread(0)
                    uri=run.url(measure=True)
                else:
                    uri=(ENGINE/'峽谷對戰.html').as_uri()+'?seed=7001&measure=1'
                browser=launch(pw)
                stack.callback(browser.close)
                page=create_page(browser)
                sockets=[]
                page.on('websocket',lambda _:sockets.append(True))
                errors=opens(page,uri)
                info=enter(page,local=not n)
                if not n:
                    assert not sockets
                page.evaluate('RiftTest.clear()')
                first=page.evaluate('RiftTest.frame.tick')
                clock=time.perf_counter()
                page.wait_for_function('RiftTest.stats.frames.length>=90')
                page.wait_for_timeout(6000)
                end=page.evaluate("""()=>({at:RiftTest.frame.tick,errors:RiftTest.stats.errors,
                    times:RiftTest.stats.frames.map(v=>v[0]),lost:RiftTest.stats.lost})""")
                wall=time.perf_counter()-clock
                assert not errors and not end['errors'] and end['at']>first,(mode,errors,end['errors'])
                dt=np.diff(end['times'])
                record[mode]=dict(info=info,frames=len(dt),duration_s=wall,first_tick=first,
                    last_tick=end['at'],hz=(end['at']-first)/wall,sockets=len(sockets),
                    lost=end['lost'],p50=float(np.median(dt)),p95=float(np.percentile(dt,95)))
                if mode=='offline' and sample:
                    page.keyboard.press('Escape')
                    page.wait_for_function('RiftTest.paused')
                    page.locator('#roster').click()
                    page.locator('#file').set_input_files(sample.resolve())
                    page.wait_for_function('RiftTest.playing&&RiftTest.frame?.tick>10')
                    downloads=[]
                    page.on('download',lambda _:downloads.append(True))
                    page.keyboard.press('Escape')
                    page.wait_for_function('RiftTest.paused')
                    page.keyboard.press('Escape')
                    page.wait_for_function('!RiftTest.paused')
                    page.locator('#toggleSpeed').click()
                    page.locator('#toggleSpeed').click()
                    page.wait_for_function('RiftTest.stats.final')
                    final=page.evaluate('RiftTest.stats.final')
                    old=json.loads(sample.read_bytes())
                    assert not downloads and final['verified'] and final['digest']==old['hash']
                    record['old_replay']=dict(digest=final['digest'],tick=old['until'])
            if n:
                assert not run.error and not run.stats['lost']
                record[mode].update(background_hz=run.stats['slowest_hz'],
                    gaps=run.stats['lost'],rejoin=run.stats.get('rejoin_hash_ok'))
                if mode=='play':
                    assert run.stats['rejoin_hash_ok']
            print(mode,record[mode]['p50'],record[mode]['p95'],record[mode]['hz'],flush=True)
            dest.write_text(json.dumps(record,indent=2),encoding='utf8')


if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('--backend',type=Path,default=ENGINE)
    p.add_argument('--out',type=Path,required=True)
    p.add_argument('--sample',type=Path)
    args=p.parse_args()
    exercise(args.backend,args.out,args.sample)
