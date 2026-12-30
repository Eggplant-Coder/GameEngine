"""Exercise the practice HUD and a return to regular play on a packaged client."""
from argparse import ArgumentParser
from pathlib import Path

from browser import ENGINE, launch, sync_playwright


def check(page, root, captures):
    errors = []
    page.on("pageerror", lambda err: errors.append(str(err)))
    page.set_default_timeout(12000)
    wait = page.wait_for_function

    def capture(name):
        if captures:
            page.screenshot(path=captures / (name + ".png"))

    def enter(button):
        page.click(button)
        wait("RiftTest.playing && !RiftTest.loading && RiftTest.frame?.tick > 0", timeout=90000)

    try:
        page.goto((root / "峽谷對戰.html").as_uri() + "?measure=1&seed=7250&teams=paired")
        wait("window.RiftTest?.ready", timeout=90000)
        vi = page.locator('.row[data-champion="vi"]')
        seat = int(vi.get_attribute("data-seat"))
        vi.click()
        capture("lobby")
        enter("#practiceStart")
        assert page.evaluate("RiftTest.frame.seat") == seat
        capture("practice")
        page.click("#practiceLevel")
        wait("RiftTest.frame.me.level === 2")
        page.keyboard.press("Control+q")
        wait("RiftTest.frame.me.rank[0] === 1")
        start_gold = page.evaluate("RiftTest.frame.me.gold")
        page.keyboard.press("g")
        wait("n => RiftTest.frame.me.gold >= n + 1000", arg=start_gold)
        page.click("#practiceToggle")
        assert page.is_hidden("#practiceActions")
        page.click("#practiceToggle")
        page.click("#practiceTeleport")
        page.click("#mini")
        wait("Math.hypot(RiftTest.frame.me.pos.x,RiftTest.frame.me.pos.y) < 180")
        start = page.evaluate("RiftTest.frame.me.pos")
        page.keyboard.press("t")
        page.mouse.click(950, 325)
        wait("p => Math.hypot(RiftTest.frame.me.pos.x-p.x,RiftTest.frame.me.pos.y-p.y)>100", arg=start)
        page.keyboard.press("t")
        page.keyboard.press("Escape")
        assert page.get_attribute("#practiceTeleport", "aria-pressed") == "false"
        assert not page.evaluate("RiftTest.paused")
        other = (seat + 5) % 10
        page.keyboard.down("Tab")
        page.click(f'#scoreboard button[data-i="{other}"]')
        page.keyboard.up("Tab")
        wait("i => RiftTest.frame.seat === i", arg=other)
        assert page.evaluate("RiftTest.frame.me.level === 1 && RiftTest.frame.me.gold < 1000")
        page.click("#practiceGold")
        wait("RiftTest.frame.me.gold >= 1000")
        page.keyboard.press("l")
        wait("RiftTest.frame.me.level === 2")
        page.click("#pauseBtn")
        assert page.is_hidden("#saveTape")
        enter("#restart")
        assert page.is_visible("#practiceTools")
        assert page.evaluate("RiftTest.frame.me.level === 1 && RiftTest.frame.me.gold < 1000")
        page.keyboard.press("Escape")
        page.click("#roster")
        enter("#enter")
        assert page.is_hidden("#practiceTools")
        page.keyboard.press("l")
        page.keyboard.press("g")
        wait("t => RiftTest.frame.tick >= t + 4", arg=page.evaluate("RiftTest.frame.tick"))
        assert page.evaluate("RiftTest.frame.me.level === 1 && RiftTest.frame.me.gold < 1000")
        page.keyboard.press("Escape")
        page.wait_for_selector("#saveTape", state="visible")
        assert not errors, errors
        print("Practice controls, both teleport targets, seat switch, restart and normal match passed")
    except Exception:
        print("Page errors", errors)
        print(page.evaluate("document.getElementById('error')?.innerText"))
        capture("failure")
        raise


if __name__ == "__main__":
    parser = ArgumentParser()
    parser.add_argument("--root", type=Path, default=ENGINE)
    parser.add_argument("--captures", type=Path)
    args = parser.parse_args()
    with sync_playwright() as pw:
        browser = launch(pw)
        try:
            check(browser.new_page(viewport={"width": 1366, "height": 768}), args.root.resolve(), args.captures)
        finally:
            browser.close()
