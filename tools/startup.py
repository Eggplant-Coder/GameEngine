"""Fresh-profile startup and two compositor baselines. Does not clear OS caches."""
from browser import *
from display_bench import opens,spacing
from multiplay import atomic_report
from time import perf_counter as clock
import argparse
import psutil

def chrome_memory():
    active=[]
    for p in psutil.Process().children(recursive=True):
        try:
            if p.name().lower() in ('chrome.exe','msedge.exe'):
                m=p.memory_info()
                active.append((m.rss,getattr(m,'private',0)))
        except (psutil.NoSuchProcess,psutil.AccessDenied):continue
    return dict(processes=len(active),sum_rss=sum(x[0] for x in active),sum_private=sum(x[1] for x in active))

def once(pw,default):
    t0=clock()
    b=launch(pw,default_compositor=default)
    try:
        page=create_page(b)
        ready=clock()
        # No previous navigation, graphics probe or profile cache in this process.
        logs=opens(page,(ROOT/'峽谷對戰.html').as_uri()+'?measure=1&seed=7001')
        lobby=clock()
        initial=page.evaluate("""()=>{const t=RiftTest.stats;
              return {client_start_ms:t.started,assets_ms:t.loaded,lobby_ms:t.started+t.loaded,
                      rules:t.rules,size:[RiftTest.view.world.width,RiftTest.view.world.height]}}""")
        page.locator('#enter').click()
        page.wait_for_function('RiftTest.stats.frames.length>0')
        first=page.evaluate("""()=>{const t=RiftTest.stats;return {first_tick_ms:t.firstFrame,
                    first_render_ms:t.frames[0][1]}}""")
        page.wait_for_function('RiftTest.frame.tick>100')
        memory=chrome_memory()
        page.evaluate('RiftTest.clear()')
        page.wait_for_function('RiftTest.stats.frames.length>2 && RiftTest.stats.frames.at(-1)[0]-RiftTest.stats.frames[0][0]>=10000')
        a=page.evaluate('''()=>{const s=RiftTest.stats;return {frames:s.frames.map(x=>x.slice(0,3)),lost:s.lost,errors:s.errors}}''')
        assert not logs and not a['lost'] and not a['errors']
        rows=a['frames']
        result=dict(default_compositor=default,ready_profile_ms=(ready-t0)*1000,
                    from_launch_ms=(lobby-t0)*1000,memory_at_spawn=memory,
                    game=spacing([t[0] for t in rows]),submit=spacing([t[1] for t in rows]),
                    tick_rate=(rows[-1][2]-rows[0][2])*1000/(rows[-1][0]-rows[0][0]),**initial,**first)
        page.goto('about:blank')
        idle=page.evaluate("""async()=>new Promise(resolve=>{
            const a=[];
            const sample=t=>{a.push(t);if(t-a[0]>=5000)resolve(a);else requestAnimationFrame(sample)};
            requestAnimationFrame(sample);
        })""")
        result['idle']=spacing(idle[4:])
        return result
    finally:b.close()
def main():
    p=argparse.ArgumentParser()
    p.add_argument('--out',type=Path,default=ENGINE/'reports'/'startup.json')
    args=p.parse_args()
    output=[]
    with sync_playwright() as pw:
        for i in range(3):
            for d in ([False,True] if i%2==0 else [True,False]):
                v=once(pw,d)
                print(i,'default' if d else 'headless override','lobby',round(v['lobby_ms']), 'first',round(v['first_tick_ms']),
                      'idle',v['idle']['fps'],'game',v['game']['fps'],'tick rate',round(v['tick_rate'],2),flush=True)
                output.append(v)
                atomic_report(args.out,output)
if __name__=='__main__':main()
