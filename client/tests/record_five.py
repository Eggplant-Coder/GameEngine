"""Record 60 Hz client playback from the isolated P3.3 practice fixtures."""
import argparse
import json

from five_browser import DEST,HERE,ready,launch,sync_playwright
from record_roster import encode

# Seconds on the optional official player and matching local simulation step.
# No independent passive clip is listed for Amumu, Kassadin or Veigar.
PHASES=[
    [(2.13,32),(3.055,16),(.73,10),(2.42,29),(1.55,16)],
    [(None,38),(.72,19),(1.62,27),(.695,11),(.87,12)],
    [(None,18),(1.36,16),(4.075,14),(1.42,14),(1.85,11)],
    [(4.68,104),(.92,20),(2.66,26),(1.37,9),(3.72,86)],
    [(None,19),(.86,18),(1.82,39),(1.71,36),(.64,18)]
]


def record(args):
    folder=DEST/'motion'
    folder.mkdir(parents=True,exist_ok=True)
    with sync_playwright()as pw:
        b=launch(pw)
        try:
            p,errors=ready(b,2560,1440)
            p.evaluate((HERE/'five_motion.js').read_text('utf8'))
            cases=p.evaluate('motionProbe.all()')
            tick=p.evaluate('RiftContent.tick_ms')/1000
            if set(args.clips)-{row['slug'] for row in cases}:raise ValueError('Unknown preview clip')
            for row in cases:
                row['ref'],step=PHASES[row['seat']][row['key']]
                row['anchor']=round((step-row['start'])*tick+row['pre']/60,4)
                if args.clips and row['slug'] not in args.clips:continue
                if args.resume and (folder/(row['slug']+'.mp4')).is_file():continue
                p.evaluate('options=>motionProbe.start(options)',row)
                encode(p,row,DEST)
                if errors:raise RuntimeError(errors)
                print(row['slug'],row['frames'],row['anchor'],flush=True)
            if all((folder/(c['slug']+'.mp4')).is_file() for c in cases):
                data='const motions='+json.dumps(cases,indent=1)+';\n'
                (DEST/'motion-data.js').write_bytes(data.encode('utf8'))
        finally:b.close()


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('clips',nargs='*')
    parser.add_argument('--resume',action='store_true')
    record(parser.parse_args())
