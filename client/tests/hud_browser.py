"""End-to-end HUD checks against the local browser runtime."""
import argparse
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from presentation_browser import ENGINE, launch, load, sync_playwright


def controls(browser, write):
    p,errors=load(browser,1920,1080,'Rift')
    p.set_default_timeout(17000)
    p.on('requestfailed',lambda r:errors.append(r.url[-100:]))
    p.locator('.row[data-champion="ahri"]').click()
    p.locator('#practiceStart').click()
    p.wait_for_function('RiftTest.ui.f?.tick>=4&&!RiftTest.loading')
    for _ in range(4):
        p.keyboard.press('l')
    for k in 'qwe':
        p.keyboard.press('Control+'+k)
    p.keyboard.press('p')
    p.locator('#catalog [data-id="1056"]').first.click(button='right')
    p.wait_for_function("RiftTest.ui.f.me.items.includes(1056)")
    p.keyboard.press('Escape')
    p.mouse.move(1220,420)
    p.wait_for_function('RiftTest.ui.f.tick>108')
    assert p.locator('#skills').get_attribute('data-points').endswith('+2')
    assert p.locator('#skills .cost').all_text_contents()[:4]==['55','30','60','100']
    assert p.locator('#skills .lit').count()==3
    assert p.locator('#skills .plus:visible').count()==4
    locked=p.locator('#skills [aria-label="R"] .plus')
    assert locked.get_attribute('aria-disabled')=='true'
    locked.dispatch_event('click')
    assert p.evaluate('RiftTest.ui.f.me.rank[3]===0 && !RiftTest.view.aim')
    arrow=p.locator('#skills [aria-label="E"] .plus')
    arrow.hover()
    assert arrow.evaluate("""el=>getComputedStyle(el).backgroundImage.includes('hud-atlas.png')
        && getComputedStyle(el).getPropertyValue('--sx').trim()==='963'
        && document.getElementById('tip').getBoundingClientRect().bottom<el.getBoundingClientRect().top""")
    p.mouse.move(1220,420)
    assert p.locator('#passive img').evaluate('i=>i.naturalWidth===64')
    assert p.locator('#attrs b').count()==8
    if write:p.screenshot(path=str(Path(__file__).with_name('hud-after.jpg')),quality=93)
    # Use the real pointer over the canvas and controls, including while aiming.
    for w,h in [(1920,1080),(2560,1440),(3840,2160),(1366,768),(1280,720),(1024,768),(844,390),(390,844)]:
        p.set_viewport_size(dict(width=w,height=h))
        p.wait_for_function('([w,h])=>world.width===w&&world.height===h&&glass.width===w&&glass.height===h',arg=[w,h])
        p.wait_for_function('RiftTest.view.w===innerWidth&&RiftTest.view.h===innerHeight')
        tick=p.evaluate('RiftTest.ui.f.tick')
        p.wait_for_function('t=>RiftTest.ui.f.tick>=t+15',arg=tick)
        assert not p.evaluate('RiftTest.view.renderer.getContext().isContextLost()'),(w,h)
        bounds=p.evaluate("""()=>{
          const rect=id=>document.querySelector(id).getBoundingClientRect();
          const low=rect('.lower'),map=rect('.map-rim'),tools=rect('#tools'),lock=rect('#lock');
          const clear=r=>low.left>=r.right||low.right<=r.left||low.top>=r.bottom;
          return [low.left>=0,low.right<=innerWidth,clear(map),clear(tools),clear(lock),
            rect('#mini').width===rect('#mini').height,rect('#recall').right<map.left||clear(map)]
        }""")
        assert all(bounds),(w,h,bounds)
        mini=p.locator('#mini').bounding_box()
        p.mouse.move(mini['x']+mini['width']/2,mini['y']+mini['height']/2)
        cursors=p.evaluate("""()=>['body','#world','#mini','.map-rim','#lock'].map(
            s=>getComputedStyle(document.querySelector(s)).cursor)""")
        assert len(set(cursors))==1 and 'command.png' in cursors[0],(w,cursors)
    p.set_viewport_size(dict(width=1920,height=1080))
    p.wait_for_function('world.width===1920&&world.height===1080')
    assert not p.evaluate('RiftTest.view.renderer.getContext().isContextLost()')
    p.keyboard.down('Shift')
    p.keyboard.press('q')
    p.wait_for_function('!!RiftTest.view.aim')
    assert p.evaluate('getComputedStyle(world).cursor===getComputedStyle(mini).cursor')
    p.keyboard.up('Shift')
    p.locator('#skills [aria-label="Q"] .plus').click()
    p.wait_for_function("RiftTest.ui.f.me.rank[0]===2&&document.querySelector('#skills .cost').textContent==='65'")
    assert p.locator('#recall img').evaluate("i=>i.naturalWidth===64&&i.src.endsWith('/icons/Recall.png')")
    p.locator('#recall').click()
    p.wait_for_function("RiftTest.stats.inputs.some(e=>e.kind==='Recall')")
    p.keyboard.press('s')
    p.keyboard.press('b')
    p.wait_for_function("RiftTest.stats.inputs.filter(e=>e.kind==='Recall').length>=2")
    p.keyboard.press('s')
    p.locator('#gold').click()
    assert p.locator('#shop').is_visible()
    p.keyboard.press('Escape')
    assert not errors,errors
    print('HUD layout, minimap cursor, aiming, rank, resource costs, recall and shop OK',flush=True)
    p.close()


def replay(browser,write):
    # Seat 5 is finished by a turret after Ashe's attack. The ledger credits
    # Ashe. Only the actor changes between the ally and personal views.
    with TemporaryDirectory(dir=ENGINE/'tmp') as temp:
        file=Path(temp)/'check.rift'
        subprocess.run(['node','reference/observation-v7.cjs',str(file)],cwd=ENGINE,check=True)
        p,errors=load(browser,1920,1080,'Rift')
        p.locator('#file').set_input_files(file)
        p.wait_for_function('RiftTest.playing&&RiftTest.ui.f?.tick>5')
        p.evaluate('RiftTest.switchSeat(6)')
        p.wait_for_function('RiftTest.ui.f?.seat===6')
        p.locator('#toggleSpeed').click()
        p.locator('#toggleSpeed').click()
        timer=p.locator('#party [data-seat-id="5"] .ally-timer')
        p.wait_for_function("RiftTest.ui.f?.scoreboard[5].dead")
        assert timer.is_visible() and timer.inner_text().endswith('s')
        assert p.locator('#feed .enemy').count()==1
        assert p.locator('#enemyScore').inner_text()=='1'
        if write:p.screenshot(path=str(Path(__file__).with_name('hud-replay.jpg')),quality=93)
        p.evaluate('RiftTest.switchSeat(5)')
        p.wait_for_function('RiftTest.ui.f?.seat===5')
        assert p.locator('#death').is_visible()
        assert p.locator('#kda').inner_text()=='0 / 1 / 0'
        p.wait_for_function('!RiftTest.ui.f.scoreboard[5].dead')
        assert not p.locator('#death').is_visible()
        p.wait_for_function('RiftTest.stats.final?.verified===true')
        assert not errors,errors
        print('V7 team and personal respawn, credited kill and replay digest OK')
        p.close()


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--write',action='store_true')
    args=parser.parse_args()
    with sync_playwright()as pw:
        for check in (replay,controls):
            browser=launch(pw)
            try:check(browser,args.write)
            finally:browser.close()
