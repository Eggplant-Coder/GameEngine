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
        assert not errors,errors
        for rank,base in enumerate((60,95,130,165,200),1):
            page.locator(f'[data-r="{rank}"]').click()
            shown=page.locator('.preview').inner_text()
            assert f'基礎傷害 {base}' in shown and '100% 額外物攻' in shown,(rank,shown)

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
                 if(!i)for(let k=0;k<5;k++){
                    document.querySelector('[data-j="'+k+'"]').click();
                    const skill=document.querySelector('#data').innerText;
                    const def=RiftContent.abilities[j].spells[k];
                    if(/NaN|undefined/.test(skill))throw Error('Invalid skill table: '+def.name);
                    const area=def.effects.find(e=>e.basic_effects[0].CreateArea)?.basic_effects[0].CreateArea; if(area&&!skill.includes(String(area.radius)))throw Error('Area radius: '+def.name);
                    for(const effect of def.effects??[]){
                      if(!skill.includes(effect.key))throw Error('Missing effect: '+effect.key);
                    }
                 }
                 if(i===1){
                   const item=RiftContent.items[j];
                   const body=document.querySelector('#data').innerText;
                   const defs=[...(item.effects??[]),...(item.stats.jungle?RiftContent.jungle.companion_effects:[])];
                   for(const e of defs){
                     if(!body.includes(e.key)||!body.includes(e.trigger)||!body.includes(e.target))
                       throw Error('Missing item effect '+item.id+' '+e.key);
                     if(e.cooldown_ms&&!body.includes(String(e.cooldown_ms/1000)))throw Error('Cooldown '+item.id);
                     if(e.radius&&!body.includes(String(e.radius)))throw Error('Radius '+item.id);
                   }
                   if(body.includes('[object Object]'))throw Error('Nested data not rendered '+item.id);
                 }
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
        for item,key in [(2003,"regeneration"),(3071,"carve"),(2508,"inflame"),(6653,"torment")]:
            page.locator('#find').fill(str(item))
            page.locator('#list button').click()
            assert key in page.locator('#data').inner_text(),item
        assert not errors,errors
    finally:b.close()
