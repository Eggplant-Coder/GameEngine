"""Run a genuine WASM tower-finisher replay in a disposable Chrome profile."""
import json
import subprocess
import tempfile
from pathlib import Path
from browser import ENGINE, create_page, launch, sync_playwright
from display_bench import opens


def check(page,tape):
    errors=opens(page,(ENGINE/'峽谷對戰.html').as_uri()+'?measure=1&seed=42')
    page.locator('#file').set_input_files(tape)
    page.wait_for_function('RiftTest.playing && RiftTest.frame?.tick>10')
    page.locator('#toggleSpeed').click()
    page.locator('#toggleSpeed').click()
    # HUD is driven by the interpolated sample, not the most recent
    # worker packet. At 4x playback the clocks can differ by several ticks.
    page.wait_for_function('RiftTest.ui.f?.sampleTick>=747',timeout=45000)
    page.keyboard.press('Escape')
    page.wait_for_function('RiftTest.paused')
    assert page.evaluate('RiftTest.ui.f.sampleTick') < 898
    assert page.locator('#feed>div').count()==1
    assert page.locator('#feed img[src$="/ashe.png"]').count()==1
    assert page.locator('#feed img[src$="/ezreal.png"]').count()==1
    page.keyboard.press('Escape')
    page.wait_for_function('!RiftTest.paused')
    page.keyboard.down('Tab')
    page.wait_for_selector('#scoreboard .respawn-count',timeout=4000)
    assert page.locator('.scoreline').count()==10
    assert '0 / 1 / 0' in page.locator('.scoreline').filter(
        has=page.locator('img[src$="/ezreal.png"]')).inner_text()
    page.wait_for_function('RiftTest.ui.f.sampleTick>=898')
    print('expiry sample (HUD, Worker, notices)',page.evaluate(
        '[RiftTest.ui.f.sampleTick, RiftTest.frame.tick, RiftTest.ui.f.kill_feed.length]'))
    assert page.evaluate('RiftTest.ui.f.kill_feed.length') == 0
    assert page.locator('#feed>div').count()==0
    assert page.locator('#scoreboard .respawn-count').count()==1
    page.keyboard.up('Tab')
    page.wait_for_function('RiftTest.stats.final',timeout=15000)
    final=page.evaluate('RiftTest.stats.final')
    assert final['verified'] and final['digest']==json.loads(tape.read_bytes())['hash'],final
    assert not errors,errors
    print('Chrome V7: WASM tower credit, TAB, clock, 4x, pause, expiry and replay digest verified')


if __name__=='__main__':
    (ENGINE/'tmp').mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=ENGINE/'tmp') as temp:
        path=Path(temp)/'tower.rift'
        subprocess.run(['node','reference/observation-v7.cjs',str(path)],cwd=ENGINE,check=True)
        with sync_playwright() as pw:
            browser=launch(pw)
            try:
                check(create_page(browser),path)
            finally:
                browser.close()
