"""Verify the gallery as a local file. Optional public playback is opt-in."""
from pathlib import Path
import argparse
from presentation_browser import launch, sync_playwright

URL=(Path(__file__).parent/'roster/index.html').resolve().as_uri()


def check_gallery(b,online=False,inspect=None):
    p=b.new_page(viewport={"width":1190,"height":800})
    errors=[];miss=[];loaded=[];external=[]
    p.set_default_timeout(17000)
    p.on('pageerror',lambda error:errors.append(str(error)))
    p.on('request',lambda req:external.append(req.url) if req.url.startswith('https:') else None)
    p.goto(URL+'#ashe-P')
    assert p.locator('#roster button').count()==10 and p.locator('#skills button').count()==5
    if online:
        p.locator('#enable').click()
    for index in range(50):
        if index:p.locator('#next').click()
        s=p.evaluate('(i)=>motions[i]',index)
        name=s['slug']
        p.wait_for_function("document.querySelector('#local').readyState>=2")
        if online:
            p.wait_for_function("document.querySelector('#network').hidden||document.querySelector('#enable').textContent==='重試'",timeout=32000)
        p.locator('#sync').click()
        p.wait_for_function("!document.querySelector('#local').seeking&&!document.querySelector('#ref').seeking")
        record=p.evaluate("""()=>{
          const l=document.querySelector('#local'),r=document.querySelector('#ref');
          return {local:l.currentSrc.split('/').pop(),ref:r.currentSrc.split('/').pop(),
             valid:r.readyState>=2&&document.querySelector('#network').hidden,
             time:l.currentTime,duration:l.duration,anchor:r.currentTime,paused:l.paused,
             icons:[...document.images].every(x=>x.complete&&x.naturalWidth>0)}
        }""")
        assert record['icons'] and record['local']==name+'.mp4', (name,record)
        assert record['paused'] and abs(record['time']-s['anchor'])<.04 and abs(record['duration']-s['frames']/60)<.03, (s,record)
        if online:
            if record['valid']:
                src=p.evaluate('(k)=>roster[Math.floor(k/5)].spells[k%5].video.split("/").at(-1).split(".")[0]',index)
                assert record['ref'].split('.')[0]==src,(name,record)
                if s['ref'] is not None:assert abs(record['anchor']-s['ref'])<.07,(name,record)
                loaded.append(name)
            else:miss.append(name)
        if inspect:inspect(p,index,name)
    assert not errors,errors
    assert online or not external,external
    print('Verified local clips',50,'Official paired clips',len(loaded),'Unavailable',miss,flush=True)
    if not online:
        p.keyboard.press('ArrowRight')
        assert p.url.endswith('#ashe-P')
        p.keyboard.press('r')
        assert p.url.endswith('#ashe-R')
        p.locator('#roster button').nth(9).click()
        assert p.url.endswith('#morgana-R')
        p.locator('[data-speed=".5"]').click()
        p.locator('#restart').click()
        p.wait_for_function("document.querySelector('#local').currentTime>.06")
        assert p.locator('#local').evaluate('(v)=>v.playbackRate')==.5
        for width in [390,768,1280,1920]:
            p.set_viewport_size({'width':width,'height':840})
            assert p.evaluate("document.documentElement.scrollWidth<=innerWidth"),width
    p.close()
    return miss


if __name__=='__main__':
    ap=argparse.ArgumentParser()
    ap.add_argument('--references',action='store_true')
    args=ap.parse_args()
    with sync_playwright()as pw:
        browser=launch(pw)
        try:check_gallery(browser,args.references)
        finally:browser.close()
