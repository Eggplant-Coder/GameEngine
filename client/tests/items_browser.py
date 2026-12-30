"""Check the real item list, recipes and purchases offline. No release writes."""
import argparse
import json
from world_browser import ENGINE,URL,DEST,launch,sync_playwright,page

MANIFEST=ENGINE/'client/assets/icons/items.json'

# Compose an index directly from the HUD's icon bindings, without a second
# copy of the PNG folder. All icons are rendered at their native 64x64.
PREVIEW="""async rows=>{
  const c=document.createElement('canvas'),ctx=c.getContext('2d');
  const gap=12,cols=5,pad=36,w=314,h=86,head=102;
  c.width=2*pad+cols*w+(cols-1)*gap;
  c.height=head+Math.ceil(rows.length/cols)*(gap+h)+pad;
  const text=(s,x,y,size,color,weight=600)=>{
    ctx.font=weight+' '+size+'px "Microsoft JhengHei","Segoe UI",sans-serif';
    ctx.fillStyle=color;ctx.fillText(s,x,y,w-101)
  };
  ctx.fillStyle='#07141e';ctx.fillRect(0,0,c.width,c.height);
  text('裝備與飾品',pad,64,34,'#e9cf9d');
  text('76 件物品   /   3 個飾品',c.width-250,61,18,'#94d8d7');
  const imgs=await Promise.all(rows.map(async item=>{
    const img=new Image();img.src=RiftHUD.iconUrl(item.id);
    await img.decode();
    if(img.naturalWidth!==64||img.naturalHeight!==64)throw Error(img.src);
    return img
  }));
  rows.forEach((row,i)=>{
    const x=pad+i%cols*(w+gap),y=head+Math.floor(i/cols)*(gap+h);
    ctx.fillStyle='#0e2231';ctx.fillRect(x,y,w,h);
    ctx.strokeStyle='#836b43';ctx.strokeRect(x+10.5,y+10.5,65,65);
    ctx.drawImage(imgs[i],x+11,y+11);
    text(row.cn,x+90,y+31,18,'#f1f4f6');
    text(row.name,x+90,y+54,15,'#aac2d0',400);
    text('#'+row.id,x+90,y+73,13,'#d3b97d')
  });
  // The file:// page and its sibling PNGs have distinct canvas origins.
  // Capture the rendered sheet in the browser just like a normal HUD.
  c.id='verified-icons';
  c.style.cssText='position:absolute;left:0;top:0;z-index:9999;max-width:none';
  document.body.append(c)
}"""


def gallery(b,manifest,write):
    p,errors=page(b)
    p.goto((ENGINE/'引擎數值.html').as_uri())
    p.locator('#tabs [data-tab="1"]').click()
    p.wait_for_function("document.querySelectorAll('#list img').length===76")
    p.evaluate("Promise.all([...document.querySelectorAll('#list img')].map(i=>i.decode()))")
    result=p.evaluate("""()=>{
      const list=[...RiftHUD.gear.values()];
      const icons=[...document.querySelectorAll('#list button img')];
      return list.map((item,i)=>({id:item.id,name:item.name,cn:item.cn,
        correct:icons[i].src.endsWith('/client/assets/icons/'+item.id+'.png')&&icons[i].naturalWidth===64}))
    }""")
    assert len(result)==76 and all(row['correct'] for row in result)
    assert {str(row['id'])for row in result}==set(manifest)-{'3340','3363','3364'}
    p.locator('#find').fill('2420')
    p.locator('#list button').first.click()
    assert p.locator('#subject img').get_attribute('src').endswith('/2420.png')
    result.sort(key=lambda v:v['id'])
    for k,name in [(3340,'偵查守衛'),(3363,'遠見改造'),(3364,'掃描透鏡')]:
        result.append(dict(id=k,cn=name,name=manifest[str(k)]['name']))
    p.evaluate(PREVIEW,result)
    if write:p.locator('#verified-icons').screenshot(path=str(DEST/'items.png'))
    assert not errors,errors
    print('Catalog and trinkets',len(result),flush=True)
    p.close()


def shop(b,preview=False):
    p,errors=page(b)
    where=(ENGINE/'client/ready-five/arena.html').as_uri() if preview else URL
    p.goto(where+'?measure=1&teams=fixed&seed=7781')
    p.wait_for_function('globalThis.RiftTest?.ready')
    p.locator('[data-seat="2"]').first.click()
    p.locator('#enter' if preview else '#practiceStart').click()
    p.wait_for_function('!RiftTest.loading&&RiftTest.frame?.seat===2&&RiftTest.frame.tick>=4')
    # The five-kit drill opens in mid lane. Use the real recall command
    # before buying rather than changing any shop or range rules.
    if not p.evaluate('RiftTest.frame.me.actions.shop'):
        p.keyboard.press('b')
        p.wait_for_function('RiftTest.frame.me.actions.shop&&RiftTest.ui.f.me.actions.shop',timeout=25000)
    p.keyboard.press('p')
    p.locator('#catalog [data-id="1042"]').wait_for()
    rows=p.evaluate("""async()=>{
      const list=[...document.querySelectorAll('#catalog [data-id]')];
      await Promise.all(list.map(b=>b.querySelector('img').decode()));
      return list.filter(b=>{
        const image=b.querySelector('img');
        return image.src.endsWith('/client/assets/icons/'+b.dataset.id+'.png')&&image.naturalWidth===64
      }).map(b=>Number(b.dataset.id))
    }""")
    assert len(set(rows))==76,(len(set(rows)),errors)
    p.locator('#catalog [data-id="3006"]').click()
    recipe=p.locator('#recipe img').evaluate_all("a=>a.map(i=>i.src.split('/').pop())")
    assert recipe==['1001.png','1042.png','1042.png'],recipe
    p.locator('#recipe [data-id="1042"]').first.click(button='right')
    p.wait_for_function('RiftTest.frame.me.items.includes(1042)',timeout=8000)
    p.locator('#inventory img[src$="/1042.png"]').wait_for()
    p.keyboard.press('Escape')
    p.locator('#items img[src$="/1042.png"]').wait_for()
    p.locator('#items img[src$="/3340.png"]').wait_for()
    p.keyboard.down('Tab')
    icon=p.locator('#scoreboard .is-me img[src$="/1042.png"]')
    icon.wait_for()
    assert icon.evaluate('i=>i.naturalWidth===64')
    p.keyboard.up('Tab')
    assert not errors,errors
    print('Preview' if preview else 'Live','shop',len(rows),'recipe',recipe,'inventory, HUD, scoreboard OK',flush=True)
    p.close()


if __name__=='__main__':
    ap=argparse.ArgumentParser()
    ap.add_argument('--write-preview',action='store_true')
    args=ap.parse_args()
    with sync_playwright()as pw:
        b=launch(pw)
        try:
            gallery(b,json.loads(MANIFEST.read_bytes()),args.write_preview)
            shop(b)
            shop(b,preview=True)
        finally:b.close()
