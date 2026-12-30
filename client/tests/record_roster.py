"""Record real 60-Hz Client playback. One playable clip per ability."""
import argparse
import base64
import json
import subprocess
from pathlib import Path
from roster_browser import ENGINE,OUT,ready,launch,sync_playwright

HERE=Path(__file__).resolve().parent
FFMPEG=ENGINE.parent/'.cuda/Scripts/ffmpeg.exe'
CLOCKS=[[2.23,4.72,0.79,0.73,0.9],[4.26,1.95,1.075,2.13,1.55],[3.97,1.425,0.98,0.9,2.65],[0.78,1.425,0.375,0.72,1.075],[4.84,3.7,3.39,1.25,1.95],[None,0.86,1.3,0.9,1.21],[9.8,1.83,2.02,1.08,2.04],[2.81,3.175,3.175,2.3,2.475],[1.65,1.42,0.98,3.17,1.28],[1.94,1.25,2.12,2.65,3]]
SAMPLES=[[18,159,15,20,18],[278,10,9,28,20],[136,5,25,8,7],[290,43,6,20,13],[99,16,77,18,32],[115,16,29,12,40],[207,22,19,7,162],[24,39,102,16,47],[43,31,19,44,34],[62,20,45,21,39]]


def encode(p,case,folder=OUT):
    clip=folder/'motion'/(case['slug']+'.mp4')
    tmp=clip.with_suffix('.tmp.mp4')
    args=[str(FFMPEG),'-hide_banner','-loglevel','error','-y','-f','image2pipe','-framerate','60','-c:v','mjpeg',
          '-i','pipe:0','-an','-c:v','libx264','-pix_fmt','yuv420p','-threads','3','-preset','fast','-crf','18',
          '-movflags','+faststart',str(tmp)]
    with subprocess.Popen(args,stdin=subprocess.PIPE,creationflags=subprocess.CREATE_NO_WINDOW)as encoder:
        try:
            for offset in range(0,case['frames'],10):
                frames=p.evaluate('n=>window.motionProbe.next(n)',min(10,case['frames']-offset))
                for f in frames:
                    encoder.stdin.write(base64.b64decode(f))
        finally:
            encoder.stdin.close()
        if encoder.wait():raise RuntimeError('encoding failed '+case['slug'])
    subprocess.run([str(FFMPEG),'-v','error','-xerror','-i',str(tmp),'-f','null','-'],check=True,
                   creationflags=subprocess.CREATE_NO_WINDOW)
    tmp.replace(clip)


def record(args):
    (OUT/'motion').mkdir(parents=True,exist_ok=True)
    with sync_playwright()as pw:
        b=launch(pw)
        try:
            p,errors=ready(b)
            p.evaluate((HERE/'roster_motion.js').read_text('utf8'))
            cases=p.evaluate('motionProbe.all()')
            for row in cases:
                i,j=row['seat'],row['key']
                row['ref']=CLOCKS[i][j]
                row['anchor']=round((SAMPLES[i][j]-row['start'])*.033+row['pre']/60,4)
                if args.clips and row['slug'] not in args.clips:continue
                if args.resume and (OUT/'motion'/(row['slug']+'.mp4')).is_file():continue
                p.evaluate('options=>motionProbe.start(options)',row)
                encode(p,row)
                if errors:raise RuntimeError(errors)
                print(row['slug'],row['frames'],row['anchor'],flush=True)
            text='const motions='+json.dumps(cases,indent=1,ensure_ascii=False)+';\n'
            (OUT/'motion-data.js').write_text(text,encoding='utf8')
        finally:b.close()


if __name__=='__main__':
    ap=argparse.ArgumentParser()
    ap.add_argument('clips',nargs='*')
    ap.add_argument('--resume',action='store_true')
    record(ap.parse_args())
