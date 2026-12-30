"""Browser checks and review reels for the Client-only river and tower events."""
from pathlib import Path
from presentation_browser import ENGINE,launch,sync_playwright

HERE=Path(__file__).resolve().parent
URL=(ENGINE/'峽谷對戰.html').as_uri()
DEST=HERE/'world'


def page(b):
    p=b.new_page(viewport=dict(width=2560,height=1440),device_scale_factor=1)
    p.set_default_timeout(65000)
    errors=[]
    p.on('pageerror',lambda err:errors.append(str(err)))
    p.on('requestfailed',lambda req:errors.append(req.url[-100:]))
    p.on('console',lambda msg:errors.append(msg.text[:180]) if msg.type=='error' else None)
    p.on('request',lambda req:errors.append(req.url) if req.url.startswith(('http:','https:')) else None)
    return p,errors


def ready(b,preview=False):
    p,errors=page(b)
    base=(ENGINE/'client/ready-five/arena.html').as_uri() if preview else URL
    p.goto(base+'?measure=1&teams=fixed&seed=7781')
    p.wait_for_function('globalThis.RiftTest?.ready')
    for f in [ENGINE/'client/core.js',HERE/'world_scenes.js']:
        p.add_script_tag(path=str(f))
    p.evaluate('WorldReview.warm()')
    assert not errors,errors
    return p,errors


def interaction(b):
    """Exercise the production boot path, actual HTMLAudioElement, and T tool."""
    p,errors=page(b)
    p.add_init_script("""(()=>{
        const original=HTMLMediaElement.prototype.play;
        window.played=[];
        HTMLMediaElement.prototype.play=function(){
            if(this.src.includes('/audio/world/')){
              const row={clip:this.src.split('/').pop(),player:this};
              window.played.push(row);
              this.addEventListener('playing',()=>{row.audible=this.volume>0&&!this.muted},{once:true});
              this.addEventListener('error',()=>{row.failed=true},{once:true});
            }
            return original.call(this)
        }
    })()""")
    p.goto(URL+'?measure=1&teams=fixed&seed=7781')
    p.wait_for_function('globalThis.RiftTest?.ready')
    p.locator('[data-seat="0"]').first.click()
    p.locator('#practiceStart').click()
    p.wait_for_function('RiftTest.frame?.tick>3&&!RiftTest.loading')
    assert p.locator('#audio').get_attribute('aria-pressed')=='true'
    def teleport(x,y):
        # Move the camera only. The actual teleport is submitted through T.
        pos=p.evaluate("""async ([x,y])=>{
          const v=RiftTest.view;
          v.locked=false;v.focus={x,y};
          await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
          const a=v.actorPoint(x,y);
          return [a.x,a.y]
        }""",[x,y])
        p.keyboard.press('t')
        p.mouse.click(*pos)
        p.wait_for_function('([x,y])=>Math.hypot(RiftTest.frame.me.pos.x-x,RiftTest.frame.me.pos.y-y)<160',arg=[x,y],timeout=5000)
    p.keyboard.press('l')
    teleport(1080,-815)
    p.wait_for_function("played.some(x=>x.clip==='tower-alert.wav'&&x.audible)",timeout=6000)
    p.wait_for_function("played.some(x=>x.clip==='tower-launch.wav'&&x.audible)",timeout=3500)
    p.keyboard.press('Escape')
    p.wait_for_function('RiftTest.paused&&played.every(e=>e.player.paused)')
    assert p.evaluate("played.filter(x=>x.clip==='tower-alert.wav').length")==1
    p.keyboard.press('Escape')
    p.wait_for_function('!RiftTest.paused')
    p.wait_for_function("played.some(x=>x.clip==='tower-hit.wav'&&x.audible)")
    p.locator('#audio').click()
    p.wait_for_function("played.every(x=>x.player.paused||x.player.ended)")
    assert not p.evaluate('played.some(x=>x.failed)')
    before=p.evaluate('played.length')
    p.keyboard.press('Escape')
    p.locator('#restart').click()
    p.wait_for_function("!RiftTest.loading&&RiftTest.frame?.tick>3&&RiftTest.frame.me.hp===RiftTest.frame.me.max_hp")
    assert p.locator('#audio').get_attribute('aria-pressed')=='false'
    teleport(1110,-866)
    p.wait_for_function('RiftTest.view.arenaFX.aims.size>0')
    p.wait_for_function('RiftTest.frame.me.hp<RiftTest.frame.me.max_hp')
    assert p.evaluate('played.length')==before
    assert not errors,errors
    print('Audio lock/launch/hit, pause and persistent in-page mute',p.evaluate('played.map(x=>x.clip)'),flush=True)
    p.close()

if __name__=='__main__':
    with sync_playwright()as pw:
        b=launch(pw)
        try:interaction(b)
        finally:b.close()
