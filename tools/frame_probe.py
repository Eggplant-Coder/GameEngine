"""Independent stall diagnosis. Its traced frames are never counted as acceptance trials."""
from browser import *
from display_bench import opens,enter,record
import argparse,threading,time,psutil,base64
from multiplay import atomic_report

class Ticker:
    def __init__(self):
        self.stop=threading.Event();self.hiccups=[];self.cpus=[]
        self.thread=threading.Thread(target=self.run,daemon=True)
        self.thread.start()
    def run(self):
        last=time.perf_counter()
        t=last
        while not self.stop.wait(.01):
            now=time.perf_counter()
            gap=(now-last)*1000
            if gap>=24:self.hiccups.append([round(time.time()*1000,1),round(gap,2)])
            if now-t>=1:
                self.cpus.append([round(time.time()*1000,1),psutil.cpu_percent(),psutil.virtual_memory().percent])
                t=now
            last=now
    def close(self):
        self.stop.set();self.thread.join(1)

def observe(p):
    p.evaluate("""()=>{
      const v=window.Probe={raf:[],timers:[],long:[],anim:[],heap:[],origin:performance.timeOrigin};
      let draw=-1,fired=-1,timer=performance.now(),memory=0;
      function frame(t) {
        const now=performance.now();
        if(draw>0 && (t-draw>23 || now-fired>26))v.raf.push([t,t-draw,now-fired,now-t]);
        draw=t;fired=now;
        if(now-memory>250) {
           memory=now;v.heap.push([now,performance.memory?.usedJSHeapSize]);
        }
        if(!v.done) requestAnimationFrame(frame);
      }
      requestAnimationFrame(frame);
      v.poll=setInterval(()=>{
        const t=performance.now();if(t-timer>22)v.timers.push([t,t-timer]);timer=t;
      },8);
      new PerformanceObserver(q=>{for(const e of q.getEntries())v.long.push([e.startTime,e.duration,e.name])}).observe({type:'longtask'});
      if(PerformanceObserver.supportedEntryTypes.includes('long-animation-frame')){
        new PerformanceObserver(q=>{for(const e of q.getEntries())v.anim.push({
           start:e.startTime,dur:e.duration,render:e.renderStart,style:e.styleAndLayoutStart,
           blocking:e.blockingDuration,scripts:e.scripts.map(x=>[x.invoker,x.sourceFunctionName,x.duration,x.executionStart,x.forcedStyleAndLayoutDuration])})
        }).observe({type:'long-animation-frame'});
      }
    }""")
def traces(session,point):
    state={}
    session.on('Tracing.tracingComplete',lambda event:state.update(event))
    session.send('Tracing.end')
    for _ in range(300):
        if 'stream' in state:break
        point.wait_for_timeout(20)
    stream=state['stream'];raw=bytearray()
    while True:
        reply=session.send('IO.read',{'handle':stream,'size':262144})
        raw.extend(base64.b64decode(reply['data']) if reply.get('base64Encoded') else reply['data'].encode())
        if reply['eof']:break
    session.send('IO.close',{'handle':stream})
    return json.loads(raw)['traceEvents']

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('--seconds',type=int,default=65)
    parser.add_argument('--blank',action='store_true')
    parser.add_argument('--trace',action='store_true')
    parser.add_argument('--gc-stats',action='store_true',help='expensive V8 heap census for diagnostic-only runs')
    parser.add_argument('--out',type=Path,required=True)
    args=parser.parse_args()
    with sync_playwright() as pw:
        b=launch(pw)
        try:
            p=create_page(b)
            if not args.blank:
                opens(p,(ROOT/'峽谷對戰.html').as_uri()+'?measure=1&seed=7001')
                enter(p)
            if args.trace:
                s=p.context.new_cdp_session(p)
                s.send('Performance.enable')
                perf={x['name']:x['value'] for x in s.send('Performance.getMetrics')['metrics']}
                nav=perf['NavigationStart']
                s.send('Tracing.start',{'transferMode':'ReturnAsStream','options':'record-continuously','categories':'v8,blink_gc,disabled-by-default-v8.gc'+(',disabled-by-default-v8.gc_stats' if args.gc_stats else '')})
            ticker=Ticker()
            try:
                observe(p)
                sample=None
                if args.blank:p.wait_for_timeout(args.seconds*1000)
                else:sample=record(p,'first',args.seconds)
                data=p.evaluate("""()=>{
                  Probe.done=true;clearInterval(Probe.poll);
                  if(window.RiftTest){
                    const s=RiftTest.stats;Probe.run=s.runStart;
                    Probe.view=s.frames.filter((a,i)=>i>0&&a[1]-s.frames[i-1][1]>24).map((v,i)=>v.slice(0,8));
                    Probe.feed=s.ticks.flatMap((a,i)=>i>0&&a[0]-s.ticks[i-1][0]>32?[[a[0],a[0]-s.ticks[i-1][0],a[1],a[2]]]:[]);
                  }
                  return Probe
                }""")
            finally:ticker.close()
            data.update(sample=sample,system_gaps=[[a-data['origin'],g] for a,g in ticker.hiccups],
                     load=[[a-data['origin'],cpu,ram] for a,cpu,ram in ticker.cpus])
            if args.trace:
                events=traces(s,p)
                names={e['tid']:e['args'].get('name')for e in events if e.get('name')=='thread_name'}
                data['gc']=[[round(e['ts']/1000-nav*1000,2),round(e['dur']/1000,3),names.get(e['tid']),e['name']]for e in events if e.get('dur',0)>4000 and 'ts'in e]
                data['trace_count']=len(events)
            print('RAF gaps',data['raf'][:12],'tasks',data['long'][:6],'timer',data['timers'][:5],
                  'system',data['system_gaps'][:5],'GC',len(data.get('gc',[])),flush=True)
            atomic_report(args.out,data)
        finally:b.close()
if __name__=='__main__':main()
