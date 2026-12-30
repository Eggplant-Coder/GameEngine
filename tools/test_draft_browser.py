"""P3.4. Exercise the normal lobby, not the scripted six-level exercise."""
import argparse
from browser import ENGINE, launch, sync_playwright

ADDITIONS = [('nasus',1),('amumu',7),('kassadin',3),('blitzcrank',9),('veigar',8)]


def check_catalog(page):
    errors = []
    page.on('pageerror', lambda e: errors.append(str(e)))
    page.on('requestfailed', lambda r: errors.append(r.url[-140:]))
    page.goto((ENGINE/'引擎數值.html').as_uri())
    check = page.evaluate(r"""()=>{
        const rows = {}, invalid = [];
        for (const [i,kit] of RiftContent.abilities.entries()){
            document.querySelector('[data-i="'+i+'"]').click();
            for (const j of [0,1,2,3,4]){
                document.querySelector('[data-j="'+j+'"]').click();
                const key = kit.key+'.'+'PQWER'[j];
                const content = document.querySelector('#data').innerText;
                if (/undefined|NaN|\[object Object\]/.test(content) ||
                    JSON.parse(document.querySelector('.sg-source pre').textContent).name!==kit.spells[j].name)
                    invalid.push(key);
                rows[key] = content;
            }
        }
        return {count:Object.keys(rows).length,invalid,w:rows['amumu.W'],r:rows['kassadin.R']};
    }""")
    assert not errors, errors
    assert check['count'] == 75 and not check['invalid'], check['invalid']
    assert '每秒消耗魔力' in check['w'] and '40 / 80 / 160 / 320 / 640' in check['r']
    print('Catalog showed all 75 spell slots including continuous and stacking costs', flush=True)
    page.close()


def check(page, practice):
    errors=[]
    page.on('pageerror',lambda e:errors.append(str(e)))
    page.on('requestfailed',lambda r:errors.append(r.url[-140:]))
    page.set_default_timeout(60000)
    wait=page.wait_for_function
    page.goto((ENGINE/'峽谷對戰.html').as_uri()+'?measure=1&seed=7250')
    wait('window.RiftTest?.ready')
    assert page.locator('.pick').count()==15
    assert page.evaluate('RiftTest.ui.lineup.map(h=>h.key).join()===RiftDraft.deal(7250,0).join()')
    for hero,seat in ADDITIONS:
        page.locator(f'.row[data-seat="{seat}"]').click()
        allowed=page.evaluate('i=>RiftDraft.pools[i%5]',seat)
        assert sorted(page.locator('.pick:enabled').evaluate_all('list=>list.map(e=>e.dataset.pick)'))==sorted(allowed)
        page.locator(f'[data-pick="{hero}"]').click()
        wait("h=>RiftTest.view.preview?.key===h+'-base'",arg=hero)
        chosen=page.locator('.row.selected')
        assert chosen.get_attribute('data-champion')==hero
        assert int(chosen.get_attribute('data-seat'))==seat
        before=page.evaluate('RiftTest.ui.lineup.map(h=>h.key)')
        page.click('#shuffle')
        lineup=page.evaluate('RiftTest.ui.lineup.map(h=>h.key)')
        assert before!=lineup and lineup[seat]==hero and len(set(lineup))==10
        assert page.locator('#abilities img').count()==4
        assert page.evaluate('Array.from(document.querySelectorAll(".pick img, #abilities img")).every(el=>el.naturalWidth>0)')
        page.click('#practiceStart' if practice else '#enter')
        wait("s=>RiftTest.frame?.seat===s && !RiftTest.loading && RiftTest.frame.tick>=10",arg=seat)
        # Opponents that were never in sight can have no public TAB row yet.
        tab=page.evaluate('RiftTest.frame.tab.map(u=>u.champion?.toLowerCase()??null)')
        assert all(k is None or k==lineup[i] for i,k in enumerate(tab))
        assert tab[seat]==hero
        assert page.evaluate('RiftTest.frame.me.level')==1
        assert page.locator('#practiceTools').is_visible()==practice
        assert page.evaluate('RiftTest.ui.hero.key')==hero
        assert page.evaluate('RiftTest.view.fx.extra.packs.has(RiftTest.frame.tab[RiftTest.frame.seat].champion)')
        page.keyboard.press('Control+q')
        wait('RiftTest.frame.me.rank[0]===1')
        if practice:
            page.keyboard.press('l')
            wait('RiftTest.frame.me.level===2')
            assert page.evaluate('RiftTest.frame.units.filter(u=>u.champion).every(u=>!u.moving.x&&!u.moving.y)')
        else:
            assert page.evaluate('RiftTest.frame.tab.some((c,i)=>i!==RiftTest.frame.seat && c.items.some(Boolean))')
        page.keyboard.down('Tab')
        wait('document.querySelectorAll(".scoreline").length===10')
        other=seat//5*5+(seat+1)%5
        page.click(f'#scoreboard button[data-i="{other}"]')
        page.keyboard.up('Tab')
        wait('i=>RiftTest.frame.seat===i',arg=other)
        wait('t=>RiftTest.frame.tick>=t+12',arg=page.evaluate('RiftTest.frame.tick'))
        if not practice:
            wait('i=>RiftTest.frame.tab[i].items.some(Boolean)',arg=seat)
        page.keyboard.press('Escape')
        page.click('#roster')
        wait('!RiftTest.playing&&RiftTest.ready')
        assert not errors,errors
        print(hero,seat,'practice' if practice else 'normal','passed',flush=True)


if __name__=='__main__':
    args=argparse.ArgumentParser()
    args.add_argument('--normal',action='store_true')
    run=args.parse_args()
    with sync_playwright() as pw:
        browser=launch(pw)
        try:
            if not run.normal:
                check_catalog(browser.new_page())
            check(browser.new_page(viewport=dict(width=1366,height=768)),not run.normal)
        finally:
            browser.close()
