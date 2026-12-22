"""Wall-clock test of the offline WebGL2 player and native live stream.

Frames are actual requestAnimationFrame callbacks that completed a renderer
submission. No synthetic clock, RAF override, screenshot or tracing during
timed intervals. Includes completion spacing to expose main-thread stalls.
"""
from browser import *
from datetime import datetime,timezone
import argparse,contextlib,sys,time
import numpy as np
sys.path.insert(0,str(ENGINE/'python'))
from multiplay import PoolRun,atomic_report

def spacing(times):
    dt=np.diff(np.array(times,dtype=np.float64))
    return dict(count=len(dt)+1,seconds=round(float((times[-1]-times[0])/1000),5),
       fps=round(float(1000/np.mean(dt)),5),
       p50_ms=round(float(np.percentile(dt,50)),4),p99_ms=round(float(np.percentile(dt,99)),4),
       max_ms=round(float(np.max(dt)),4),over25=int(np.sum(dt>25.0001)),over50=int(np.sum(dt>50.0001)))
def opens(page,uri):
    logs=[]
    page.on('pageerror',lambda err:logs.append(str(err)[:400]))
    page.set_default_timeout(35000)
    page.goto(uri)
    page.wait_for_function("document.getElementById('lobby').classList.contains('ready') || !document.getElementById('error').hidden")
    if logs or not page.locator('#error').is_hidden():raise RuntimeError((logs,page.locator('#error p').text_content()))
    return logs
def enter(page,local=True):
    if local:page.locator('#enter').click()
    page.wait_for_function("RiftTest.frame?.tick*RiftContent.tick_ms>1000 || !document.getElementById('error').hidden")
    if not page.locator('#error').is_hidden():raise RuntimeError(page.locator('#error p').text_content())
    return page.evaluate("""()=>{const s=RiftTest.stats;return {loaded_ms:s.loaded,first_ms:s.firstFrame,size:[RiftTest.view.world.width,RiftTest.view.world.height],rules:s.rules}}""")

def recall(page,spawn):
    start=page.evaluate('RiftTest.frame.tick')
    page.keyboard.press('b')
    page.wait_for_function("""pos=>{
        const me=RiftTest.frame.me;
        return me.hp>0 && !me.recall_until && Math.hypot(me.pos.x-pos.x,me.pos.y-pos.y)<100;
    }""",arg=spawn,timeout=40000)
    return dict(tick=start,returned=page.evaluate('RiftTest.frame.tick'),
                position=page.evaluate('RiftTest.frame.me.pos'))

def region(rows,point=(-3603,-476),radius=900):
    distance=np.linalg.norm(rows[:,6:8]-point,axis=1)
    near=distance<=radius
    crossings=np.flatnonzero(near)
    travel=np.linalg.norm(np.diff(rows[:,6:8],axis=0),axis=1)
    result=dict(center=list(point),radius=radius,min_distance=round(float(distance.min()),2),
                travelled=round(float(travel.sum()),2),inside=int(near.sum()),
                spawn=rows[0,6:8].tolist(),end=rows[-1,6:8].tolist())
    if crossings.size:
        k=int(crossings[0])
        window=rows[(rows[:,0]>=rows[k,0]-1500)&(rows[:,0]<=rows[k,0]+1500)]
        result.update(first_entry_s=round(float(rows[k,0]-rows[0,0])/1000,4),tick=int(rows[k,2]),
                      frame=spacing(window[:,0]),complete=spacing(window[:,1]))
    return result

def record(page,scene,seconds):
    # The first two routes visit exactly the same points. The second reuses
    # the resident textures, meshes and compiled graphics programs.
    if scene=='first':
        page.keyboard.press('Control+w')
        page.wait_for_function('RiftTest.frame.me.rank[1]===1')
    page.wait_for_timeout(1300)
    page.evaluate('''kind=>{
      const app=RiftTest;app.clear();
      const scripted=kind==='first'||kind==='repeat';
      const start=performance.now();
      const route=[[0,-3600,-470],[26,-4860,1430],[35,-1530,2920],[48,340,3405],[56,-1750,2300]];
      window.benchTimers=[];
      // Buffer only browser-reported slow tasks. Do not start the V8 tracer.
      window.benchLong=[];
      window.benchObserver=new PerformanceObserver(list=>{
        for(const e of list.getEntries())window.benchLong.push([e.entryType,e.startTime-start,e.duration,e.blockingDuration??null])
      });
      window.benchObserver.observe({entryTypes:['longtask','long-animation-frame']});
      window.benchChampions=[];
      window.benchSample=setInterval(()=>{
        const v=app.view;
        const visible=v.records.filter(r=>r.u.champion && r.u.hp>0 && r.p.x>=0 && r.p.x<v.w && r.p.y>=0 && r.p.y<v.h);
        window.benchChampions.push([app.frame.tick,visible.length]);
      },250);
      if(scripted){
        for(const [t,x,y] of route)window.benchTimers.push(setTimeout(()=>app.action({Move:{x,y}}),t*1000));
      }
      app.stats.runStart=start;
    }''',scene)
    if scene in ('first','repeat'):
        page.wait_for_timeout(280)
        page.mouse.click(980,440,button='right')
        page.evaluate("RiftTest.action({Move:{x:-3600,y:-470}})")
    page.wait_for_function("ms=>RiftTest.stats.frames.length>1 && RiftTest.stats.frames.at(-1)[0]-RiftTest.stats.frames[0][0]>=ms",arg=seconds*1000,timeout=(seconds+30)*1000)
    d=page.evaluate('''()=>{
       for(const timer of window.benchTimers)clearTimeout(timer);
       clearInterval(window.benchSample);window.benchObserver.disconnect();
       const s=RiftTest.stats;
       return {origin:performance.timeOrigin,slow:window.benchLong,visible:window.benchChampions,frames:s.frames,ticks:s.ticks,receipts:s.receipts,inputs:s.inputs,applied:s.applied,errors:s.errors,
         lost:s.lost,clock:s.gameClock,at:RiftTest.frame.me.pos,perf:RiftTest.report(),tick:RiftTest.frame.tick}
    }''')
    rows=np.array(d['frames'],dtype=np.float64)
    ticks=np.array(d['ticks'],dtype=np.float64)
    completed=spacing(rows[:,1]); frame=spacing(rows[:,0])
    st=rows[0,0]
    late=np.where(np.diff(rows[:,0])>25.0001)[0]
    receipts=d['receipts']
    acknowledgements={int(seq):(tick,action)for seq,tick,action,_ in d['applied']}
    applied_at={int(seq):d['origin']+received for seq,_,_,received in d['applied']}
    timings=[dict(submitted=r['tick'],seq=r['seq'],error=r.get('error'),
             received_from_client_ms=round(r['received']-r['input'],4) if r.get('received') else None,
             roundtrip_ms=round(r['returned']-r['input'],4),
             event_visible_to_client_ms=round(applied_at[r['seq']]-r['input'],4) if r['seq'] in applied_at else None,
             event=acknowledgements.get(r['seq']))for r in receipts]
    sample= dict(scene=scene,requested_s=seconds,frame=frame,complete=completed,
       max_geometry=int(rows[:,4].max()),max_draw_calls=int(rows[:,3].max()),min_actors=int(rows[:,5].min()),
       max_actors=int(rows[:,5].max()),max_units=int(ticks[:,3].max()),max_projectiles=int(ticks[:,4].max()),
       acknowledged=timings,inputs=len(d['inputs']),start_tick=int(rows[0,2]),end_tick=int(rows[-1,2]),errors=d['errors'],lost=d['lost'],at=d['at'],
       tick_rate=round(float((rows[-1,2]-rows[0,2])/frame['seconds']),5),frame_gaps=[
       [round(float(rows[k+1,0]-st),2),round(float(rows[k+1,0]-rows[k,0]),2),int(rows[k+1,2])]for k in late[:20]],
       renderer_ms=np.round(np.percentile(rows[:,1]-rows[:,0],[50,95,99,100]),4).tolist(),
       worker=d['clock'])
    sample['slow_tasks']=d['slow']
    sample['arrival_gap_ms']=np.round(np.percentile(np.diff(ticks[:,0]),[50,95,99,100]),4).tolist()
    sample['frame_stalls']=[]
    for k in np.flatnonzero((np.diff(rows[:,0])>25.0001)|(np.diff(rows[:,1])>25.0001))[:24]:
        recipients=ticks[(ticks[:,0]>rows[k,1])&(ticks[:,0]<=rows[k+1,1])]
        sample['frame_stalls'].append(dict(at_s=round(float(rows[k+1,0]-st)/1000,5),
          frame_dt=round(float(rows[k+1,0]-rows[k,0]),4),submitted_dt=round(float(rows[k+1,1]-rows[k,1]),4),
          state_frames_received=len(recipients),tick_delta=int(rows[k+1,2]-rows[k,2]),
          worst_feed_ms=round(float(recipients[:,2].max()),4)if len(recipients)else None,
          renderer_span_ms=round(float(rows[k+1,1]-rows[k+1,0]),4)))
    visible=[v[1]for v in d['visible']]
    sample['visible_heroes']=dict(samples=len(visible),ten_heroes=visible.count(10),maximum=max(visible,default=0),
                                   minimum=min(visible,default=0),median=float(np.median(visible))if visible else 0.)
    sample['frame_pass']=all(m['fps']>=59 and m['p99_ms']<=25 and m['over50']==0 for m in (frame,completed))
    sample['input_pass']=scene not in ('first','repeat') or (
        len(timings)==len(d['inputs']) and len(timings)>=3 and
        all(x['error'] is None and x['event']==(x['submitted'],'Applied')for x in timings))
    if scene in ('first','repeat'):
        sample['jungle']=region(rows)
    sample['load_pass']=(sample['max_projectiles']>=90 if scene=='Barrage' else
                         sample['visible_heroes']['ten_heroes']>0 if scene=='Teamfight' else
                         sample['jungle']['inside']>0 and sample['jungle']['travelled']>7000)
    return sample

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('--native',action='store_true')
    parser.add_argument('--default',action='store_true',help='omit the optional Chrome compositor flag')
    parser.add_argument('--seconds',type=int,default=60)
    parser.add_argument('--scenes',nargs='+',default=['first','repeat','Teamfight','Barrage'])
    parser.add_argument('--rate',type=float,default=1.06)
    parser.add_argument('--out',type=Path)
    args=parser.parse_args()
    label='native' if args.native else 'wasm'
    report=args.out or ENGINE/'reports'/('display-'+label+'.json')
    output={'backend':label,'disable_direct_composition':not args.default,'scenes':[],
            'time':datetime.now(timezone.utc).isoformat(),'test':'1080p, real desktop GPU, headless Chrome'}
    with sync_playwright() as pw:
        b=launch(pw,default_compositor=args.default)
        try:
            p=create_page(b)
            output['graphics']=graphics(p)
            p.close()
            groups=[]
            for scene in args.scenes:
                if scene=='repeat':
                    if not groups or groups[-1]!=['first']:parser.error('repeat must follow first')
                    groups[-1].append(scene)
                elif scene in ('first','Teamfight','Barrage'):groups.append([scene])
                else:parser.error('unknown scene '+scene)
            for group in groups:
                case='Rift' if group[0]=='first' else group[0]
                wrapper=PoolRun('play',20,4,args.rate,scenario=case)if args.native else contextlib.nullcontext()
                samples=[]
                with wrapper as r:
                    p=create_page(b)
                    if args.native:
                        uri=r.url(measure=True,**({'fixed':1}if case!='Rift'else{}))
                        r.run_thread(0)
                    else:
                        uri=(ROOT/'峽谷對戰.html').as_uri()+'?measure=1&seed=7001&scenario='+case
                    logs=opens(p,uri)
                    init=enter(p,not args.native)
                    spawn=p.evaluate('RiftTest.frame.me.pos')
                    for scene in group:
                        returned=recall(p,spawn) if scene=='repeat'else None
                        print(label,scene,'start',round(init['loaded_ms'],1),init['size'],flush=True)
                        if r:
                            before=[w.tick for w in r.worlds]
                            t0=time.perf_counter()
                        sample=record(p,scene,args.seconds)
                        if r:
                            elapsed=time.perf_counter()-t0
                            deltas=[w.tick-x for w,x in zip(r.worlds,before)]
                            sample['background']=dict(measured_s=elapsed,per_world_ticks=deltas,slowest_hz=min(deltas)/elapsed)
                        sample.update(init)
                        sample['same_match_after_recall']=returned
                        sample['errors'].extend(logs)
                        if scene in ('Barrage','Teamfight'):p.screenshot(path=str(report.with_name(label+'-'+scene+'.png')))
                        sample['qualified']=sample['frame_pass'] and sample['load_pass'] and sample['input_pass'] and not sample['errors'] and not sample['lost'] and init['size']==[1920,1080] and args.seconds>=60
                        samples.append(sample)
                        print(scene,sample['frame'],sample['complete'],sample['max_projectiles'],sample['input_pass'],sample['load_pass'],flush=True)
                    if r:r.end.set()
                    p.close()
                for row in samples:
                    if r:
                        row['host']=r.stats
                        row['qualified']=row['qualified'] and r.stats.get('throughput_pass',False) and r.stats.get('rejoin_hash_ok',False) and row['background']['slowest_hz']>=1000/r.stats['tick_ms']
                    output['scenes'].append(row)
                atomic_report(report,output)
            passed=all(row['qualified'] for row in output['scenes'])
            output['all_requested_pass']=passed
            atomic_report(report,output)
            if args.seconds>=60 and not passed:raise SystemExit('Display acceptance failed. See '+str(report))
        finally:b.close()
if __name__=='__main__':main()
