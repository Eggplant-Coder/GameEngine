"""Run a real .rift file through the UI at the actual browser playback speed."""
from browser import *
import sys,time,argparse,hashlib
from display_bench import opens
from multiplay import atomic_report

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('file',type=Path)
    parser.add_argument('--speed',type=int,choices=(1,2,4,8,16),default=1)
    parser.add_argument('--out',type=Path,required=True)
    args=parser.parse_args()
    raw=args.file.read_bytes()
    tape=json.loads(raw)
    expected=tape['until']
    tick_ms=json.loads((ENGINE/'play/version.json').read_bytes())['tick_ms']
    tick_s=tick_ms/1000
    sample_ticks=(30_000*args.speed + tick_ms - 1)//tick_ms
    seat_interval=max((20_000+tick_ms-1)//tick_ms, expected//12)
    summary=dict(seed=tape['seed'],speed=args.speed,rules=bytes(tape['rules_fingerprint']).hex(),
                expected_hash=tape['hash'],expected_tick=expected,input_sha256=hashlib.sha256(raw).hexdigest(),samples=[])
    with sync_playwright() as pw:
        browser=launch(pw)
        try:
            page=create_page(browser)
            logs=opens(page,(ROOT/'峽谷對戰.html').as_uri()+'?measure=1')
            page.locator('#file').set_input_files(args.file.resolve())
            page.wait_for_function('RiftTest.playing && RiftTest.frame?.tick>=2')
            for _ in range(args.speed.bit_length()-1):page.locator('#toggleSpeed').click()
            page.wait_for_function('x=>RiftTest.view.motion.speed===x',arg=args.speed)
            start_tick=page.evaluate('RiftTest.frame.tick')
            start=time.perf_counter()
            summary['start_tick']=start_tick
            # Read-only playback may switch camera and view, but never accept an order.
            page.mouse.click(1088,424,button='right')
            page.keyboard.press('q')
            page.wait_for_timeout(120)
            assert not page.evaluate('RiftTest.stats.inputs.length || RiftTest.stats.receipts.length')
            limit=expected*tick_s/args.speed*1.3+40
            next_seat=seat_interval
            prior=-1
            print('replaying',tape['seed'],expected,'ticks, speed',args.speed,flush=True)
            while time.perf_counter()-start<limit:
                # Sampling does not set the simulation clock or intercept any inputs.
                page.wait_for_function('tick=>RiftTest.stats.final || RiftTest.stats.errors.length || RiftTest.frame.tick>=tick',
                    arg=prior+sample_ticks if prior+sample_ticks<expected else expected+1,timeout=52000,polling=350)
                row=page.evaluate("""()=>{const r=RiftTest,s=r.stats,a=s.frames;
                  const v={tick:r.frame.tick,seat:r.frame.seat,lost:s.lost,errors:s.errors,end:s.final,
                    frames:a.length,simFrames:s.ticks.length,clock:s.gameClock?.backlog,
                    fps:a.length>1?1000*(a.length-1)/(a.at(-1)[0]-a[0][0]):null,
                    objects:r.report().active,draws:r.report().calls,
                    last:document.getElementById('clock').textContent};
                  r.clear();return v}""")
                row['wall']=round(time.perf_counter()-start,4)
                summary['samples'].append(row)
                atomic_report(args.out,summary)
                if logs or row['errors']:raise RuntimeError((logs,row['errors']))
                if row['tick']<=prior and not row['end']:raise RuntimeError('playback clock stalled')
                prior=row['tick']
                if row['end']:break
                if row['tick']>=next_seat:
                    seat=(row['seat']+7)%10
                    page.keyboard.down('Tab')
                    page.locator('#scoreboard [data-i="'+str(seat)+'"]').click()
                    page.keyboard.up('Tab')
                    page.wait_for_function('i=>RiftTest.frame.seat===i',arg=seat)
                    next_seat+=seat_interval
                if len(summary['samples'])%5==0:print('tick',row['tick'],'of',expected,'missed',row['lost'],flush=True)
            last=summary['samples'][-1]
            final=last['end'] or {}
            observed_speed=(last['tick']-start_tick)*tick_s/last['wall']
            summary.update(end=final,wall_s=last['wall'],observed_speed=observed_speed,errors=logs,
              seats=sorted({r['seat']for r in summary['samples']}),lost=last['lost'],
              passed=bool(not logs and not last['lost'] and final.get('verified') and
                final.get('digest')==tape['hash'] and final.get('winner')==tape.get('winner') and
                final.get('tick')==expected and abs(observed_speed/args.speed-1.)<.03))
            atomic_report(args.out,summary)
            print('playback',final,'wall seconds',summary['wall_s'],'speed',observed_speed,'lost',last['lost'],flush=True)
            assert summary['passed'],final
        finally:browser.close()
if __name__=='__main__':main()
