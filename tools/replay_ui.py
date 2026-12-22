"""Exercise saving and importing a local .rift recording in the real UI."""
import json,sys,time
from browser import *
from display_bench import opens,enter
from audit import audit
REPORTS=ENGINE/'reports'/'v2'
REPORTS.mkdir(parents=True,exist_ok=True)

target=REPORTS/'player-sample.rift'
with sync_playwright() as pw:
    browser=launch(pw)
    try:
        page=create_page(browser)
        errors=opens(page,(ROOT/'峽谷對戰.html').as_uri()+'?measure=1&seed=7020')
        page.locator('[data-champion="ahri"]').click()
        enter(page)
        page.keyboard.press('Control+q')
        page.wait_for_function('RiftTest.frame.me.rank[0]===1')
        page.mouse.click(1400,380,button='right')
        page.wait_for_timeout(450)
        page.keyboard.press('q')
        page.wait_for_function('RiftTest.frame.me.ready[0]>0')
        page.wait_for_timeout(900)
        page.keyboard.press('s')
        page.wait_for_timeout(3100)
        page.keyboard.press('Escape')
        page.wait_for_function('RiftTest.paused')
        capture=page.evaluate('RiftTest.frame.tick')
        with page.expect_download() as result:page.locator('#saveTape').click()
        result.value.save_as(target)
        saved=json.loads(target.read_bytes())
        assert saved['version']==2 and saved['until']==capture
        page.locator('#roster').click()
        page.locator('#file').set_input_files(target)
        page.wait_for_function('RiftTest.playing&&RiftTest.frame?.tick>10')
        page.locator('#toggleSpeed').click()
        page.locator('#toggleSpeed').click()
        page.wait_for_function('RiftTest.stats.final')
        final=page.evaluate('RiftTest.stats.final')
        assert final['verified'] and final['digest']==saved['hash'],(saved['hash'],final)
        assert not errors,errors
        print('Original speed to tick',capture,'4x replay verified',saved['hash'],flush=True)
    finally:browser.close()
d=audit([target],1)
assert not d['failures'] and d['replays']==1
(REPORTS/'ui-replay.json').write_text(json.dumps(d,indent=2),encoding='utf8')
