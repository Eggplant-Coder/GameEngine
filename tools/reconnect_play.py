"""An actual browser reload with a paused 5v5 and 20 continuing worlds."""
from browser import *
from display_bench import opens,enter
import sys
sys.path.insert(0,str(ENGINE/'python'))
from multiplay import PoolRun,atomic_report
def digest(page):
    page.evaluate("RiftTest.stats.hash=null;RiftTest.hash()")
    page.wait_for_function("RiftTest.stats.hash")
    return page.evaluate("RiftTest.stats.hash")
with sync_playwright() as pw:
    b=launch(pw)
    try:
        with PoolRun('play',20,4,1.06) as r:
            p=create_page(b)
            r.run_thread(0)
            errors=opens(p,r.url(measure=True))
            enter(p,False)
            p.keyboard.down('Tab')
            p.locator('#scoreboard [data-i="6"]').click()
            p.keyboard.up('Tab')
            p.wait_for_function('RiftTest.frame.seat===6')
            p.keyboard.press('Escape')
            p.wait_for_function('RiftTest.paused')
            before=digest(p)
            ticks=[w.tick for w in r.worlds]
            pid=r.host.pid
            p.reload()
            p.wait_for_function('window.RiftTest?.frame && RiftTest.paused && RiftTest.frame.seat===6')
            after=digest(p)
            deltas=[w.tick-t for w,t in zip(r.worlds,ticks)]
            assert before==after and min(deltas)>0 and pid==r.host.pid,(before,after,deltas)
            p.keyboard.press('Escape')
            p.wait_for_function('!RiftTest.paused')
            p.mouse.click(610,435,button='right')
            p.wait_for_function("RiftTest.stats.applied.some(e=>e[2]==='Applied')")
            p.wait_for_function("t=>RiftTest.frame.tick>t+85",arg=before['tick'])
            applied=p.evaluate("RiftTest.stats.applied")
            assert not errors and not p.evaluate('RiftTest.stats.lost'),errors
            p.close()
        assert r.stats['rejoin_hash_ok'] and not r.stats['lost'] and not r.stats['foreground']['dropped']
        report=dict(pid=pid,hash_before=before,hash_after=after,background_deltas=deltas,applied=applied,host=r.stats)
        atomic_report(ENGINE/'reports'/'reconnect-play.json',report)
        print('same PID',pid,'tick',before['tick'],'hash',before['hash'],'background +',min(deltas),'after',applied)
    finally:b.close()
