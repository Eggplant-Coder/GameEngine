"""Read-only availability and draw smoke test for the pre-existing entry."""
from browser import *
import hashlib
def check():
    f=ROOT.parent/'上路對練.html'
    if not f.is_file():raise SystemExit('Legacy workspace not installed. This optional check requires the 1v1 project.')
    digest=hashlib.sha256(f.read_bytes()).hexdigest()
    with sync_playwright() as p:
        browser=launch(p)
        try:
            page=create_page(browser)
            errors=[];page.on('pageerror',lambda error:errors.append(str(error)))
            page.goto(f.as_uri())
            page.wait_for_function("typeof RiftScene!=='undefined'&&RiftScene.ready",timeout=60000)
            page.wait_for_timeout(400)
            result=page.evaluate("""()=>({title:document.title,canvases:[...document.querySelectorAll('canvas')].map(c=>[c.width,c.height]),active:document.getElementById('map').getAttribute('aria-pressed'),scene:RiftScene.ready})""")
            result.update(errors=errors,sha256=digest)
            assert not errors and result['scene'] and result['active']=='true'
            assert hashlib.sha256(f.read_bytes()).hexdigest()==digest
            print(result)
            (ENGINE/'reports/legacy.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf8')
        finally:browser.close()
if __name__=='__main__':check()
