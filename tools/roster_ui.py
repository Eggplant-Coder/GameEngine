"""Pick all 10 player seats in the shipped lobby and send real keyboard input."""
from browser import *
from display_bench import opens
from multiplay import atomic_report

def run(page):
    errors=opens(page,(ROOT/'峽谷對戰.html').as_uri()+'?measure=1&seed=7004')
    heroes=json.loads((ENGINE/'content'/'champions.json').read_bytes())
    report={'rules':json.loads((ENGINE/'play'/'version.json').read_bytes())['rules'],'seats':[]}
    for i,key in enumerate(('w','q','e','q','w','q','q','e','q','q')):
        page.locator(f'button[data-seat="{i}"]').click()
        page.locator('#enter').click()
        page.wait_for_function('i=>RiftTest.frame?.tick>=15 && RiftTest.frame.seat===i',arg=i)
        initial=page.evaluate('RiftTest.frame.me.pos')
        name=page.evaluate("RiftTest.frame.units.find(v=>v.seat===RiftTest.frame.seat).champion")
        assert name.lower()==heroes[i]['key'],(i,name,heroes[i]['key'])
        page.keyboard.press('Control+'+key)
        k='qwer'.index(key)
        page.wait_for_function('k=>RiftTest.frame.me.rank[k]===1',arg=k,timeout=4500)
        page.mouse.click(1330 if i<5 else 620,435 if i<5 else 685,button='right')
        page.wait_for_function("p=>Math.hypot(RiftTest.frame.me.pos.x-p.x,RiftTest.frame.me.pos.y-p.y)>35",arg=initial,timeout=4500)
        page.keyboard.down('Shift')
        page.keyboard.press(key)
        page.keyboard.up('Shift')
        page.keyboard.press(key)
        page.wait_for_function("RiftTest.stats.applied.length>=3",timeout=4500)
        page.wait_for_function('!RiftTest.frame.me.casting',timeout=2500)
        page.keyboard.press('s')
        page.wait_for_function("RiftTest.stats.applied.length>=4",timeout=4500)
        row=page.evaluate("""()=>({seat:RiftTest.frame.seat,at:RiftTest.frame.tick,
             inputs:RiftTest.stats.inputs,receipt:RiftTest.stats.receipts,
             events:RiftTest.stats.applied,lost:RiftTest.stats.lost,errors:RiftTest.stats.errors,
             active:RiftTest.report().active,position:RiftTest.frame.me.pos})""")
        assert len(row['inputs'])>=4 and row['active']>0 and not row['lost'] and not row['errors'],row
        assert all(e[2]=='Applied' for e in row['events']),row
        assert all(r['i']==i and not r.get('error') for r in row['receipt']),row
        assert any('Cast'in j['kind']for j in row['inputs'] if isinstance(j['kind'],dict)),row
        assert not errors,errors
        row.update(champion=name,key=key,spawn=initial)
        report['seats'].append(row)
        print(i,name,key,len(row['events']),flush=True)
        page.keyboard.press('Escape')
        page.wait_for_function('RiftTest.paused')
        page.locator('#roster').click()
        page.wait_for_function('!RiftTest.playing')
    report['errors']=errors
    atomic_report(ENGINE/'reports'/'roster.json',report)
if __name__=='__main__':
    with sync_playwright() as pw:
        b=launch(pw)
        try:run(create_page(b))
        finally:b.close()
