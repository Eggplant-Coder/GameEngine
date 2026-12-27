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
                    if(/NaN|undefined|\\[object Object\\]/.test(skill))throw Error('Invalid skill table: '+def.name);
                    const graph=document.querySelector('[data-skill-graph]');
                    if(!graph || graph.dataset.skillGraph!==RiftContent.abilities[j].key+'.'+'PQWER'[k])
                      throw Error('Wrong graph: '+def.name);
                    const source=JSON.parse(document.querySelector('.sg-source pre').textContent);
                    if(source.target!==undefined||source.target_type!==def.target_type||source.name!==def.name)throw Error('Wrong JSON '+def.name);
                    const rules=graph.querySelectorAll('[data-rule-id]');
                    if(rules.length!==def.effects.length)throw Error('Rule count: '+def.name);
                    for(const rule of rules){
                       const binding=def.effects[Number(rule.dataset.ruleId)];
                       if(!rule.textContent.includes(binding.key)||!binding.triggers.every(t=>rule.textContent.includes(t)))throw Error('Wrong rule: '+binding.key);
                       for(const op of binding.basic_effects)if(!rule.textContent.includes(Object.keys(op)[0]))throw Error('Missing op: '+binding.key);
                       rule.querySelector('summary').click();
                       if(!rule.innerText.includes('System'))throw Error('Missing system: '+binding.key);
                    }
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
                     if(!body.includes(e.key)||!e.triggers.every(t=>body.includes(t))||!body.includes(e.target))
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
        page.locator('[data-tab="4"]').click()
        page.evaluate("""()=>{
            const preview=RiftSkillGraphs.reserve;
            if(preview.kits.length!==12||preview.pending.join(',')!=='karma'||RiftContent.abilities.length!==10)throw Error('catalog isolation');
            for(const [i,kit] of preview.kits.entries()){
                 document.querySelector('[data-i="'+i+'"]').click();
                 for(const [slot,def] of kit.spells.entries()){
                     document.querySelector('[data-j="'+slot+'"]').click();
                     const graph=document.querySelector('[data-skill-graph]');
                     const key=kit.key+'.'+'PQWER'[slot];
                     const source=JSON.parse(document.querySelector('.sg-source pre').textContent);
                     if(JSON.stringify(source)!==JSON.stringify(def))throw Error('wrong reserve JSON '+key);
                     if(source.target||source.program||!source.target_type)throw Error('legacy skill '+key);
                     if(graph?.dataset.skillGraph!==key || graph.querySelectorAll('details').length!==def.effects.length)throw Error('reserve graph '+key);
                     for(const [id,binding] of def.effects.entries()){
                         const rule=graph.querySelector('[data-rule-id="'+id+'"]');
                         if(!rule?.textContent.includes(binding.key))throw Error('missing rule '+key+' '+binding.key);
                         rule.open=true;
                         if(binding.from&&!rule.textContent.includes('事件來源 '+binding.from))throw Error('wrong source '+key);
                         if(binding.target.ref&&!rule.textContent.includes('操作實例 '+binding.target.ref))throw Error('wrong instance '+key);
                         for(const op of binding.basic_effects){
                             if(!rule.textContent.includes(Object.keys(op)[0]))throw Error('missing operation '+key);
                         }
                     }
                     if(!document.querySelector('#data').innerText.includes('未開放選角'))throw Error('unmarked preview');
                     if(/NaN|undefined|\\[object Object\\]/.test(graph.textContent))throw Error('broken parameter '+key);
                     if(preview.notes[key]&&!document.querySelector('#data').innerText.includes(preview.notes[key]))throw Error('missing note '+key);
                 }
            }
        }""")
        page.locator('[data-tab="1"]').click();page.locator('#find').fill('3078');page.locator('#list button').click()
        assert page.locator('[data-item="3057"]').count()==1
        page.locator('[data-item="3057"]').click();assert '閃耀劍' in page.locator('#subject').inner_text()
        for item,key in [(2003,"regeneration"),(3071,"carve"),(2508,"inflame"),(6653,"torment")]:
            page.locator('#find').fill(str(item))
            page.locator('#list button').click()
            assert key in page.locator('#data').inner_text(),item
        assert not errors,errors
    finally:b.close()
