from browser import *
from statistics import mean
import sys
import numpy as np, time
def timing(values):
    dt=np.diff(values)
    return dict(frames=len(dt),avg_fps=1000/mean(dt),p50_p95_p99_max=np.percentile(dt,[50,95,99,100]).tolist(),over25=int(np.sum(dt>25)),over50=int(np.sum(dt>50.00001)))
with sync_playwright() as pw:
    b=launch(pw,default_compositor='--default' in sys.argv)
    try:
        page=create_page(b)
        page.on('pageerror',lambda e:print("error",e))
        info=graphics(page);print(info,flush=True)
        v=page.evaluate('''async()=>{let list=[],start=performance.now();return await new Promise(done=>{function draw(t){list.push(t);if(t<start+9000)requestAnimationFrame(draw);else done(list)};requestAnimationFrame(draw)})}''')
        print('empty',timing(v),flush=True)
        page.goto((ROOT/'峽谷對戰.html').as_uri()+'?measure=1&seed=7001')
        page.wait_for_function('window.RiftTest?.ready',timeout=45000)
        page.locator('#enter').click()
        page.wait_for_function('RiftTest.frame?.tick>=40')
        page.keyboard.press('Control+w')
        page.evaluate("""()=>{RiftTest.action({Move:{x:-3603,y:-476}});RiftTest.clear()}""")
        page.wait_for_timeout(24000)
        a=page.evaluate('''()=>{const s=RiftTest.stats;return {frames:s.frames,ticks:s.ticks,clock:s.gameClock,errors:s.errors}}''')
        print('game',timing([p[0]for p in a['frames']]),flush=True)
        print('finish',timing([p[1]for p in a['frames']]),flush=True)
        print('ticks',timing([p[0]for p in a['ticks']]),flush=True)
        print('summary',a['errors'],a['clock'],np.percentile(np.array(a['frames'])[:,1]-np.array(a['frames'])[:,0],[50,95,99,100]),flush=True)
        (ENGINE/'reports'/('diagnose-default.json' if '--default' in sys.argv else 'diagnose-gpu.json')).write_text(json.dumps(a,separators=(',',':')),encoding='utf8')
    finally:b.close()
