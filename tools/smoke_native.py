from browser import *
import sys,time
sys.path.insert(0,str(ENGINE/'python'))
from rift import Host
from gateway import Gateway
from bench import orders
with Host(4) as h, sync_playwright() as pw:
    a,*bg=h.create(range(7001,7022))
    stream=h.foreground(a)
    errors=[]
    with Gateway(stream) as gate:
        b=launch(pw)
        try:
            p=create_page(b)
            p.on('pageerror',lambda e:errors.append(str(e)))
            p.on('console',lambda m:print(m.type if m.type!='warning' else '',m.text[:90] if gate.token not in m.text else '(local WebSocket)',flush=True) if m.type in ('warning','error')else None)
            p.goto(gate.url(measure=True))
            p.wait_for_function("window.RiftTest?.frame?.tick>=20 || !document.getElementById('error').hidden",timeout=30000)
            assert p.locator('#error').is_hidden(),p.locator('#error p').text_content()
            p.keyboard.press('Control+w')
            p.mouse.click(1480,485,button='right')
            p.wait_for_function("RiftTest.frame.me.rank[1]===1")
            p.evaluate("RiftTest.clear()")
            t=time.perf_counter();n=0
            while time.perf_counter()-t<11:
                f=h.step_ticks(bg,4,[orders(w) for w in bg])
                assert f.dropped==0
                n+=1
            x=p.evaluate("""()=>{const s=RiftTest.stats;
              return {frames:s.frames.length,ticks:s.ticks.length,at:RiftTest.frame.me.pos,errors:s.errors,game:RiftTest.frame.tick,stat:RiftTest.report()}}""")
            print('PID',h.pid,'bg ticks',bg[0].tick,'batches',n,'front',x,'sent',gate.frames,'errors',errors)
            assert not errors and not x['errors']
            assert bg[0].tick>h.ticks_for_ms(11000) and x['game']>=h.ticks_for_ms(10667)
            p.keyboard.press('Escape')
            p.wait_for_function("RiftTest.paused")
            p.keyboard.press('Escape')
            p.wait_for_function("!RiftTest.paused")
        finally:b.close()
    r=h.detach(a,stream)
    (ENGINE/'reports'/'native-smoke.json').write_text(json.dumps(r,indent=2),encoding='utf8')
    print(r['tick'],r['dropped'],r['coalesced'],r['commands'],r['step_ms'],r['late_ms'])
    assert r['hash']==h.digest(a)
    assert all(r['commands']) and r['dropped']==0
