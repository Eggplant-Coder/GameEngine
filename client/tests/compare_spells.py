"""Side-by-side screenshots for the local Client. Input images stay external.

Pass the thirteen supplied 3840x2160 PNGs, in order, after the options. One
pair uses identical crop dimensions and zoom on both sides. No reference
pixels enter the Client. This test opens only local pages and writes only
the comparison panels in this directory.
"""
import argparse
import base64
import json
from pathlib import Path

from presentation_browser import ENGINE, launch, load, sync_playwright

HERE = Path(__file__).resolve().parent
CASES = [
 [
  "ahri-q",
  "阿璃   /   Q",
  [
   [1, "去程 · 亮起", 25, 0, 2587, 979, 0.72, 0.53],
   [2, "去程 · 拉伸", 15, 0, 2265, 977, 0.72, 0.53],
   [3, "回程", 45, 0, 2135, 980, 0.28, 0.53]
  ],
  1100,
  480
 ],
 [
  "ahri-e",
  "阿璃   /   E",
  [
   [4, "側面 · 飛行", 20, 24, 2198, 742, 0.76, 0.61],
   [5, "側面 · 煙霧", 21, 18, 2072, 697, 0.76, 0.6],
   [6, "側面 · 雙帶", 22, 15, 2014, 672, 0.76, 0.58],
   [7, "斜向 · 立體輪廓", 22, -44, 1742, 972, 0.7, 0.31]
  ],
  1120,
  570
 ],
 [
  "lux-q",
  "拉克絲   /   Q",
  [
   [8, "飛行 · 光點與拖尾", 27, 0, 2424, 595, 0.77, 0.43],
   [13, "命中 · 定身與穿透", 37, 0, 2610, 609, 0.32, 0.54]
  ],
  1100,
  600
 ],
 [
  "lux-w",
  "拉克絲   /   W",
  [
   [9, "雙光點 · 轉至接近重疊", 23, 0, 2014, 614, 0.5, 0.5],
   [10, "雙光點 · 展開", 17, 0, 1962, 615, 0.5, 0.5]
  ],
  1840,
  570
 ],
 [
  "lux-e",
  "拉克絲   /   E",
  [
   [11, "飛行", 24, 0, 2380, 620, 0.59, 0.48],
   [12, "落地 · 持續區域", 53, 0, 2475, 730, 0.5, 0.48]
  ],
  1100,
  660
 ]
]
def scenarios(groups):
    for name, title, frames, w, h in groups:
        hero, key = name.split('-')
        slot = key.upper()
        for number, label, n, angle, x, y, ax, ay in frames:
            case = dict(seat=3 if hero=="ahri" else 8, slot=slot, n=n, angle=angle, label=label,
                        width=w, height=h, ax=ax, ay=ay, x=x, y=y, number=number)
            if name=="ahri-q":
                case['back'] = (number==3)
            if number==12:
                case['mode']="field"
            elif number==13:
                case['mode']="root"
            elif name=="lux-w":
                case['mode']="shield"
            yield case


def run(browser, groups, files):
    page, errors = load(browser,3840,2160)
    page.add_script_tag(path=str(ENGINE/'client/core.js'))
    captures = list(scenarios(groups))
    records = page.evaluate((HERE/'skin0_capture.js').read_text('utf8'), captures)
    assert not errors, errors
    page.close()
    board = browser.new_page()
    compose = (HERE/'skin0_compare.js').read_text('utf8')
    offset = 0
    for name, title, frames, _, _ in groups:
        cases = captures[offset:offset+len(frames)]
        for j, case in enumerate(cases):
            i=case['number']-1
            record = records[offset+j]
            case.update(record)
            case['reference']="data:image/png;base64,"+base64.b64encode(files[i].read_bytes()).decode()
        offset += len(frames)
        report = board.evaluate(compose, dict(title=title, rows=cases))
        path = HERE/('P4-'+name+'.webp')
        path.write_bytes(base64.b64decode(report['screen'].split(',',1)[1]))
        print(name, report['observations'], flush=True)
    board.close()


if __name__=='__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', help="comma-separated group names, e.g. ahri-q,lux-e")
    parser.add_argument('screens', nargs=13, type=Path)
    args=parser.parse_args()
    groups=[case for case in CASES if not args.only or case[0] in args.only.split(',')]
    if not groups:
        parser.error("No matching spell group")
    with sync_playwright() as pw:
        browser=launch(pw)
        try:
            run(browser, groups, args.screens)
        finally:
            browser.close()
