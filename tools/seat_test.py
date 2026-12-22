"""Change both team and seat once the old event window has rolled over."""
from browser import *
from display_bench import opens
import sys
tape=Path(sys.argv[1]).resolve()
with sync_playwright() as pw:
    browser=launch(pw)
    try:
        page=create_page(browser)
        errors=opens(page,(ROOT/'峽谷對戰.html').as_uri()+'?measure=1')
        page.locator('#file').set_input_files(tape)
        page.wait_for_function("RiftTest.frame?.tick>5")
        for _ in range(4):page.locator('#toggleSpeed').click()
        page.wait_for_function("RiftTest.frame?.tick*RiftContent.tick_ms>180000 && RiftTest.frame.first_event>1024",timeout=55000)
        before=page.evaluate("RiftTest.stats.lost")
        results=[]
        for i in [6,7,0]:
            page.evaluate("i=>RiftTest.switchSeat(i)",i)
            page.wait_for_function("i=>RiftTest.frame.seat===i",arg=i)
            results.append(page.evaluate("""()=>({tick:RiftTest.frame.tick,seat:RiftTest.frame.seat,
                oldest:RiftTest.frame.first_event,lost:RiftTest.stats.lost})"""))
        print(before,results,flush=True)
        assert not errors and not before and all(not row['lost']for row in results)
        (ENGINE/'reports'/'seat-handoff.json').write_text(json.dumps(results,indent=2),encoding='utf8')
    finally:browser.close()
