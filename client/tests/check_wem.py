"""Offline: compare every playback buffer to independently decoded WEM.

All files stay local. The optional CLI reads one temporary RIFF at a time.
Run with the Python environment which has both NumPy and Playwright.
"""
import argparse
import base64
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import time
import numpy as np

from build_last_hit import decode
from build_skill_audio import LIVE, OUT, CLIENT, sha
from presentation_browser import launch, sync_playwright


def unpack():
    manifest = json.loads((OUT/'sources.json').read_bytes())
    for hero in LIVE:
        entry = manifest[hero]
        src = (OUT/(hero.lower()+'.js')).read_text('utf8')
        data = base64.b64decode(src.rsplit(',"', 1)[1].split('"')[0], validate=True)
        assert sha(data)==entry['sha256']
        offset = 0
        for mid, meta in entry['files'].items():
            wem = data[offset:offset+meta['bytes']]
            offset += len(wem)
            assert sha(wem)==meta['sha256']
            yield hero, int(mid), meta, wem
        assert offset==len(data)


INIT = """()=>{
  const c=window.codec=RiftWemCodec(RiftWemSetups);
  const ctx=new OfflineAudioContext(2,1,44100);
  window.bank=[];
  window.RiftSpellAudio={receive(meta,payload){ bank.push(...c.add(meta.ids,payload)) }};
  window.pcm=async({id,raw})=>{
    const b=await ctx.decodeAudioData(c.remux(id));
    const row=bank.find(x=>x.id===id);
    if(b.sampleRate!==44100||b.numberOfChannels!==row.ch||b.length<row.samples||
        b.length>=row.samples+2048)throw Error('WEM length '+id+' '+b.length+'/'+row.samples);
    const channels=[];
    if(raw)for(let i=0;i<row.ch;i++){
      const bytes=new Uint8Array(b.getChannelData(i).buffer,0,row.samples*4);
      channels.push(bytes.toBase64())
    }
    return channels
  }
}"""


def probe(browser, decoder, folder):
    page=browser.new_page()
    errors=[]
    page.on('pageerror',lambda e: errors.append(str(e)))
    page.add_script_tag(path=str(CLIENT/'wem.js'))
    page.add_script_tag(path=str(OUT/'setups.js'))
    page.evaluate(INIT)
    for h in LIVE:
        page.add_script_tag(path=str(OUT/(h.lower()+'.js')))
    count=page.evaluate('bank.length')
    assert count==489, (count,errors)
    print('Chromium',browser.version, count,'native WEM streams',flush=True)
    stats=[]
    start=time.monotonic()
    for hero,mid,meta,raw in unpack():
        arrays=page.evaluate('opts=>pcm(opts)',dict(id=mid,raw=bool(decoder)))
        if not decoder:continue
        reference=decode(raw,decoder,folder,mono=False)
        actual=np.stack([np.frombuffer(base64.b64decode(v),'<f4') for v in arrays],axis=1).astype(float)
        assert actual.shape==reference.shape==(meta['frames'],meta['channels']), mid
        assert np.isfinite(actual).all()
        norm=float(np.sqrt(np.mean(reference**2)))
        error=float(np.sqrt(np.mean((actual-reference)**2)))
        peak=float(np.max(np.abs(reference)))
        width=882
        blocks=actual[:len(actual)//width*width].reshape(-1,width*meta['channels'])
        level=float(np.percentile(np.sqrt(np.mean(blocks**2,axis=1)),94))
        stats.append((error/max(norm,1e-9),mid,peak,level,hero))
        if len(stats)%100==0:print(len(stats),'verified',flush=True)
    assert not errors, errors
    print('Elapsed including checks',round(time.monotonic()-start,2),'seconds')
    if stats:
        print('Worst relative errors',sorted(stats,reverse=True)[:4])
        print('20 ms levels',np.percentile([s[3] for s in stats],[0,10,25,50,75,90,100]))
        print('Maximum sample',max(s[2] for s in stats))
        assert len(stats)==count and max(s[0] for s in stats)<.001
    page.close()


if __name__=='__main__':
    ap=argparse.ArgumentParser()
    ap.add_argument('--vgmstream',type=Path)
    args=ap.parse_args()
    with TemporaryDirectory(prefix='client-verify-') as tmp, sync_playwright() as pw:
        b=launch(pw)
        try:probe(b,args.vgmstream,Path(tmp))
        finally:b.close()
