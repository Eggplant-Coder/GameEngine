"""Exercise the actual offline controls, without contacting the Riot reference player."""
from roster_browser import OUT, launch, sync_playwright


def run(browser):
    page=browser.new_page(viewport={'width':1476,'height':950})
    errors=[]
    page.on('pageerror',lambda e:errors.append(str(e)))
    page.on('console',lambda m:errors.append(m.text[:90]) if m.type=='error' else None)
    page.on('request',lambda r:errors.append(r.url[:150]) if r.url.startswith(('http:','https:')) else None)
    page.set_default_timeout(15000)
    page.goto((OUT/'index.html').as_uri()+'#ahri-Q')
    page.wait_for_function('local.readyState>=2')
    page.evaluate("""()=>{
      window.cues=[];window.basics=[];
      RiftSpellAudio.observe(c=>{if(c.op==='started')cues.push([c.event,local.currentTime])});
      const play=HTMLMediaElement.prototype.play;
      HTMLMediaElement.prototype.play=function(){
        if(this instanceof HTMLAudioElement)basics.push(this.src.split('/').pop());
        return play.call(this)
      }
    }""")
    play=page.locator('#listen')
    assert play.get_attribute('aria-pressed')=='false'
    play.click()
    page.wait_for_function('cues.length>=6')
    q=page.evaluate('cues.slice(0,6)')
    marks=page.evaluate("RiftSkillReview['ahri-q'].logs.filter(v=>v[1].op==='play').map(([t,c])=>[c.event,t/1000])")
    assert [c[0] for c in q]==[c[0] for c in marks],q
    assert max(abs(a[1]-b[1]) for a,b in zip(q,marks))<.16,q
    page.locator('#play').click()
    page.wait_for_function("local.paused&&RiftSpellAudio.stats().state==='suspended'")
    page.locator('[data-speed=".25"]').click()
    page.locator('#play').click()
    page.wait_for_function("!local.paused&&local.playbackRate===.25&&RiftSpellAudio.stats().state==='running'")
    page.locator('[data-speed="1"]').click()
    for w in [360,412,768,1024,1476]:
        page.set_viewport_size({'width':w,'height':940})
        assert page.evaluate('document.documentElement.scrollWidth<=innerWidth'),w
        assert play.is_visible()
    play.click()
    page.wait_for_function("RiftSpellAudio.stats().voices===0")
    page.locator('#roster button').nth(0).click()
    page.locator('#skills button').nth(0).click()
    page.wait_for_function("!document.getElementById('audio-note').hidden")
    play.click()
    page.wait_for_function("cues.some(r=>r[0]==='AsheBasicAttack_OnHit')")
    assert not page.evaluate("basics.some(x=>x.startsWith('ashe-impact'))")
    page.locator('#roster button').nth(6).click()
    page.locator('#skills button').nth(4).click()
    page.locator('#restart').click()
    page.wait_for_function("cues.filter(r=>r[0]==='DariusExecute_OnHit').length>=2")
    play.click()
    assert page.evaluate('RiftSpellAudio.stats().voices===0&&RiftSpellAudio.stats().errors===0')
    assert not errors,errors
    print('Audio on/off, stage timing, pause, speed, loop, AA and double R, five widths OK')
    page.close()


if __name__=='__main__':
    with sync_playwright()as pw:
        b=launch(pw)
        try:run(b)
        finally:b.close()
