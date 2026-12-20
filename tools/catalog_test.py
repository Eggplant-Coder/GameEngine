from browser import *
with sync_playwright() as pw:
    b=launch(pw)
    errors=[]
    try:
        page=create_page(b)
        page.set_viewport_size({'width':1440,'height':940})
        page.on('pageerror',lambda e:errors.append(str(e)))
        page.goto((ROOT/'引擎數值.html').as_uri())
        page.set_default_timeout(4000)
        page.locator('[data-r="5"]').click()
        assert '46.25' in page.locator('.angle').text_content()
        assert page.locator('.preview [marker-end]').count()==11
        page.screenshot(path=str(ENGINE/'reports/catalog.png'))
        print(page.evaluate("""()=>{
           let result=[];
           for(let i=0;i<4;i++){
              document.querySelector('[data-tab="'+i+'"]').click();
              const count=document.querySelectorAll('[data-i]').length;
              result.push(count);
              for(let j=0;j<count;j++){
                 document.querySelector('[data-i="'+j+'"]').click();
                 if(!i)for(let k=0;k<5;k++)document.querySelector('[data-j="'+k+'"]').click();
                 const text=document.querySelector('article').innerText;
                 if(text.includes('NaN')||text.includes('undefined'))throw Error(i+':'+j);
                 if(i===0 || (i===3 && j!==7 && j!==9)){
                    const radius=i===0?RiftContent.champions[j].selection_radius:
                       RiftContent.selection.units[['Melee','Caster','Siege','Super'][j]||'Turret'].selection_radius;
                    if(!text.includes('選取半徑 '+radius)||!text.includes('戰鬥半徑')||
                       !document.querySelector('#data a[href^="https://raw.communitydragon.org/"]'))
                       throw Error('Selection data missing for '+i+':'+j);
                 }
              }
           }return result
        }"""))
        page.locator('[data-tab="1"]').click();page.locator('#find').fill('3078');page.locator('#list button').click()
        assert page.locator('[data-item="3057"]').count()==1
        page.locator('[data-item="3057"]').click();assert '閃耀劍' in page.locator('#subject').inner_text()
        assert not errors,errors
    finally:b.close()
