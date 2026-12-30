"""Pick all 10 player seats in the shipped lobby and send real keyboard input."""
from browser import *
from display_bench import opens
from multiplay import atomic_report
from rift import paired_roster

REPORTS=ENGINE/'reports'/'v2'
REPORTS.mkdir(parents=True,exist_ok=True)

def run(page):
    errors=opens(page,(ROOT/'峽谷對戰.html').as_uri()+'?measure=1&seed=27&teams=paired')
    heroes=json.loads((ENGINE/'play'/'data.js').read_text('utf8').split('=',1)[1].strip().removesuffix(';'))
    report={'rules':json.loads((ENGINE/'play'/'version.json').read_bytes())['rules'],'seats':[]}
    # Seed 27 moves all ten champions to the opposite side.
    lineup=[heroes['default_roster'][i] for i in paired_roster(27)]
    heroes=heroes['champions']
    for i,champion in enumerate(lineup):
        key=('w','q','e','q','w','q','q','e','q','q')[champion]
        page.locator(f'button[data-seat="{i}"]').click()
        page.locator('#enter').click()
        page.wait_for_function('i=>RiftTest.frame?.tick>=15 && RiftTest.frame.seat===i',arg=i)
        initial=page.evaluate('RiftTest.frame.me.pos')
        name=page.evaluate("RiftTest.frame.units.find(v=>v.seat===RiftTest.frame.seat).champion")
        assert name.lower()==heroes[champion]['key'],(i,name,heroes[champion]['key'])
        assert page.evaluate('RiftTest.ui.hero.key')==name.lower()
        assert page.locator('#portrait img').get_attribute('src').endswith('/'+name.lower()+'.png')
        if name=='Ezreal':
            q=page.locator('#skills [aria-label="Q"]')
            q.locator('.plus').click()
            assert not q.evaluate('el=>el===document.activeElement')
            q.focus()
            assert not page.evaluate("document.activeElement.matches('button')")
            page.keyboard.press('y')
            assert not page.evaluate('RiftTest.view.locked')
            for _ in range(6):
                page.keyboard.down('Space')
            page.keyboard.up('Space')
            page.keyboard.press('Enter')
            assert page.evaluate('RiftTest.view.locked && !RiftTest.view.aim')
            page.locator('#gold').click()
            assert not page.evaluate("document.activeElement.matches('button')")
            page.locator('#search').click()
            page.keyboard.type('long sword')
            assert page.locator('#search').input_value()=='long sword'
            page.locator('#search').fill('')
            page.keyboard.press('Escape')
        else:
            page.keyboard.press('Control+'+key)
        k='qwer'.index(key)
        page.wait_for_function('k=>RiftTest.frame.me.rank[k]===1',arg=k,timeout=4500)
        page.mouse.click(1330 if i<5 else 620,435 if i<5 else 685,button='right')
        page.wait_for_function("p=>Math.hypot(RiftTest.frame.me.pos.x-p.x,RiftTest.frame.me.pos.y-p.y)>35",arg=initial,timeout=4500)
        page.keyboard.down('Shift')
        page.keyboard.press(key)
        assert page.evaluate('!!RiftTest.view.aim')
        page.keyboard.up('Shift')
        assert page.evaluate('!RiftTest.view.aim')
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
    # A manual reroll always changes the draft but keeps the selected hero.
    before=page.locator('.row').evaluate_all('rows=>rows.map(r=>r.dataset.champion)')
    page.locator('[data-champion="garen"]').click()
    page.locator('#shuffle').click()
    after=page.locator('.row').evaluate_all('rows=>rows.map(r=>r.dataset.champion)')
    assert before!=after and sorted(before)==sorted(after)
    assert page.locator('.row.selected').get_attribute('data-champion')=='garen'
    page.locator('#enter').click()
    page.wait_for_function('RiftTest.frame?.tick>=15')
    page.keyboard.down('Tab')
    page.wait_for_selector('#scoreboard .scoreline')
    board=page.locator('.scoreline > img').evaluate_all("imgs=>imgs.map(i=>i.src.split('/').pop().split('.')[0])")
    assert board==after,(board,after)
    page.keyboard.up('Tab')
    assert not errors,errors
    report['errors']=errors
    atomic_report(REPORTS/'roster.json',report)
if __name__=='__main__':
    with sync_playwright() as pw:
        b=launch(pw)
        try:run(create_page(b))
        finally:b.close()
