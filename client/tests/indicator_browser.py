"""Browser regression tests for held casts, cancellation and indicator geometry."""
import argparse
from pathlib import Path
from presentation_browser import DISPLAY_SIZES, launch, load, sync_playwright


def check(browser,write=False):
    page,errors=load(browser,*DISPLAY_SIZES[0],'Rift')
    page.set_default_timeout(12000)
    page.locator('[data-seat="2"]').first.click()
    page.locator('#practiceStart').click()
    page.wait_for_function('RiftTest.frame?.tick>3&&!RiftTest.loading')

    def teleport(x,y):
        page.evaluate("""async ([x,y])=>{
          const v=RiftTest.view;
          v.locked=false;v.focus={x,y};
          await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))
        }""",[x,y])
        page.keyboard.press('t')
        page.mouse.click(960,540)
        page.wait_for_function('x=>Math.abs(RiftTest.ui.f.me.pos.x-x)<500',arg=x)
        page.keyboard.press('Space')
        page.wait_for_function('RiftTest.view.locked')

    def seat(i):
        teleport(-6710,6680)
        page.evaluate('i=>RiftTest.switchSeat(i)',i)
        page.wait_for_function('i=>RiftTest.ui.f?.seat===i',arg=i)
        teleport(0,0)

    def learn(k):
        page.keyboard.press('Control+'+k)
        page.wait_for_function('k=>RiftTest.ui.f.me.rank["qwer".indexOf(k)]>0',arg=k)

    def count():
        return page.evaluate('RiftTest.stats.inputs.filter(x=>x.kind.Cast).length')

    def preview(name,expected):
        page.wait_for_function('n=>RiftTest.view.indicators.used===n',arg=expected)
        if write:
            page.wait_for_timeout(160)
            page.screenshot(path=str(Path(__file__).with_name('aim-'+name+'.jpg')),quality=91)

    teleport(0,0)
    learn('q')
    page.locator('#skills [aria-label="Q"]').hover()
    page.wait_for_function('RiftTest.view.indicators.used===1')
    page.mouse.move(1452,288)
    page.keyboard.down('q')
    preview('ahri',2)
    assert count()==0
    page.mouse.click(1230,230,button='right')
    page.keyboard.up('q')
    page.wait_for_function('!RiftTest.view.aim&&!RiftTest.view.indicators.used')
    assert not page.evaluate('RiftTest.stats.inputs.some(x=>x.kind.Move||x.kind.Cast)')
    page.keyboard.down('q')
    page.mouse.move(1368,588)
    page.keyboard.up('q')
    assert count()==1
    page.wait_for_function('RiftTest.frame.me.ready[0]>RiftTest.frame.tick')
    assert page.evaluate("RiftTest.stats.inputs.find(x=>x.kind.Cast).kind.Cast.point.y>0")
    page.wait_for_timeout(1250)
    seat(5)
    learn('e')
    page.mouse.move(450,588)
    page.keyboard.down('e')
    preview('cone',1)
    page.mouse.click(375,490,button='right')
    page.keyboard.up('e')
    seat(7)
    learn('e')
    page.mouse.move(504,624)
    page.keyboard.down('e')
    preview('lux',2)
    page.keyboard.press('Escape')
    page.keyboard.up('e')
    assert count()==1 and not page.evaluate('RiftTest.paused')
    seat(3)
    learn('w')
    page.mouse.move(1500,414)
    page.keyboard.down('w')
    preview('ashe',14)
    page.locator('#mini').click(button='right')
    page.keyboard.up('w')
    assert count()==1 and not page.evaluate('RiftTest.stats.inputs.some(x=>x.kind.Move)')
    for hero,width in [('ashe',260),('ezreal',320)]:
        if hero=='ezreal':
            seat(8)
        assert page.evaluate('RiftTest.ui.hero.key')==hero
        for _ in range(5):
            page.keyboard.press('l')
        page.wait_for_function('RiftTest.ui.f.me.level>=6')
        learn('r')
        page.evaluate("""()=>{
          const v=RiftTest.view;
          v.locked=false;v.focus={x:v.frame.me.pos.x+660,y:v.frame.me.pos.y};
        }""")
        page.wait_for_timeout(150)
        page.mouse.move(720,665)
        page.keyboard.down('r')
        for mode,x,y,n in [('near',720,665,1),('far',1120,640,2),(None,735,605,1)]:
            page.mouse.move(x,y)
            page.wait_for_function('n=>RiftTest.view.indicators.used===n',arg=n)
            assert page.evaluate("""([n,width])=>{
              const v=RiftTest.view,fx=v.indicators;
              const pieces=fx.group.children.filter(p=>p.visible);
              return pieces.length===n && fx.minimap?.aiming &&
                pieces.every((p,i)=>p.scale.x===width && p.scale.y===500 &&
                  p.material===fx.materials[i===n-1?'globalTip':'globalBase']);
            }""",[n,width])
            if write and mode:
                page.screenshot(path=str(Path(__file__).with_name(f'aim-{hero}-r-{mode}.jpg')),
                                clip=dict(x=360,y=315,width=1190 if n==2 else 490,height=435),quality=95)
        page.mouse.click(735,605,button='right')
        page.keyboard.up('r')
        page.wait_for_function('RiftTest.view.indicators.used===0')
        assert count()==1
    seat(6)
    learn('q')
    page.mouse.move(504,720)
    page.keyboard.down('q')
    page.wait_for_function('RiftTest.frame.me.charge_start!=null')
    page.wait_for_function('RiftTest.view.indicators.used===2')
    assert count()==2
    charge=page.evaluate('RiftTest.frame.me.charge_start')
    start=page.evaluate('RiftTest.view.indicators.group.children[0].scale.y')
    page.mouse.click(1370,540,button='right')
    page.wait_for_function('RiftTest.frame.me.pos.x>60')
    assert page.evaluate('RiftTest.frame.me.charge_start')==charge
    page.locator('#mini').click(button='right')
    page.wait_for_function('RiftTest.stats.inputs.filter(e=>e.kind.Move).length>=2')
    page.mouse.move(504,720)
    page.wait_for_function('x=>RiftTest.view.indicators.group.children[0].scale.y>x+150',arg=start)
    assert page.evaluate('RiftTest.frame.me.charge_start')==charge and count()==2
    page.keyboard.up('q')
    page.wait_for_function('RiftTest.frame.me.charge_start==null')
    assert count()==3
    assert page.evaluate('RiftTest.stats.inputs.at(-1).kind.Cast.point.x < 0')
    # Check all kits without granting or issuing any abilities.
    tested=page.evaluate("""()=>{
      const v=RiftTest.view,fx=v.indicators,origin=v.frame.me.pos;
      let total=0;
      for(const distance of [0,500,501,1250]){
        fx.clear();
        fx.globalLine(origin,{x:origin.x+distance,y:origin.y},0,RiftTargeters['ezreal.R']);
        const far=distance>500,tip=fx.group.children[fx.used-1];
        if(fx.used!==(far?2:1)||Math.abs(tip.position.x-origin.x-250-(far?distance:0))>.01)
          throw Error('Global arrow position at '+distance);
      }
      for(const kit of RiftContent.abilities){
        for(const [i,spell] of kit.spells.slice(1).entries()){
          const key=kit.key+'.'+'QWER'[i];
          if(!RiftTargeters[key])throw Error('Missing '+key);
          for(const aiming of [true,false]){
            fx.clear();
            fx.preview(key,spell,1,origin,{x:240,y:300},null,aiming,false);
            if(aiming&&spell.target==='Direction'&&!fx.used)throw Error(key);
            for(const mesh of fx.group.children.filter(o=>o.visible)){
              if(!mesh.material.map.image.width||![...mesh.scale,...mesh.position].every(Number.isFinite))
                throw Error('Invalid indicator '+key)
            }
          }
          total++
        }
      }
      fx.clear();
      return total
    }""")
    assert tested==60 and not errors,(tested,errors)
    for w,h in DISPLAY_SIZES[1:]:
        page.set_viewport_size(dict(width=w,height=h))
        page.wait_for_function('world.width===innerWidth&&world.height===innerHeight')
        page.keyboard.down('Shift')
        page.keyboard.press('q')
        page.wait_for_function('RiftTest.view.indicators.used===2')
        assert not page.evaluate('RiftTest.view.renderer.getContext().isContextLost()')
        page.keyboard.up('Shift')
        page.wait_for_function('!RiftTest.view.indicators.used')
    assert not errors,errors
    print('60 spell previews, Ashe/Ezreal global arrows, hover, release, cancellation, minimap and Vi charge OK')
    page.close()


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--write',action='store_true')
    args=parser.parse_args()
    with sync_playwright() as pw:
        browser=launch(pw,default_compositor=True)
        try:check(browser,args.write)
        finally:browser.close()
