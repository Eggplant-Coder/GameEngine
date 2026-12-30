"""Exercise saving and importing a local .rift recording in the real UI."""
import json,sys,time
from browser import *
from display_bench import opens,enter
from audit import audit, EXE
release=json.loads((ENGINE/'play/version.json').read_bytes())
REPORTS=ENGINE/'reports'/release['version']
REPORTS.mkdir(parents=True,exist_ok=True)

def check_incompatible_replays(page,champion):
    # Keep the same page, selection, WebGL renderer and Worker for every retry.
    page.evaluate("()=>{window.initialView=RiftTest.view}")
    before=page.evaluate("RiftTest.ui.lineup.map(h=>h.key)")
    old=ENGINE/'releases/R001.A001.B0001/sample.rift'
    # Test the current header even on a local build without a sealed sample.
    data=dict(release['release'],version=release['formats']['replay_json'],
              digest_version=release['formats']['replay_digest'],
              rules_fingerprint=list(bytes.fromhex(release['rules_fingerprint'])))
    def upload(obj):
        return dict(name='test.rift',mimeType='application/json',buffer=json.dumps(obj).encode())
    cases=[
        (ENGINE/'releases/R004.A001.B0005/sample.rift','R004.A001.B0005','遊戲規則','click'),
        (old,'R001.A001.B0001','遊戲規則','click'),
        (old,'R001.A001.B0001','遊戲規則','Enter'),
        (upload({'version':2}),'V2','格式','Escape'),
        (upload({**data,'digest_version':0}),release['version'],'摘要','click'),
        (upload({**data,'rules_fingerprint':[0]*32}),release['version'],'指紋','click'),
    ]
    for source,recorded,reason,button in cases:
        with page.expect_file_chooser() as picker:
            page.locator('#openTape').click()
        picker.value.set_files(source)
        page.wait_for_selector('#replayNotice[open], #error:not([hidden])',timeout=5000)
        assert page.locator('#error').is_hidden(),page.locator('#error p').text_content()
        dialog=page.get_by_role('dialog',name='回放版本不相容')
        assert recorded in dialog.locator('dd').nth(0).inner_text()
        assert release['version'] in dialog.locator('dd').nth(1).inner_text()
        assert reason in dialog.inner_text()
        assert not page.evaluate('RiftTest.playing')
        ok=dialog.get_by_role('button',name='確定')
        if button=='click':ok.click()
        else:page.keyboard.press(button)
        dialog.wait_for(state='hidden')
        assert page.locator('#lobby').is_visible() and page.locator('#enter').is_enabled()
        assert page.locator('.row.selected').get_attribute('data-champion')==champion
        assert page.evaluate('window.initialView===RiftTest.view && !RiftTest.playing && !RiftTest.stats.errors.length')
        assert page.evaluate('RiftTest.ui.lineup.map(h=>h.key)')==before
    print('Replay mismatch, legacy format, keyboard dismissal and selection retention OK', flush=True)

target=REPORTS/'player-sample.rift'
with sync_playwright() as pw:
    browser=launch(pw)
    try:
        page=create_page(browser)
        paired='--paired' in sys.argv
        errors=opens(page,(ROOT/'峽谷對戰.html').as_uri()+'?measure=1&seed=7020'+('&teams=paired' if paired else ''))
        if paired:
            page.locator('[data-champion="ahri"]').click()
        else:
            page.locator('.row[data-seat="3"]').click()
            page.locator('[data-pick="veigar"]').click()
        check_incompatible_replays(page,'ahri' if paired else 'veigar')
        picks=page.evaluate("RiftTest.ui.lineup.map(h=>h.key)")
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
        assert [name.lower() for name in saved['roster']]==picks
        assert saved['version']==release['formats']['replay_json'] and saved['until']==capture
        assert {k:saved[k] for k in ('r','a','b')}==release['release']
        page.locator('#roster').click()
        page.locator('#file').set_input_files(target)
        page.wait_for_function('RiftTest.playing&&RiftTest.frame?.tick>10')
        unexpected=[]
        page.on('download',lambda d:unexpected.append(d.suggested_filename))
        page.locator('#toggleSpeed').click()
        page.locator('#toggleSpeed').click()
        page.wait_for_function('RiftTest.stats.final')
        final=page.evaluate('RiftTest.stats.final')
        assert final['verified'] and final['digest']==saved['hash'],(saved['hash'],final)
        assert not unexpected,unexpected
        assert not errors,errors
        print('Original speed to tick',capture,'4x replay verified',saved['hash'],flush=True)
    finally:browser.close()
# The GUI runs the published binary set, even when target/ is absent or
# contains an unrelated local build.
d=audit([target],1,executable=ENGINE/'play'/EXE.name)
assert not d['failures'] and d['replays']==1
(REPORTS/'ui-replay.json').write_text(json.dumps(d,indent=2),encoding='utf8')
