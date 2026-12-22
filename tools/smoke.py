"""Offline 5v5 black-box browser and player input smoke tests."""
from browser import *
import time,sys
REPORTS=ENGINE/'reports'/'v2'
REPORTS.mkdir(parents=True,exist_ok=True)

def run(page):
    logs=[]
    page.on('pageerror',lambda err:logs.append(str(err)))
    page.on('console',lambda m:print(m.type,m.text[:240]) if m.type in ('warning','error') else None)
    page.on('requestfailed',lambda r:logs.append((r.url[:180],r.failure)))
    page.set_default_timeout(30000)
    uri=(ROOT/'峽谷對戰.html').as_uri()
    page.goto(uri+'?measure=1&seed=7001&teams=fixed')
    page.wait_for_function("window.RiftTest?.ready || !document.getElementById('error').hidden")
    if logs or not page.locator('#error').is_hidden():raise AssertionError((logs,page.locator('#error p').text_content()))
    shot=lambda name:page.screenshot(path=str(REPORTS/(name+'.png')))
    shot('champion-select')
    page.locator('button[data-seat="8"]').click()
    assert page.locator('#name').text_content()=='拉克絲'
    page.locator('button[data-seat="0"]').click()
    page.locator('#enter').click()
    page.wait_for_function("window.RiftTest?.frame?.tick>=25 || !document.getElementById('error').hidden")
    if logs or not page.locator('#error').is_hidden():raise AssertionError((logs,page.locator('#error p').text_content()))
    page.keyboard.press('Control+w')
    page.wait_for_function("RiftTest.frame.me.rank[1]===1")
    page.keyboard.press('p')
    page.locator('#catalog [data-id="1055"]').click()
    shot('shop')
    page.locator('#buy').click()
    page.wait_for_function("RiftTest.frame.me.items[0]===1055")
    page.keyboard.press('Escape')
    page.mouse.move(1430,380)
    page.mouse.click(1430,380,button='right')
    page.wait_for_timeout(1800)
    shot('live-spawn')
    page.keyboard.press('w')
    page.wait_for_function("RiftTest.frame.me.casting==='W' && RiftTest.frame.me.ready[1]>RiftTest.frame.tick")
    release=page.evaluate('RiftTest.frame.me.release')
    page.wait_for_function("at=>!RiftTest.frame.me.casting && RiftTest.frame.tick>at",arg=release)
    ward_count=page.evaluate("RiftTest.frame.me.wards")
    page.mouse.move(1050,490)
    page.keyboard.press('4')
    page.wait_for_function("n=>RiftTest.frame.me.wards===n-1",arg=ward_count)
    initial=page.evaluate("""()=>({applied:RiftTest.stats.applied,receipts:RiftTest.stats.receipts,
        wards:RiftTest.frame.me.wards,release:RiftTest.frame.me.release})""")
    commands=initial['receipts']
    assert len(commands)==5,commands
    assert all(any(seq==r['seq'] and event=='Applied' and tick==r['tick'] for seq,tick,event,_ in initial['applied'])for r in commands),initial
    cast=commands[3]['tick']
    assert release-cast==8 and release<commands[4]['tick'],initial
    page.keyboard.press('Escape')
    page.wait_for_function("RiftTest.paused")
    t=page.evaluate("RiftTest.frame.tick");page.wait_for_timeout(180)
    assert t==page.evaluate("RiftTest.frame.tick")
    page.keyboard.press('Escape')
    page.wait_for_function("!RiftTest.paused")
    page.keyboard.down('Tab')
    page.locator('#scoreboard [data-i="6"]').click()
    page.keyboard.up('Tab')
    page.wait_for_function("RiftTest.frame.seat===6")
    page.wait_for_timeout(500);shot('red-top')
    page.keyboard.press('y')
    mini=page.locator('#mini').bounding_box()
    page.mouse.click(mini['x']+mini['width']/2,mini['y']+mini['height']/2)
    page.wait_for_timeout(800);shot('mid-view')
    page.keyboard.press('Space')
    page.wait_for_timeout(1200)
    result=page.evaluate("""()=>{const {stats,frame}=RiftTest;return {loaded:stats.loaded,first:stats.firstFrame,tick:frame.tick,at:frame.me.pos,errors:stats.errors,lost:stats.lost,
      inputs:stats.inputs,receipts:stats.receipts,frames:stats.frames.length,perf:RiftTest.report(),clock:stats.gameClock}}""")
    result.update(acknowledged=initial['applied'],wards_left=initial['wards'],cast_tick=cast,
        release_tick=release,windup_ticks=release-cast)
    assert not logs,logs
    assert not result['errors']
    assert result['lost']==0
    print(json.dumps(result,ensure_ascii=False))
    return result
if __name__=='__main__':
    with sync_playwright() as p:
        b=launch(p)
        try:
            page=create_page(b)
            row=run(page)
            (REPORTS/'smoke.json').write_text(json.dumps(row,indent=2),encoding='utf8')
        finally:b.close()
