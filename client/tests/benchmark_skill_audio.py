"""A/B the normal local game, retaining AA, gold and world cues in both runs.

Each pass uses a fresh page, same fixed teams and seed and the production
worker/render path. The control skips the optional WEM module and takes
audio.js's previous 17-cue fallback. No changes to any release files.
"""
import argparse
import json
from presentation_browser import ENGINE, launch, sync_playwright

CONTROL="""globalThis.RiftSpellAudio={
  prepare:async()=>{},preload:async()=>{},reset(){},frame(){},unlock(){},handles(){return false}
}"""
MEASURE="""()=>{
  const v=RiftTest.view, gl=v.renderer.getContext(),ext=gl.getExtension('WEBGL_debug_renderer_info');
  const m=window.soundMeasurement={rows:[],gpu:ext&&gl.getParameter(ext.UNMASKED_RENDERER_WEBGL),
    width:gl.drawingBufferWidth,height:gl.drawingBufferHeight,readyMs:Math.round(RiftTest.stats.loaded)};
  const old=LocalSound.frame;
  let last;
  LocalSound.frame=function(...args){
    const begin=performance.now(),f=args[0];
    old.apply(this,args);
    const end=performance.now(),releases=f.events.filter(e=>e.kind?.Release||e.kind?.Channel).length;
    m.rows.push([f.tick,end,last?end-last:0,end-begin,releases]);last=end
  }
}"""
RESULT="""({warm,seconds})=>{
  const {rows,...info}=soundMeasurement, ms=RiftContent.tick_ms;
  const entries=rows.filter(r=>r[0]*ms>=warm*1000&&r[0]*ms<(warm+seconds)*1000);
  const gaps=entries.slice(1).map(r=>r[2]), costs=entries.map(r=>r[3]);
  const avg=a=>a.reduce((n,x)=>n+x,0)/a.length;
  const p=(a,k)=>a.length?a.slice().sort((x,y)=>x-y)[Math.ceil(a.length*k)-1]:0;
  const round=x=>+x.toFixed(4);
  const s=window.RiftSpellAudio?.stats?.();
  const data=s&&{starts:s.started,skips:s.dropped,decodeErrors:s.errors,tailCuts:s.tailCuts,prepareMs:s.prepareMs,
    maxVoices:s.maxVoices,late:s.late,merged:s.merged,preempted:s.preempted,
    highWater:s.peakBytes,cacheHits:s.hits,decoded:s.decoded,
    scheduleP50:round(p(s.latency,.5)),scheduleP95:round(p(s.latency,.95))};
  return {...info,frames:entries.length,fps:round(1000/avg(gaps)),gapP99:round(p(gaps,.99)),
    over25:gaps.filter(n=>n>25).length,over50:gaps.filter(n=>n>50).length,
    soundAvg:round(avg(costs)),soundP99:round(p(costs,.99)),
    releases:entries.reduce((n,r)=>n+r[4],0),lost:RiftTest.stats.lost,errors:RiftTest.stats.errors,
    initial:RiftTest.stats.firstFrame,skills:data}
}"""


def run(browser, enabled, args):
    p=browser.new_page(viewport={'width':2560,'height':1440},device_scale_factor=1)
    errors=[]
    p.on('pageerror',lambda exc:errors.append(str(exc)))
    p.on('console',lambda msg:errors.append(msg.text[:250]) if msg.type=='error' else None)
    if not enabled:p.add_init_script(CONTROL)
    try:
        p.goto((ENGINE/'峽谷對戰.html').as_uri()+'?measure=1&seed=7001&scenario=Teamfight&teams=fixed')
        p.wait_for_function('globalThis.RiftTest?.ready',timeout=60000)
        if not enabled:p.evaluate('delete window.RiftSpellAudio')
        p.evaluate(MEASURE)
        p.locator('#enter').click()
        p.wait_for_function('RiftTest.view.frame?.tick>3&&!RiftTest.loading',timeout=60000)
        assert p.locator('#audio').get_attribute('aria-pressed')=='true'
        goal=args.warm+args.seconds
        p.wait_for_function('s=>RiftTest.view.frame.tick*RiftContent.tick_ms>=1000*s',
                            arg=goal,timeout=goal*1600+15000)
        result=p.evaluate(RESULT,dict(warm=args.warm,seconds=args.seconds))
        print(json.dumps(dict(mode='wem' if enabled else 'legacy',**result)),flush=True)
        assert (result['width'],result['height'])==(2560,1440)
        assert not errors and not result['lost'] and not result['errors'],(errors,result)
        if enabled:
            assert result['skills']['starts'] and not result['skills']['decodeErrors']
    finally:p.close()


PAIR="""({warm,seconds,reverse,period})=>{
  const wem=window.RiftSpellAudio,old=LocalSound.frame,reset=LocalSound.reset;
  const gl=RiftTest.view.renderer.getContext(),gpu=gl.getExtension('WEBGL_debug_renderer_info');
  const m=window.pair={rows:[],gpu:gpu&&gl.getParameter(gpu.UNMASKED_RENDERER_WEBGL),
    width:gl.drawingBufferWidth,height:gl.drawingBufferHeight,done:false,errors:[]};
  let last=0,block=-1;
  LocalSound.frame=function(...args){
    const f=args[0],elapsed=f.tick*RiftContent.tick_ms*.001-warm;
    const section=Math.floor(elapsed/period);
    if(elapsed>=0&&section!==block){
      block=section;
      window.RiftSpellAudio=wem;
      reset();last=0;
      if(elapsed>=seconds){
        LocalSound.frame=old;
        m.final=wem.stats();delete m.final.latency;
        m.done=true;return
      }
      if((section%2===0)!==reverse)window.RiftSpellAudio=null
    }
    const before=performance.now();
    old.apply(this,args);
    const end=performance.now();
    if(elapsed>=0){
      m.rows.push([block,Boolean(window.RiftSpellAudio),elapsed-block*period,end-last,end-before,
        f.events.filter(e=>e.kind?.Release||e.kind?.Channel).length])
    }
    last=end
  }
}"""
PAIR_RESULT="""()=>{
  const {gpu,width,height,rows,final}=window.pair;
  const roll=k=>{
    const r=rows.filter(x=>x[0]===k);
    // Ignore the first quarter second after each playback reset in A and B.
    const keep=r.filter(x=>x[2]>=.25), gaps=keep.map(x=>x[3]),costs=keep.map(x=>x[4]);
    const avg=a=>a.reduce((n,x)=>n+x,0)/a.length;
    const p=(a,k)=>a.slice().sort((x,y)=>x-y)[Math.ceil(a.length*k)-1];
    return {k,mode:r[0][1]?'wem':'legacy',releases:r.reduce((n,x)=>n+x[5],0),
      count:keep.length,seconds:avg(gaps)*keep.length/1000,fps:1000/avg(gaps),
      gap99:p(gaps,.99),avg:avg(costs),p99:p(costs,.99)}
  };
  return {gpu,width,height,sections:[...new Set(rows.map(x=>x[0]))].map(roll),final,
    errors:RiftTest.stats.errors,lost:RiftTest.stats.lost}
}"""


def paired(browser,args):
    import statistics as st
    import math
    assert args.seconds%5==0 and args.seconds>=10
    p=browser.new_page(viewport={'width':2560,'height':1440},device_scale_factor=1)
    errors=[]; pairs=[]
    p.on('pageerror',lambda exc:errors.append(str(exc)))
    p.on('console',lambda msg:errors.append(msg.text[:200]) if msg.type=='error' else None)
    try:
        p.goto((ENGINE/'峽谷對戰.html').as_uri()+'?measure=1&seed=7001&scenario=Teamfight&teams=fixed')
        p.wait_for_function('globalThis.RiftTest?.ready',timeout=60000)
        for reverse in [False,True]:
            if not reverse:p.locator('#enter').click()
            else:p.evaluate('RiftTest.start(null,7001)')
            p.wait_for_function('!RiftTest.loading&&RiftTest.view.frame?.tick>3&&RiftTest.view.frame.tick<150',timeout=60000)
            assert p.locator('#audio').get_attribute('aria-pressed')=='true'
            p.evaluate(PAIR,dict(warm=args.warm,seconds=args.seconds,reverse=reverse,period=5))
            p.wait_for_function('window.pair.done',timeout=(args.warm+args.seconds)*1600+18000)
            info=p.evaluate(PAIR_RESULT)
            assert (info['width'],info['height'])==(2560,1440)
            assert not info['lost'] and not info['errors'] and not errors,(errors,info)
            pairs.extend(info['sections'])
            print('Reverse',reverse,info['final'],flush=True)
        def combine(mode):
            r=[row for row in pairs if row['mode']==mode]
            return dict(releases=sum(row['releases'] for row in r),
                        fps=round(sum(row['count'] for row in r)/sum(row['seconds'] for row in r),2),
                        medianFps=round(st.median(row['fps'] for row in r),2),
                        avgMs=round(st.mean(row['avg'] for row in r),4),
                        medianGapP99=round(st.median(row['gap99'] for row in r),2))
        results={k:combine(k) for k in ['legacy','wem']}
        paired_fps=[{r['mode']:r['fps'] for r in pairs if r['k']==k} for k in range(args.seconds//5)]
        ratios=[r['wem']/r['legacy'] for r in paired_fps]
        assert all(math.isfinite(x) and x>0 for x in ratios)
        results['medianPairChangePercent']=round((st.median(ratios)-1)*100,2)
        results['pairs']=[[round(r['legacy'],1),round(r['wem'],1)] for r in paired_fps]
        print(json.dumps(results),flush=True)
    finally:p.close()


if __name__=='__main__':
    opts=argparse.ArgumentParser()
    opts.add_argument('--warm',type=int,default=10)
    opts.add_argument('--seconds',type=int,default=60)
    opts.add_argument('--order',default='ABBA',help='A = previous playback, B = WEM')
    opts.add_argument('--uncapped',action='store_true',help='Second pass without the 60 Hz compositor ceiling')
    opts.add_argument('--paired',action='store_true',help='Same page, same two rounds, alternate and reverse every 5s')
    args=opts.parse_args()
    with sync_playwright()as pw:
        if args.uncapped:
            b=pw.chromium.launch(channel='chrome',headless=True,args=[
                '--enable-gpu','--disable-background-networking','--disable-sync','--no-first-run',
                '--disable-background-timer-throttling','--disable-renderer-backgrounding',
                '--disable-direct-composition','--disable-frame-rate-limit','--disable-gpu-vsync'])
        else:b=launch(pw)
        print('Chrome',b.version,flush=True)
        try:
            if args.paired:paired(b,args)
            for mode in ('' if args.paired else args.order):
                assert mode in 'AB'
                run(b,mode=='B',args)
        finally:b.close()
