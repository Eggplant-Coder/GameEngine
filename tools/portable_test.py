"""Smoke-test both file:// entry points and reject resources outside this checkout."""
from pathlib import Path
from urllib.parse import unquote, urlsplit
from browser import ENGINE, launch, create_page, sync_playwright
from verify_content import verify

def test_offline_client():
    verify()
    errors = []
    files = set()

    def check(request):
        url = urlsplit(request.url)
        if url.scheme in ("blob", "data", "about"):
            return
        path = Path(unquote(url.path).lstrip("/")).resolve()
        if url.scheme != "file" or url.netloc or not path.is_relative_to(ENGINE):
            errors.append(request.url[:180])
        else:
            files.add(path)

    with sync_playwright() as pw:
        browser = launch(pw)
        try:
            page = create_page(browser)
            page.on("request", check)
            page.on("requestfailed", lambda req: errors.append(req.url[:180]))
            page.on("pageerror", lambda err: errors.append(str(err)))
            page.goto((ENGINE / "引擎數值.html").as_uri())
            page.wait_for_selector(".angle")
            page.goto((ENGINE / "峽谷對戰.html").as_uri() + "?measure=1&seed=7001")
            page.wait_for_selector("#lobby.ready", timeout=45000)
            page.locator("#enter").click()
            page.wait_for_function("RiftTest.frame?.tick >= 60")
            assert not page.evaluate("RiftTest.stats.errors.length")
            assert not errors, errors
            for asset in (ENGINE / "client/assets/maps/scene").glob("*.js"):
                if asset.name != "nav.js":
                    assert asset in files, asset
            assert ENGINE / "play/terrain.js" in files
            assert ENGINE / "client/assets/maps/scene/nav.js" not in files
            assert len([f for f in files if f.parent == ENGINE / "play/models"]) == 37
            print(len(files), "unique local files, 37 models, no external resources")
        finally:
            browser.close()

if __name__ == "__main__":
    test_offline_client()
