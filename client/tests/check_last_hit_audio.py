"""Compare a decoded local reward and the two Client reels, without extracting any mix into the game."""
import argparse
import json
from pathlib import Path
import subprocess
import wave

import numpy as np

from pack_spell_effects import CLIENT, sha

RATE=44100
FFMPEG=CLIENT.parents[1]/'.cuda/Scripts/ffmpeg.exe'
REELS=CLIENT/'tests/world'
COINS=CLIENT/'assets/audio/last-hit'
# Jumping +20 / +14 labels observed in the optional workspace recording.
WINDOWS=[14.0625,79.1875,101.1875,124.1875,160.9375]


def samples(path):
    raw=subprocess.check_output([str(FFMPEG),'-v','error','-i',str(path),
                                 '-vn','-af','aresample=44100:async=1:first_pts=0',
                                 '-ac','2','-f','f32le','-'],creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
    return np.frombuffer(raw,'<f4').reshape(-1,2).mean(axis=1,dtype=float)


def correlation(audio,cue):
    # First differences reduce low-frequency interference from voices.
    # Normalize each possible offset by its actual energy, including quiet gaps.
    x=np.diff(audio)
    template=np.diff(cue[:round(.365*RATE)+1])
    width=262144
    n=len(template)
    step=width-n+1
    filt=np.fft.rfft(template[::-1],n=width)
    norm=np.linalg.norm(template)
    sums=np.cumsum(np.r_[0.,x*x])
    energy=np.sqrt(np.maximum(1.e-10,sums[n:]-sums[:-n]))
    out=np.zeros(len(energy),dtype=np.float32)
    for i in range(0,len(out),step):
        count=min(step,len(out)-i)
        block=np.fft.rfft(x[i:i+width],n=width)
        dot=np.fft.irfft(block*filt,n=width)[n-1:n-1+count]
        out[i:i+count]=dot/(norm*energy[i:i+count])
    return out


def compare(path,cue):
    scores=correlation(samples(path),cue)
    for t in WINDOWS:
        left=round((t-.45)*RATE)
        right=round((t+.45)*RATE)
        i=left+int(np.argmax(scores[left:right]))
        print(f'Payout {t:.3f}s, source starts {i/RATE:.4f}s, correlation {scores[i]:.3f}')
        assert abs(i/RATE-t)<.25 and scores[i]>.30
        scores[left:right]=0
    print(f'Other windows, maximum {np.max(scores):.3f}')
    assert np.max(scores)<.15


def check_mix(name,cue):
    record=json.loads((REELS/(name+'.json')).read_bytes())
    data=samples(REELS/(name+'.mp4'))
    if name=='attacks':
        starts=[i*3+.9 for i in range(len(record))]
        assert len(starts)==15
    else:
        starts=[record['config']['pre']/60+c['at']*.033 for c in record['cues']
                if c.get('asset')=='last-hit/gold.wav']
        assert len(starts)==2
    q=np.diff(cue[:round(.4*RATE)+1])
    gains=[]
    for t in starts:
        anchor=round(t*RATE)
        window=np.diff(data[anchor-60:anchor+len(q)+61])
        level=np.correlate(window,q,'valid')/np.dot(q,q)
        assert abs(np.argmax(level)-60)<=2,(name,t)
        gains.append(float(max(level)))
    print(f'{name}: {len(starts)} payouts, measured levels {min(gains):.4f}..{max(gains):.4f}')
    assert all(abs(x-.085)<.012 for x in gains)
    assert np.max(abs(data))<1


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--recording',type=Path,help='Optional 1135144122.mp4 gameplay reference')
    args=parser.parse_args()
    with wave.open(str(COINS/'gold.wav'),'rb') as w:
        assert (w.getframerate(),w.getsampwidth(),w.getnchannels(),w.getnframes())==(RATE,2,2,74380)
        cue=np.frombuffer(w.readframes(w.getnframes()),'<i2').reshape(-1,2).mean(axis=1)/32768
    for slug in ('last-hit','attacks'):check_mix(slug,cue)
    if args.recording:
        assert sha(args.recording.read_bytes())=='a343503de78a932bb542107125de4377e3749eea348cfdc25e460f58448c1ba9','different reference'
        compare(args.recording,cue)
