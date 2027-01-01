"""Verify the TAB overlay against a running match and public HUD snapshots."""
from pathlib import Path
import argparse
from presentation_browser import load,launch,sync_playwright

HERE=Path(__file__).resolve().parent


def verify(browser,write=False):
    p,errors=load(browser,1280,720)
    p.set_default_timeout(15000)
    p.on('requestfailed',lambda r:errors.append(r.url[-100:]))
    p.locator('#enter').click()
    p.wait_for_function("RiftTest.view.frame?.tick>=100")
    p.keyboard.down('Tab')
    board=p.locator('#scoreboard')
    board.wait_for()
    p.evaluate("Promise.all([...document.querySelectorAll('#scoreboard img')].map(i=>i.decode()))")
    if write:p.screenshot(path=str(HERE/'tab-after.jpg'),quality=96)
    assert board.locator('.scoreline').count()==10
    assert board.locator('.equipment > span').count()==70
    assert board.locator('.sb-spells img').count()==20
    assert board.locator('button[data-i]').count()==9
    assert board.locator('.sb-drakes i').count()==8
    assert board.locator('.sb-timers > div').count()==4
    ids=board.locator('.scoreline').evaluate_all('rows=>rows.map(r=>Number(r.dataset.seatId))')
    assert ids==[1,2,3,0,4,6,7,8,5,9]
    for width,height in [(1280,720),(1920,1080),(2560,1440),(3840,2160),(3440,1440),(1024,768),(844,390),(390,844)]:
        p.set_viewport_size(dict(width=width,height=height))
        result=p.evaluate("""()=>{
          const rect=s=>document.querySelector(s).getBoundingClientRect();
          const box=rect('#scoreboard'),timer=rect('.sb-timers'),lower=rect('.lower');
          const sides=[...document.querySelectorAll('.scoreline')].map(e=>e.getBoundingClientRect());
          return [Math.round(box.width),Math.round(box.height),Math.round(timer.top),
            box.left>=0&&box.right<=innerWidth+.1&&box.bottom<lower.top,
            sides.slice(0,5).every((r,i)=>r.right<=sides[i+5].left+.1&&Math.abs(r.top-sides[i+5].top)<1)]
        }""")
        assert min(result[:2])>0 and result[2]>=-1 and all(result[3:]),(width,height,result)
        print(width,height,result,flush=True)
    p.set_viewport_size(dict(width=1440,height=810))
    p.keyboard.up('Tab')
    assert not board.is_visible()
    p.keyboard.down('Tab')
    p.evaluate("window.dispatchEvent(new Event('blur'))")
    assert not board.is_visible()
    p.keyboard.up('Tab')
    p.keyboard.down('Tab')
    board.locator('button[data-i="6"]').click()
    p.keyboard.up('Tab')
    p.wait_for_function('RiftTest.ui.f?.seat===6')
    p.keyboard.down('Tab')
    board.locator('.scoreline.is-me[data-seat-id="6"]').wait_for()
    p.keyboard.up('Tab')
    # Exercise the adapter without writing any data to the simulator.
    check=p.evaluate("""()=>{
      const hud=RiftTest.ui,base=hud.f;
      const scoreboard=Array.from({length:10},(_,i)=>({level:i?12:0,dead:i===5,respawn_seconds:i===5?9:0,
        kills:i===6?12:0,deaths:i===5?1:0,assists:0,cs:i===5?40:230}));
      const tab=base.tab.map((row,i)=>i===6?{...row,items:[1042,0,1036,0,0,2003]}:row);
      hud.f={...base,scoreboard,tab,units:base.units.filter(u=>u.seat!==0),
        kills:[3,12],drakes:[[1,0,0,1,0,0],[0,1,0,0,0,0]],grubs:[2,1]};
      hud.scores=hud.f.kills;hud.readOnly=true;hud.board();
      const get=s=>document.querySelector('#scoreboard '+s);
      const gear=get('.is-me [data-gear="1042"]');
      gear.dispatchEvent(new MouseEvent('mouseover',{bubbles:true}));
      const tip=document.getElementById('tip');
      if(tip.hidden||!tip.textContent.includes(RiftHUD.gear.get(1042).cn))throw Error('Missing item tooltip');
      gear.dispatchEvent(new MouseEvent('mouseout',{bubbles:true}));
      if(!tip.hidden)throw Error('Item tooltip stuck');
      const result=[get('.respawn-count').textContent,get('[data-seat-id="5"] .sb-kda').textContent,
        get('[data-seat-id="5"] .sb-cs').textContent,!!get('.sb-fog'),!!get('.is-me .equipment span:nth-child(3) img[src$="/1036.png"]'),
        get('button[data-i="1"]').getAttribute('aria-label').startsWith('觀看'),!!get('.sb-drakes .Cloud')];
      scoreboard[5].dead=false;hud.board();
      result.push(!get('.respawn-count'));return result
    }""")
    assert check==['9s','0 / 1 / 0','40',True,True,True,True,True],check
    assert not errors,errors
    p.close()


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--write',action='store_true')
    args=parser.parse_args()
    with sync_playwright()as pw:
        b=launch(pw)
        try:verify(b,args.write)
        finally:b.close()
