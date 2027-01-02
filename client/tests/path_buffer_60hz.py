"""Client-only route timing experiment. Run from client/tests with the Playwright venv."""
import json
import statistics
import math
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory
from presentation_browser import ENGINE, launch, sync_playwright
HERE=Path(__file__).resolve().parent

ROUTE="""()=>{
  const rt=RiftTest,v=rt.view,s=rt.stats;
  const gl=v.renderer.getContext(),ext=gl.getExtension('WEBGL_debug_renderer_info');
  const q=window.probe={gpu:ext&&gl.getParameter(ext.UNMASKED_RENDERER_WEBGL),
    size:[gl.drawingBufferWidth,gl.drawingBufferHeight],samples:[],commands:[]};
  const add=v.frameIn;
  v.frameIn=function(f,now,initial){
    const u=f.units.find(x=>x.id.slot===f.me.id.slot);
    q.samples.push([now,f.tick,f.me.pos.x,f.me.pos.y,f.me.ms,u.moving.x,u.moving.y,
                     f.me.order?.Move??null,f.me.last_seq]);
    return add.call(this,f,now,initial);
  };
  const render=v.render;
  v.render=function(...args){
    const slice=render.apply(this,args);
    if(!slice||rt.loading||q.started)return slice;
    q.started=true;
    q.hero=v.shown.get(rt.frame.me.id.slot).champion;
    const sleep=ms=>new Promise(r=>setTimeout(r,ms));
    function send(label,x,y){
      const cmd=label==='stop'?'Stop':{Move:{x,y}};
      rt.action(cmd);
      q.commands.push([s.inputs.at(-1).input-performance.timeOrigin,label,x,y]);
    }
    function leg(label,x,y){
      const p=rt.frame.me.pos;
      send(label,p.x+420*x,p.y+420*y);
    }
    (async()=>{
      send('depart',0,0);
      await sleep(4600);
      leg('setup',1,0);
      for(let i=0;i<16;i++){
        await sleep(272+(i*13)%47);
        leg('reverse',i%2?1:-1,0);
      }
      for(let i=0;i<16;i++){
        await sleep(267+(i*17)%53);
        leg('turn',...[[0,-1],[-1,0],[0,1],[1,0]][i%4]);
      }
      for(let i=0;i<10;i++){
        await sleep(262+(i*19)%61);
        send('stop',0,0);
        await sleep(193+(i*7)%31);
        leg('start',i%2?1:-1,0);
      }
      await sleep(215);
      q.done=true;
    })();
    return slice;
  };
  rt.choose(0);rt.start(null,7001,false);
}"""


def collect(folder,count=5):
    with sync_playwright() as pw:
        for i in range(count):
            browser=launch(pw)
            try:
                page=browser.new_page(viewport={'width':2560,'height':1440},device_scale_factor=1)
                errors=[]
                page.on('pageerror',lambda e:errors.append(str(e)))
                page.goto((ENGINE/'峽谷對戰.html').as_uri()+'?measure=1&seed=7001&teams=fixed')
                page.wait_for_function('window.RiftTest?.ready',timeout=60000)
                page.mouse.move(1500,520)
                page.evaluate(ROUTE)
                page.wait_for_function('probe.done',timeout=45000)
                q=page.evaluate("""()=>{
                  const s=RiftTest.stats;
                  return {...probe,frames:s.frames.filter(f=>f[0]>=s.controlsAt).map(r=>[r[0],r[1],r[6],r[7]]),
                    lost:s.lost,errors:s.errors,rejections:s.receipts.filter(r=>r.error),receipts:s.receipts.length,
                    buffer:RiftTest.view.motion.buffer,step:RiftContent.tick_ms};
                }""")
                assert not errors and not q['errors'],(errors,q['errors'])
                print(i,q['size'],len(q['commands']),len(q['samples']),flush=True)
                (folder/f'{i}.json').write_text(json.dumps(q))
            finally:
                browser.close()


REPLAY=(HERE/'path_buffer_replay.cjs').read_text(encoding='utf8')


def stats(values):
    return dict(n=len(values),avg=round(statistics.mean(values),2),
                p95=round(sorted(values)[math.ceil(len(values)*.95)-1],2),
                maximum=round(max(values),2),over33=sum(v>33 for v in values))


def analyze(folder):
    import math
    from collections import defaultdict
    output={}
    reports=defaultdict(lambda:defaultdict(list))
    checks=[]
    for file in sorted(folder.glob('*.json')):
        q=json.loads(file.read_text())
        assert not q['lost'] and not q['errors'] and not q['rejections']
        assert q['receipts']==len(q['commands'])==54 and q['hero']=='Garen'
        assert q['size']==[2560,1440] and q['buffer']==1.1
        s=q['samples']
        frames=q['frames']
        assert s[0][1]==s[1][1]==0 and s[1][0]<=frames[0][0] and q['step']==33
        gaps=[r[0]-p[0] for r,p in zip(frames[1:],frames)]
        assert abs(1000/statistics.mean(gaps)-60)<.1
        checks.append(dict(run=file.stem,hz=round(1000/statistics.mean(gaps),3),
                           frame_max_ms=round(max(gaps),2),lost=q['lost']))
        result=json.loads(subprocess.check_output(['node','-e',REPLAY],cwd=HERE,input=json.dumps(q).encode()))
        for name,rows in result.items():
            data=reports[name]
            steps=[]
            for p,r in zip(rows,rows[1:]):
                dx,dy=r[1]-p[1],r[2]-p[2]
                steps.append((r[0],dx,dy,math.hypot(dx,dy),r[3]))
            # Same windows for all buffers. No stops or new inputs in this part.
            for t,dx,dy,d,seq in steps:
                age=t-s[1][0]
                if 200<=age<4200:
                    data['travel'].append(d*60/s[1][4])
                    if age<1700:data['straight'].append(d*60/s[1][4])
            for i,(sent,label,x,y) in enumerate(q['commands'],1):
                if label not in ('start','reverse','turn'):continue
                ack=next(a for a in s if a[8]==i)
                assert ack[0]>=sent and ack[7] and ack[7]['x']==x and ack[7]['y']==y
                ax,ay=ack[5:7]
                prior=s[s.index(ack)-1]
                if label!='start':
                    dot=(ax*prior[5]+ay*prior[6])/(math.hypot(ax,ay)*math.hypot(*prior[5:7]))
                    assert dot<-.99 if label=='reverse' else abs(dot)<.1
                mag=math.hypot(ax,ay)
                assert mag>0
                # First visible step pointing within 45 degrees of the new heading.
                window=[r for r in steps if sent<=r[0]<sent+160]
                first=next(t for t,dx,dy,d,seq in window if seq>=i and d>1e-6 and dx*ax+dy*ay>mag*d*.707107)
                if label=='reverse':
                    post=[r for r in rows if r[0]>=ack[0] and r[3]==i]
                    data['gap_units'].append(post[0][4])
                    data['gap_100ms_units'].append(post[6][4])
                    data['not_settled'].append(int(post[-1][4]>.001))
                data[label].append(first-sent)
                data[label+'_wait'].append(ack[0]-sent)
                data[label+'_peak'].append(max(r[3] for r in window if r[0]>=ack[0])*60/ack[4])
    for name,data in reports.items():
        report={}
        for key,v in data.items():
            if key in ('travel','straight'):
                report[key]=dict(n=len(v),frozen=sum(x<1e-6 for x in v),uneven=sum(abs(x-1)>.2 for x in v),
                                 rms_pct=round(100*math.sqrt(statistics.mean((x-1)**2 for x in v)),2))
            elif key.endswith('_units'):
                report[key]=dict(mean=round(statistics.mean(v),2),max=round(max(v),2))
            elif key=='not_settled':
                report[key]=sum(v)
            elif key.endswith('_peak'):
                report[key]=dict(n=len(v),avg=round(statistics.mean(v),2),maximum=round(max(v),2),over2=sum(x>2 for x in v))
            else:report[key]=stats(v)
        output[name]=report
    assert checks
    method={
        'setup':'Seed 7001, fixed teams, regular Rift. Same public Worker deliveries for every variant.',
        'comparison':'Replay local positions at 60 Hz. No local command is used to move before confirmation.',
        'route':'Ideal static waypoints out of base from an independent WASM run. Verified straight segments to confirmed destinations for the turns. No complete path is available in the current packet.',
        'straight-0':'Use only observed motion aligned with the confirmed destination, otherwise hold.',
        'snapshot-0':'Display the latest available position without following a path.',
        'cap':'Limit visual displacement to 1.2 times normal per-frame travel after confirmation.',
        'latency':'Milliseconds from Move submission to first step within 45 degrees of new heading. No physical display delay. Start excludes opening departure.',
        'wait':'Milliseconds from Move submission to first snapshot with the applied order.',
        'peak':'Largest frame step within 160 ms of each command after confirmation, divided by normal frame distance.',
        'gap':'Residual distance from the uncapped path at first confirmed reversal frame and 100 ms later.',
        'travel':'200 to 4200 ms from unpause. Straight subset ends at 1700 ms. Uneven means over 20% deviation from expected step length.',
    }
    return dict(gpu=q['gpu'],size=q['size'],hero=q['hero'],method=method,runs=checks,results=output)

if __name__=='__main__':
    with TemporaryDirectory(dir=HERE) as tmp:
        collect(Path(tmp))
        result=analyze(Path(tmp))
    (HERE/'path-buffer-60hz.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf8')
