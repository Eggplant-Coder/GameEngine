from browser import *
from time import perf_counter
import numpy as np
from statistics import mean
experiments=[
    [],
    ['--disable-gpu-vsync'],
    ['--disable-frame-rate-limit'],
    ['--disable-gpu-vsync','--disable-frame-rate-limit'],
    ['--use-angle=d3d11','--disable-features=UseEcoQoSForBackgroundProcess','--disable-background-timer-throttling'],
    ['--disable-direct-composition'],
]
rows=[]
with sync_playwright() as pw:
    for flags in experiments:
        b=pw.chromium.launch(channel='chrome',headless=True,args=['--enable-gpu','--window-size=1920,1080','--disable-background-networking',*flags])
        try:
            p=create_page(b);g=graphics(p)
            a=p.evaluate("""async()=>{
              const canvas=document.createElement('canvas');canvas.width=1920;canvas.height=1080;document.body.appendChild(canvas);
              const gl=canvas.getContext('webgl2');
              let times=[];
              await new Promise(done=>{function frame(t){
                 gl.clearColor(.2,.4,t%1000/1000,1);gl.clear(gl.COLOR_BUFFER_BIT);
                 if(!times.length||t-times[0]<2400) {times.push(t);requestAnimationFrame(frame)}
                 else done();
              }requestAnimationFrame(frame)});
              return times
            }""")
            t=np.diff(a);hz=1000/mean(t)
            print(flags,hz,np.percentile(t,[50,95,99,100]),flush=True)
            rows.append(dict(flags=flags,context=g,hz=hz,percentiles_ms=np.percentile(t,[50,95,99,100]).tolist()))
        finally:b.close()
(ENGINE/'reports/browser-clocks.json').write_text(json.dumps(rows,indent=2),encoding='utf8')
