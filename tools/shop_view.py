"""Offline shop interactions and turret rendering on the packaged Rift."""
from browser import ROOT, create_page, launch, sync_playwright
from display_bench import opens


def verify(page):
    errors = opens(page, (ROOT / "峽谷對戰.html").as_uri() + "?measure=1&teams=fixed&seed=42")
    page.add_script_tag(path=str(ROOT / "client/core.js"))
    report = page.evaluate("""() => {
      const w=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm), c=>c.charCodeAt(0)));
      const v=RiftTest.view,colors=[];
      const bolt=v.turretBolt;
      v.turretBolt=function(shot,tower,...args){
        if(tower.kind!=='Turret'||shot.kind!=='Attack')throw Error('non-turret bolt');
        colors.push(shot.team);
        return bolt.call(this,shot,tower,...args)
      };
      try{
        for(const seat of [0,5]){
          w.start(42,null);
          const foe=seat?'Blue':'Red';
          const tower=RiftContent.geometry.forts.find(s=>s.role==='outer-turret'&&s.team===foe&&s.lane===1);
          w.submit(seat,{Move:tower.pos});
          let found=false;
          for(let i=0;i<360;i++){
            w.run(3);
            const f=w.delta(seat);
            const shot=f.projectiles.find(q=>q.kind==='Attack'&&q.target?.slot===seat&&
              f.units.some(u=>u.id.slot===q.owner?.slot&&u.kind==='Turret'));
            if(!shot||Math.hypot(shot.pos.x-tower.pos.x,shot.pos.y-tower.pos.y)<315)continue;
            const now=f.tick*RiftContent.tick_ms;
            v.frameIn(f,now,true);v.render(now,1/60,null);
            if(colors.at(-1)!==foe)throw Error('turret bolt not drawn');
            found=true;break;
          }
          if(!found)throw Error('missing tower attack');
        }
      }finally{v.turretBolt=bolt;v.sceneReset();v.showHero(0)}
      return colors
    }""")
    assert report == ['Red', 'Blue'], report
    page.locator('#enter').click()
    page.wait_for_function('RiftTest.frame?.tick>=15')
    page.keyboard.press('p')
    def item(number, area='catalog'):
        return page.locator(f'#{area} [data-id="{number}"]').first

    item(1028).click()
    assert page.evaluate("RiftTest.ui.chosen===1028 && RiftTest.frame.me.gold===500")
    item(2003).dblclick(delay=45)
    page.wait_for_function("RiftTest.frame.me.gold===450", timeout=3000)
    item(3006).click()
    item(1042, 'recipe').dblclick(delay=45)
    page.wait_for_function("RiftTest.frame.me.gold===200", timeout=3000)
    item(2003).click(button='right')
    page.wait_for_function("RiftTest.frame.me.gold===150", timeout=3000)
    item(1055).dblclick()
    page.wait_for_timeout(250)
    assert page.evaluate("RiftTest.frame.me.items.slice(0,3)") == [2003,1042,2003]
    assert page.evaluate("RiftTest.stats.inputs.filter(i=>i.kind?.Buy).length") == 3
    page.keyboard.press('Escape')
    page.evaluate("RiftTest.action({Move:{x:0,y:0}})")
    page.wait_for_function("!RiftTest.frame.me.actions.shop", timeout=6000)
    page.keyboard.press('p')
    item(2003).dblclick()
    page.wait_for_timeout(200)
    assert page.evaluate("RiftTest.stats.inputs.filter(i=>i.kind?.Buy).length") == 3
    assert not errors and not page.evaluate('RiftTest.stats.errors.length'), errors
    print('Both turret colors, shop selection, double-click, components, right-click, gold and range verified')


if __name__ == '__main__':
    with sync_playwright() as pw:
        browser = launch(pw, default_compositor=True)
        try:
            verify(create_page(browser))
        finally:
            browser.close()
