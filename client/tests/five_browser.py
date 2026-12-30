"""Exercise only the isolated, practice-only page. Never package live data."""
import argparse
import base64
import json
from pathlib import Path
from presentation_browser import ENGINE,launch,sync_playwright
HERE=Path(__file__).resolve().parent
DEST=HERE.parent/'ready-five'
URL=(DEST/'arena.html').as_uri()


def ready(b,width=1920,height=1080):
    page=b.new_page(viewport={'width':width,'height':height},device_scale_factor=1)
    errors=[]
    page.set_default_timeout(60000)
    page.on('pageerror',lambda e:errors.append(str(e)))
    page.on('requestfailed',lambda req:errors.append(req.url[-126:]))
    page.on('console',lambda m:errors.append(m.text[:190])if m.type=='error'else None)
    page.goto(URL+'?measure=1&seed=7781')
    page.wait_for_function('window.RiftTest?.ready||!document.querySelector("#error").hidden')
    assert not errors and page.locator('#error').is_hidden(),errors
    for file in [ENGINE/'client/core.js', HERE/'five_scenes.js',HERE/'five_review.js']:
        page.add_script_tag(path=str(file))
    page.evaluate('FiveReview.warm()')
    return page,errors


def capture(b,args):
    page,errors=ready(b,2560 if args.hd else 1920,1440 if args.hd else 1080)
    all_rows=[]
    for i in (args.seats or range(5)):
        out=page.evaluate('([i,s])=>FiveReview.board(i,s)',[i,args.check])
        if errors:raise ValueError(errors)
        all_rows.extend(out['results'])
        name=out['results'][0]['label'].split('.')[0].lower()
        if not args.check:(DEST/(name+'.webp')).write_bytes(base64.b64decode(out['photo'].split(',')[1]))
        for row in out['results']:print(row['label'],row['hits'],row['peak'],','.join(row['used']),flush=True)
    if not args.check and not args.seats:
        (DEST/'evidence.json').write_bytes((json.dumps(all_rows,indent=1)+'\n').encode())
    if args.check and (not args.seats or 0 in args.seats):
        page.evaluate('FiveReview.avatarLifecycle()')
        if errors:raise ValueError(errors)
        print('Nasus avatar expired and reset with the round',flush=True)
    page.close()


def controls(b,hd=False):
    """Use lobby, mouse, shortcuts, the scoreboard and practice tools end to end."""
    p=b.new_page(viewport={'width':2560 if hd else 1600,'height':1440 if hd else 900})
    p.set_default_timeout(30000)
    errors=[];external=[]
    p.on('pageerror',lambda e:errors.append(str(e)))
    p.on('requestfailed',lambda e:errors.append(e.url[-110:]))
    p.on('request',lambda e:external.append(e.url) if e.url.startswith(('https:','http:')) else None)
    p.goto(URL+'?hero=veigar&measure=1&seed=7781')
    p.wait_for_function('window.RiftTest?.ready')
    assert p.locator('.row.selected').get_attribute('data-champion')=='veigar'
    assert p.locator('#openTape').is_hidden() and p.locator('#practiceStart').is_hidden()
    assert p.locator('#blueRoster .row').count()==5 and p.locator('#redRoster .row').count()==5
    assert p.locator('#lobby a').first.get_attribute('href').endswith('ready-five/index.html')
    p.evaluate("""()=>{
       window.seenPacks=new Set();
       window.heardSkills=new Set();
       RiftSpellAudio.observe(c=>{
         if(c.op==='started'&&c.volume>0)heardSkills.add(c.hero.toLowerCase()+'.'+c.event)
       });
       function read(){
         if(RiftTest.playing&&!RiftTest.loading){
           const target=RiftTest.ui?.hero?.key;
           for(const [key,g]of RiftTest.view.fx.extra?.packs??[]){
             if(key.toLowerCase()===target)for(const sys of g.used)seenPacks.add(sys)
           }
         }
         requestAnimationFrame(read)
       }
       requestAnimationFrame(read)
    }""")
    for slug,slot,hit in [('nasus','q','q_tar'),('amumu','q','q_tar'),('kassadin','q','q_tar'),
                          ('blitzcrank','q','q_mis_return'),('veigar','r','r_tar')]:
        p.evaluate('heardSkills.clear()')
        row=p.locator('[data-champion="'+slug+'"]')
        who=int(row.get_attribute('data-seat'))
        row.click()
        p.wait_for_function('h=>RiftTest.view.preview?.key===h+"-base"',arg=slug)
        for j in range(4):
            item=p.locator('#abilities img').nth(j)
            item.hover()
            text=p.locator('#tip').inner_text()
            assert text and 'undefined' not in text and 'NaN' not in text and 'QWER'[j] in text,(slug,j,text,errors)
        p.evaluate('seenPacks.clear()')
        p.locator('#enter').click()
        p.wait_for_function('s=>!RiftTest.loading&&RiftTest.frame?.seat===s&&RiftTest.frame.tick>6',arg=who)
        assert p.locator('#practiceTools').is_visible() and p.locator('#saveTape').is_hidden()
        assert p.evaluate('RiftTest.frame.me.rank.join()')=='1,1,1,1'
        assert p.evaluate('RiftTest.frame.me.level')==6
        target=p.evaluate("""seat=>{
          const v=RiftTest.view,rec=v.records.find(x=>x.u.seat===(seat+5)%10);
          if(!rec)return null;
          const pt=v.pickCenter(rec),a=RiftTest.frame.me.pos,b=rec.u.pos;
          return {x:pt.x,y:pt.y,ground:v.actorPoint(b.x,b.y),hit:v.hit(pt.x,pt.y,'enemy')?.seat,dist:Math.hypot(a.x-b.x,a.y-b.y)}
        }""",who)
        assert target and target['hit']==(who+5)%10,(slug,target,errors)
        if slug=='veigar':assert target['dist']<=650,target
        spot=target['ground'] if slug in ['amumu','blitzcrank'] else target
        p.mouse.move(spot['x'],spot['y'])
        for key in 'qwer':
            p.keyboard.down('Shift')
            p.keyboard.press(key)
            p.wait_for_function('!!RiftTest.view.aim')
            p.evaluate('new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(true))))')
            p.keyboard.up('Shift')
        p.keyboard.press(slot)
        if slug=='nasus':p.mouse.click(spot['x'],spot['y'],button='right')
        try:
            p.wait_for_function('k=>seenPacks.has(k)',arg=hit,timeout=6500)
        except Exception as exc:
            details=p.evaluate("""()=>({seen:[...seenPacks],notice:document.querySelector('#notice').textContent,
             tick:RiftTest.frame?.tick,skill:RiftTest.frame?.me.ready,health:RiftTest.frame?.me.hp})""")
            raise RuntimeError(slug,target,details,errors) from exc
        impact={'nasus':'NasusQAttack_OnHit','amumu':'BandageToss_hit','kassadin':'NullLance_OnHit',
                'blitzcrank':'RocketGrabMissile_OnHit','veigar':'VeigarR_OnHit'}[slug]
        p.wait_for_function('name=>heardSkills.has(name)',arg=slug+'.'+impact,timeout=2500)
        if slug=='amumu':
            p.keyboard.press('w')
            p.wait_for_function("seenPacks.has('w_despairpool_tar')")
            p.wait_for_function('RiftTest.frame.me.actions.cast[1]')
            p.keyboard.press('w')
            p.wait_for_function('!RiftTest.frame.areas.some(a=>a.kind===55)')
            p.wait_for_function("heardSkills.has('amumu.AuraofDespair_OnBuffDeactivate')",timeout=2500)
        if slug=='veigar':
            p.keyboard.press('l')
            p.wait_for_function('RiftTest.frame.me.level===7')
            coins=p.evaluate('RiftTest.frame.me.gold')
            p.keyboard.press('g')
            p.wait_for_function('initial=>RiftTest.frame.me.gold>=initial+1000',arg=coins)
            p.keyboard.press('t')
            assert p.locator('#practiceTeleport').get_attribute('aria-pressed')=='true'
            p.mouse.click(420,390,button='right')
            assert p.locator('#practiceTeleport').get_attribute('aria-pressed')=='false'
            p.keyboard.down('Tab')
            p.locator('#scoreboard button[data-i="1"]').click()
            p.keyboard.up('Tab')
            p.wait_for_function('RiftTest.frame.seat===1')
        print(slug,slot,round(target['dist']),p.evaluate('[...seenPacks].join()'),flush=True)
        p.keyboard.press('Escape')
        p.locator('#roster').click()
        p.wait_for_function('!RiftTest.playing&&RiftTest.ready')
        assert p.locator('#lobby').is_visible()
        assert not errors and not external,(errors,external)
    p.close()


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('seats',nargs='*',type=int)
    parser.add_argument('--check',action='store_true')
    parser.add_argument('--hd',action='store_true')
    parser.add_argument('--play',action='store_true')
    args=parser.parse_args()
    with sync_playwright()as pw:
        b=launch(pw)
        try:
            if args.play:controls(b,args.hd)
            else:capture(b,args)
        finally:b.close()
