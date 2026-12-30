import argparse
import base64
import json
import math
import subprocess
import wave
from pathlib import Path
from tempfile import TemporaryDirectory

from record_roster import FFMPEG, encode
from world_browser import DEST,ready,launch,sync_playwright

# (last simulation tick, thumbnail, crop width at 1920 CSS pixels).
CASES={
    'red-alert':(175,13,1610),
    'blue-alert':(175,14,1610),
    'red-tower':(238,77,1230),
    'blue-tower':(238,80,1230),
    'dragon':(410,78,1400),
    'elder':(485,79,1550),
    'herald':(614,78,1330),
    'crab':(164,76,986),
    'grub':(499,61,1150),
    'last-hit':(214,42,1100)
}


def grub_durations():
    # A fast offline render must release voices on the display clock.
    root=DEST.parent.parent/'assets/audio'
    durations={}
    for pattern in ('attacks/ashe-*.wav','world/tower-*.wav'):
        for path in root.glob(pattern):
            with wave.open(str(path),'rb') as wav:
                durations[path.relative_to(root).as_posix()]=wav.getnframes()/wav.getframerate()
    return durations


def soundtrack(raw,output,cfg,row):
    # Use only the event-linked, non-musical local WAVs. The visual player
    # emits these cues; there are no handwritten video cue times.
    args=[str(FFMPEG),'-hide_banner','-nostdin','-loglevel','error','-filter_complex_threads','1','-y','-i',str(raw)]
    filters=[];names=''
    end=cfg['frames']/cfg['fps']
    for i,cue in enumerate(row['cues'],1):
        root=DEST.parent.parent/'assets/audio'
        path=root/cue['asset'] if 'asset' in cue else root/'world'/(cue['name']+'.wav')
        if not path.resolve().is_relative_to(root.resolve()) or path.suffix!='.wav':
            raise ValueError('Expected a local WAV in the Client sound library')
        args.extend(['-i',str(path)])
        delay=round(1000*cfg['pre']/cfg['fps']+cue['at']*33)
        # Like the browser, send mono sources to both speakers unchanged.
        # Otherwise the first input chooses the mix layout and the same
        # stereo payout can end up 3 dB louder in a mono-first recording.
        with path.open('rb') as wav:
            header=wav.read(24)
        if header[:4]!=b'RIFF' or header[8:16]!=b'WAVEfmt ':
            raise ValueError('Unexpected local WAV format')
        channels=int.from_bytes(header[22:24],'little')
        if channels not in (1,2):raise ValueError('Expected mono or stereo SFX')
        pan='pan=stereo|c0=c0|c1=c0,' if channels==1 else ''
        fade=cue.get('fade')
        stop=f"afade=t=out:st={fade['after']/1000:.7f}:d={fade['ms']/1000:.7f}:curve=tri," if fade else ''
        filters.append(f"[{i}:a]{pan}aresample=44100,volume={cue['level']:.5f},{stop}adelay={delay}:all=1[s{i}]")
        names+=f'[s{i}]'
    assert names
    # Keep the silent tail finite, even when the last cue ends before the picture.
    samples=round(44100*end)
    filters.append(f'{names}amix=inputs={len(filters)}:normalize=0:duration=longest,apad=whole_len={samples},atrim=end_sample={samples},afade=t=out:st={end-.42:.6f}:d=0.4[out]')
    args.extend(['-filter_complex',';'.join(filters),'-map','0:v:0','-map','[out]','-c:v','copy','-c:a','aac',
                 '-ar','44100','-b:a','160k','-movflags','+faststart',str(output)])
    subprocess.run(args,check=True,timeout=90,creationflags=subprocess.CREATE_NO_WINDOW)
    validate(output)


def validate(path):
    subprocess.run([str(FFMPEG),'-v','error','-xerror','-i',str(path),'-map','0:v:0','-map','0:a:0','-f','null','-'],
                   check=True,creationflags=subprocess.CREATE_NO_WINDOW)


def run(b,args):
    p,errors=ready(b)
    p.evaluate((DEST.parent/'world_motion.js').read_text('utf8'))
    DEST.mkdir(parents=True,exist_ok=True)
    for slug in (args.cases or CASES):
        end,poster,span=CASES[slug]
        filename=DEST/(slug+'.mp4')
        if args.resume and filename.exists() and filename.with_suffix('.webp').is_file():
            validate(filename)
            continue
        cfg=dict(slug=slug,seed=42 if slug=='last-hit' else 7781,poster=poster,span=span,pre=22,fps=60,
                 frames=math.ceil(end*.033*60)+22,stride=args.stride)
        p.evaluate('c=>motionProbe.start(c)',dict(cfg,durations=grub_durations()) if slug=='grub' else cfg)
        if args.check:
            for i in range(0,cfg['frames'],60):
                p.evaluate('n=>motionProbe.next(n,false)',min(cfg['frames']-i,60))
            result=p.evaluate('motionProbe.report()')
        else:
            with TemporaryDirectory(prefix='world-render-',dir=DEST)as folder:
                tmp=Path(folder)
                (tmp/'motion').mkdir()
                encode(p,cfg,tmp)
                result=p.evaluate('motionProbe.report()')
                if errors:raise RuntimeError(errors)
                soundtrack(tmp/'motion'/filename.name,tmp/filename.name,cfg,result['r'])
                (tmp/filename.name).replace(filename)
                filename.with_suffix('.webp').write_bytes(base64.b64decode(result['poster']))
                record={'config':cfg,**result['r']}
                filename.with_suffix('.json').write_bytes((json.dumps(record,indent=1)+'\n').encode())
        if errors:raise RuntimeError(errors)
        r=result['r']
        print(slug,cfg['frames'],'frames',len(r['cues']),'cues','death',r.get('death',r.get('deaths')),'rig',r.get('rig'),flush=True)
    p.close()


if __name__=='__main__':
    opts=argparse.ArgumentParser(description='Verify or record 60 Hz local world presentation')
    opts.add_argument('cases',nargs='*')
    opts.add_argument('--check',action='store_true')
    opts.add_argument('--stride',type=int,choices=(1,4),default=1)
    opts.add_argument('--resume',action='store_true')
    args=opts.parse_args()
    if set(args.cases)-set(CASES):opts.error('unknown world clip')
    with sync_playwright()as pw:
        b=launch(pw)
        try:run(b,args)
        finally:b.close()
