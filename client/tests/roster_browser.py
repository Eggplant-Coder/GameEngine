"""Real cast review. Writes Client test artifacts only."""
import argparse
import base64
import json
from pathlib import Path
from presentation_browser import ENGINE,launch,load,sync_playwright

HERE=Path(__file__).resolve().parent
OUT=HERE/'roster'


def ready(b,width=1920,height=1080):
    page,errors=load(b,width,height)
    page.add_script_tag(path=str(ENGINE/'client/core.js'))
    for script in ('roster_scenes.js','roster_review.js'):
        page.add_script_tag(path=str(HERE/script))
    page.evaluate("RosterReview.warm()")
    return page,errors


def run(args):
    with sync_playwright() as pw:
        b=launch(pw)
        try:
            page,errors=ready(b,2560 if args.hd else 1920,1440 if args.hd else 1080)
            if args.darius_impact or args.directions or args.groups:
                if args.darius_impact:
                    impact=page.evaluate((HERE/'darius_impact.js').read_text('utf8'))
                    if errors:raise ValueError(errors)
                    still=base64.b64decode(impact.pop('still').split(',')[1])
                    if not args.check:(HERE/'Darius-R-impact.webp').write_bytes(still)
                    print('Darius.R',impact,flush=True)
                for job,name in [(args.directions,'roster_directions'),(args.groups,'roster_groups')]:
                    if job:
                        print(name,page.evaluate((HERE/(name+'.js')).read_text('utf8')),flush=True)
                        if errors:raise ValueError(errors)
                return
            result=[]
            if not args.check:OUT.mkdir(exist_ok=True)
            for i in (args.seats or range(10)):
                report=page.evaluate("(o)=>RosterReview.run(o)",dict(i=i,small=False))
                if errors:raise ValueError(errors)
                hero=report['summary'][0]['label'].split('.')[0].lower()
                data=base64.b64decode(report['screen'].split(',')[1])
                if not args.check:(OUT/(hero+'.webp')).write_bytes(data)
                result.extend(report['summary'])
                print(hero,len(data),[x['peak'] for x in report['summary']],flush=True)
            if not args.seats and not args.check:
                (OUT/'evidence.json').write_text(json.dumps(result,ensure_ascii=False,indent=1),encoding='utf8')
        finally:b.close()


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--check',action='store_true',help='Exercise all casts without writing images')
    parser.add_argument('--hd',action='store_true',help='Use a native 2560 x 1440 viewport')
    parser.add_argument('--directions',action='store_true')
    parser.add_argument('--groups',action='store_true')
    parser.add_argument('--darius-impact',action='store_true',help='Verify the isolated R hit and render its close-up')
    parser.add_argument('seats',nargs='*',type=int)
    run(parser.parse_args())
