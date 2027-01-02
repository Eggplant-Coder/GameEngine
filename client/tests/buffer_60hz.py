"""Compare Client buffers on the same real Worker deliveries, without changing game settings."""
import json
import math
import statistics
from pathlib import Path
from presentation_browser import ENGINE, launch, sync_playwright

BUFFERS=(1,1.1,1.25)
HERE=Path(__file__).resolve().parent
START="""buffer=>{
  const rt=RiftTest,v=rt.view,s=rt.stats;
  const gl=v.renderer.getContext(),ext=gl.getExtension('WEBGL_debug_renderer_info');
  const q=window.probe={gpu:ext&&gl.getParameter(ext.UNMASKED_RENDERER_WEBGL),
    size:[gl.drawingBufferWidth,gl.drawingBufferHeight],samples:[],commands:[]};
  const add=v.frameIn;
  v.frameIn=function(f,now,initial){
    q.samples.push([now,f.tick,f.me.pos.x,f.me.pos.y,f.me.ms]);
    return add.call(this,f,now,initial);
  };
  const render=v.render;
  v.render=function(...args){
    const slice=render.apply(this,args);
    if(!slice||rt.loading||q.started)return slice;
    q.started=true;
    const spawn={...rt.frame.me.pos};
    q.hero=v.shown.get(rt.frame.me.id.slot).champion;
    function send(cmd){
      rt.action(cmd);
      q.commands.push([s.inputs.at(-1).input-performance.timeOrigin,cmd==='Stop'?'stop':'move']);
    }
    send({Move:{x:0,y:0}});
    setTimeout(async()=>{
      const sleep=ms=>new Promise(resolve=>setTimeout(resolve,ms));
      send('Stop');
      for(let i=0;i<14;i++){
        await sleep(211+i%4*5);
        send({Move:i%2?{x:0,y:0}:spawn});
        await sleep(285+i%3*4);
        send('Stop');
      }
      await sleep(220);
      q.done=true;
    },6200);
    return slice;
  };
  rt.choose(0);rt.start(null,7001,false);
  v.motion.buffer=buffer;
}"""
GET="""()=>{
  const s=RiftTest.stats;
  return {...probe,frames:s.frames.filter(f=>f[0]>=s.controlsAt).map(r=>[r[0],r[1],r[6],r[7]]),
    lost:s.lost,errors:s.errors,rejections:s.receipts.filter(r=>r.error),receipts:s.receipts.length,
    buffer:RiftTest.view.motion.buffer,step:RiftContent.tick_ms};
}"""

def record(pw,buffer):
    b=launch(pw)
    try:
        p=b.new_page(viewport={'width':2560,'height':1440},device_scale_factor=1)
        errors=[]
        p.on('pageerror',lambda e:errors.append(str(e)))
        p.goto((ENGINE/'峽谷對戰.html').as_uri()+'?measure=1&seed=7001&teams=fixed')
        p.wait_for_function('window.RiftTest?.ready',timeout=60000)
        p.mouse.move(1500,520)
        p.evaluate(START,buffer)
        p.wait_for_function("probe.done",timeout=45000)
        q=p.evaluate(GET)
        assert not errors and not q['lost'] and not q['errors'] and not q['rejections'],(errors,q['errors'],q['rejections'])
        assert q['size']==[2560,1440]
        assert q['buffer']==buffer and q['hero']=='Garen' and q['receipts']==len(q['commands'])
        return q
    finally:
        b.close()

def collect(folder,rounds=3):
    folder.mkdir(exist_ok=True)
    with sync_playwright() as pw:
        for i in range(rounds):
            for buf in BUFFERS[i%3:]+BUFFERS[:i%3]:
                q=record(pw,buf)
                frames=q['frames']
                print(i,buf,q['hero'],q['size'],len(frames),round(1000*(len(frames)-1)/(frames[-1][0]-frames[0][0]),2),flush=True)
                (folder/f'{i}-{buf}.json').write_text(json.dumps(q),encoding='utf8')

# Reuse the production interpolator and the arrival times of real game snapshots.
# Only the clock and local position are replayed. A common grid removes GPU frame
# drops from the paired comparison. Also report the original live frame timings.
REPLAY="""const fs=require('node:fs');
require('./interpolate.js');
const runs=JSON.parse(fs.readFileSync(0,'utf8'));
const results=runs.map(({samples,frames,step})=>{
 const id={slot:0,generation:1},start=frames[0][0];
 const packets=samples.map(([at,tick,x,y])=>{
   const me={id,team:'Blue',pos:{x,y},hp:1};
   return [at,{tick,me,units:[me],seat:0}];
 });
 return [1,1.1,1.25].map(buffer=>{
   const m=new RiftMotion(step);
   m.buffer=buffer;
   m.add(packets[0][1],packets[0][0],true);
   m.time(packets[0][0],{paused:true});
   const rows=[];
   for(let i=0,j=1;;i++){
     const now=start+i*1000/60;
     if(now>frames.at(-1)[0])break;
     while(j<packets.length&&packets[j][0]<=now){
       m.add(packets[j][1],packets[j][0]);j++;
     }
     const {x,y}=m.time(now).frame.me.pos;
     rows.push([now,now,x,y,m.last]);
   }
   return rows;
 });
});
process.stdout.write(JSON.stringify(results));"""

def score(q,rows):
    latency=[]
    for sent,kind in q['commands']:
        if kind!='move':continue
        for last,row in zip(rows,rows[1:]):
            if row[1]>=sent and math.dist(row[2:4],last[2:4])>1e-6:
                latency.append(row[1]-sent)
                break
        else: raise AssertionError('No movement')
    assert len(latency)==15 and max(latency)<200
    begin=q['commands'][0][0]+latency[0]
    segment=[r for r in rows if begin-.001<=r[1]<begin+5000+.001]
    speeds=[1000*math.dist(b[2:4],a[2:4])/(b[0]-a[0]) for a,b in zip(segment,segment[1:])]
    ms=q['samples'][0][4]
    # Compare display tick progression to the ideal 60 Hz clock independently
    # of terrain, corners or intentional movement changes.
    off_clock=None
    if len(rows[0])==5:
        off_clock=sum(abs((b[4]-a[4])*q['step']*60/1000-1)>.2 for a,b in zip(segment,segment[1:]))
    return dict(latency=[round(t,3) for t in latency],off_clock=off_clock,intervals=len(speeds),stops=sum(v<.0001 for v in speeds),
                uneven=sum(abs(v-ms)>.2*ms for v in speeds),speed=ms)

def summary(batch):
    lat=sorted(t for b in batch for t in b['latency'])
    return dict(n=len(lat),avg=round(statistics.mean(lat),2),p50=round(statistics.median(lat),2),
                p95=round(lat[math.ceil(.95*len(lat))-1],2),
                stops=sum(b['stops'] for b in batch),intervals=sum(b['intervals'] for b in batch),
                uneven=sum(b['uneven'] for b in batch),
                off_clock=sum(b['off_clock'] for b in batch) if batch[0]['off_clock'] is not None else None)

def analyze(folder):
    import subprocess
    files=sorted(folder.glob('*.json'))
    data=[json.loads(f.read_text()) for f in files]
    assert data and all(q['samples'][0][1]==q['samples'][1][1]==0 and q['step']==33 for q in data)
    paired=json.loads(subprocess.check_output(['node','-e',REPLAY],cwd=ENGINE/'client',input=json.dumps(data).encode()))
    result={'gpu':data[0]['gpu'],'viewport':data[0]['size'],'step_ms':33,'target_hz':60,
            'hero':data[0]['hero'],'seed':7001,
            'method':{
                'live':'Local command to first moved render completion in ms, not monitor scanout.',
                'fixed':'Same command and packet traces replayed at 60 Hz, to first moved display sample in ms.',
                'stops':'Unchanged position during the first five seconds after movement begins.',
                'uneven':'Displacement speed differs from champion speed by more than 20 percent.',
                'off_clock':'Display tick advance differs from 1/60 second by more than 20 percent.',
            },
            'runs':[], 'buffers':{}}
    for f,q in zip(files,data):
        frames=q['frames']
        gaps=[b[0]-a[0] for a,b in zip(frames,frames[1:])]
        if abs(1000/statistics.mean(gaps)-60)>.1:
            raise ValueError(f'{f.name} was not running at 60 Hz')
        result['runs'].append(dict(id=f.stem,buffer=q['buffer'],hz=round(1000/statistics.mean(gaps),3),
                                   max_gap=round(max(gaps),2),lost=q['lost'],live=score(q,frames)))
    for i,buf in enumerate(BUFFERS):
        grid=[score(q,r[i]) for q,r in zip(data,paired)]
        live=[score(q,q['frames']) for q in data if q['buffer']==buf]
        result["buffers"][str(buf)]={'fixed':summary(grid),'live':summary(live) if live else None,'trials':grid}
    return result

if __name__=='__main__':
    from tempfile import TemporaryDirectory
    with TemporaryDirectory(dir=HERE) as tmp:
        collect(Path(tmp))
        results=analyze(Path(tmp))
    for key,value in results['buffers'].items():
        print(key,'fixed',value['fixed'],'live',value['live'])
    (HERE/'buffer-60hz.json').write_text(json.dumps(results,indent=2)+'\n',encoding='utf8')
