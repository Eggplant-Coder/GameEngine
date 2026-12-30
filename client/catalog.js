'use strict';
(()=>{
 const $=name=>document.getElementById(name);
 const tables=RiftContent,available=new Set(tables.icons);
 const preview=RiftSkillGraphs.reserve;
 const modes=['英雄與技能','道具與配方','野怪與資源','兵線與建築','技能草案'];
 const creatures=['蒼藍雕紋魔像','赤焰紋章樹怪','啾吉','暗影狼首領','小暗影狼','巨喙鳥','小巨喙鳥','遠古石甲蟲','石甲蟲','小石甲蟲','首波河蟹','河蟹','煉獄飛龍','裂地飛龍','海洋飛龍','疾風飛龍','海克斯飛龍','生化飛龍','遠古巨龍','虛空幼蟲','預示者','巴龍納什'];
 const structures=['近戰小兵','遠程小兵','砲車','超級士兵','外塔','內塔','兵營塔','兵營','主堡塔','主堡'];
 const labels={base:'基礎值',bad:'額外物攻係數',ap:'魔攻係數',ad:'總物攻係數',base_ad:'基礎物攻係數',attack_speed:'攻速加成',
  range:'射程',range_bonus:'額外射程',radius:'半徑',inner:'內圈',speed:'速度',duration:'持續秒數',origin:'起點距離',origin_width:'發射寬度',width:'寬度',angle:'夾角（度）',
  count:'數量',stacks:'層數',slow:'緩速比例',slow_time:'緩速秒數',stun:'暈眩秒數',root:'定身秒數',mana:'魔力',shield:'護盾',period:'間隔（秒）',delay:'延遲（秒）',sight:'視野',recharge:'充能秒數',duration_estimate:'持續時間估算',charges:'充能上限',cast:'前搖（秒）',cd:'冷卻（秒）',cost:'消耗魔力',
  armor:'物理防禦',mr:'魔法防禦',hp:'生命值',regen:'每秒回復',respawn:'重生（秒）',global_gold:'全隊每人金錢',path_radius:'通行半徑',gold:'金錢',xp:'經驗',tower_fraction:'塔擊比例',pct_hit:'額外目前生命比',haste:'技能加速',ms:'跑速',ms_percent:'跑速百分比',lifesteal:'物理吸血',on_hit:'命中附傷',crit:'暴擊率',crit_bonus:'額外暴擊傷害',omnivamp:'全能吸血',penetration:'穿透',tenacity:'韌性',attack_period:'攻擊週期',leash:'牽引距離',cast_tick:'前搖刻度',bonus_hp:'額外生命係數',armor_pen:'物理穿透',magic_pen:'魔法穿透'}
 const baseLabels={ad:'物攻',ap:'魔攻',attack_speed:'攻速',radius:'戰鬥半徑',turret_radius:'戰鬥半徑'};
 // Render effect values directly from the definitions shipped with the simulation.
 // Keep rank/level tables intact for the existing stat table and level picker.
 function effectFields(def) {
   const rows={};
   const effectLabels={
     kraken_low:'低等級傷害',kraken_high:'高等級傷害',overheal_low:'低等級護盾上限',overheal_high:'高等級護盾上限',
     from_level:'成長起始等級',to_level:'成長上限等級',power:'每層增傷比例',max_stacks:'最多層數',
     hp5:'每五秒回復生命',in_combat:'戰鬥中回復魔力',no_mana_ratio:'無魔力英雄治療比例',
     ranged:'遠程',melee:'近戰',outgoing:'造成傷害倍率',incoming:'承受傷害倍率',once:'限用一次',
     bonus_armor:'額外物防係數',base_ad:'基礎物攻係數',bonus_resist:'額外雙防係數',bonus_hp:'額外生命係數',
     interval_ms:'間隔毫秒',delay_ms:'延遲毫秒',magic_lockout_ms:'魔傷疊層間隔毫秒',magic:'魔傷疊層',control:'控制疊層',
     regen_delay_ms:'回復延遲毫秒',regen_interval_ms:'回復間隔毫秒',initial_ms:'初始延遲毫秒',per_hp:'每點生命增傷',cap:'上限',
     unused_bonus:'每顆剩餘彈體增傷比例',ratio:'倍率',fraction:'比例',low:'低等級護盾',high:'高等級護盾',health:'生命',radius:'半徑',
     first_ms:'首次毫秒',evolved_ms:'進化後間隔毫秒',evolve:'進化餵食數',upgrade:'重擊升級餵食數',bonus_gold:'額外金錢',
     final_cost:'進化後消耗數',xp:'經驗',first_xp:'首次額外經驗',hp_per_level:'每級生命回復',mana_per_level:'每級魔力回復',
     hp_max_level:'生命回復成長上限等級',missing_multiplier:'已損資源倍率',growth:'滿級成長',heal_growth:'滿級治療成長',
     upgraded_damage:'升級重擊傷害',evolved_damage:'進化重擊傷害',champion_damage:'英雄傷害',
     by_level:'每級基礎值',by_rank:'基礎值',ad_by_rank:'總物攻係數',bonus_ad:'額外物攻係數',target_max_hp:'目標最大生命係數',
     monster_cap:'對野怪上限',monster_bonus:'對野怪加值',monster_bonus_by_rank:'對野怪加值',monster_multiplier:'對野怪倍率',
     missing_hp_multiplier:'已損生命加成',missing_hp_by_rank:'已損生命係數',max_hp_by_rank:'最大生命係數',owner_max_hp:'自身最大生命係數',
     hp_per_bonus_ad:'每點額外物攻的生命係數',non_hero_cap:'非英雄上限',damage_dealt:'傷害轉治療比例',per_stack:'逐層計算',
     threshold:'門檻',hits:'命中次數',max:'上限',limit:'上限',flat_ms:'返還毫秒',ms:'延長毫秒',
     min_ms:'最短毫秒',ms_per_unit:'每單位距離毫秒',per_stack_resist:'每層雙防',multiplier:'倍率',effect_ref:'作用效果',
     refund_cost:'退還消耗',amount:'數值'
   };
   const statLabels={Slow:'緩速',ArmorReduction:'降防比例',AttackDamageBonus:'額外物攻',AttackSpeed:'攻速加成',MoveSpeed:'移速加成',
     DecayingMoveSpeed:'遞減移速加成',DamageReduction:'減傷',Tenacity:'韌性',Resistances:'雙防',BonusResistRatio:'額外雙防係數',
     ArmorPenetration:'物理穿透',FlatReduction:'固定減傷',ReductionLimit:'減傷上限',MaxHealthRegenPercentPer5:'每五秒最大生命回復（%）',
     FlatMoveSpeed:'固定移速',HealingReduction:'減療比例',MagicResist:'魔防',BaseAttackDamageRatio:'基礎物攻轉換率',InitialReduction:'初始減傷',TurretScale:'塔傷減免倍率'};
   for(const e of def.effects??[]){
     const add=(key,value)=>{
       if(value&&typeof value==='object'&&!Array.isArray(value)){
         for(const [name,v] of Object.entries(value))add(key+' · '+(effectLabels[name]??name),v);
       }else rows[e.key+' · '+key]=Array.isArray(value)?value:[value];
     };
     add('觸發',e.triggers.join(' / '));
     if(e.conditions?.length)add('條件',e.conditions.map(c=>typeof c==='string'?c:JSON.stringify(c)).join(' + '));
     if(def.id){
       add('作用對象',e.target);
       add('效果',e.basic_effects.map(op=>Object.keys(op)[0]).join('、'));
       if(e.cooldown_ms)add('冷卻秒數',e.cooldown_ms/1000);
       if(e.radius)add('範圍半徑',e.radius);
     }
     if(e.duration_ms)add('持續秒數',e.duration_ms/1000);
     if(e.duration_by_rank_ms)add('持續秒數',e.duration_by_rank_ms.map(n=>n/1000));
     if(e.interval_ms){
       add('間隔秒數',e.interval_ms/1000);
       add('首次秒數',(e.first_pulse_ms??e.interval_ms)/1000);
     }
     if(e.stacking?.max>1)add('最多層數',e.stacking.max);
     for(const op of e.basic_effects){
       const [kind,body]=Object.entries(op)[0];
       if(kind==='CreateArea'){
         rows.radius=[body.radius];
         const duration=body.duration_ms??def.duration_ms;
         if(duration!=null)rows.duration=[duration/1000];
         if(body.interval_ms){
           rows.period=[body.interval_ms/1000];
           rows['首跳秒數']=[(body.first_pulse_ms??body.interval_ms)/1000];
           if(body.max_pulses)rows['最多跳數']=[body.max_pulses];
         }
         continue;
       }
       if(!def.id)add('動作',kind);
       if(kind==='ModifyStat'){
         const label=statLabels[body.stat]??body.stat;
         if(def.id&&body.values.length===2){
           add(label+'（近戰）',body.values[0]);add(label+'（遠程）',body.values[1]);
         }else add(label,body.values);
         continue;
       }
       if(body.kind)add(kind==='Shield'?'護盾類型':'控制',body.kind);
       if(body.damage_type)add('傷害類型',body.damage_type);
       if(kind==='Heal'&&typeof body.amount==='number'){
         add('每跳治療',body.amount);
         continue;
       }
       const values=typeof body.amount==='object'?body.amount:body;
       for(let [key,v] of Object.entries(values)){
         if(key==='kind'||key==='damage_type')continue;
         if(v && typeof v==='object'&&!Array.isArray(v)){
           for(const [name,value] of Object.entries(v)){
             add(key+' · '+name,Array.isArray(value)?value.join(' / '):value);
           }
           continue;
         }
         if(key==='per_stack'&&kind==='GainResists')key='per_stack_resist';
         const label=key==='ms'&&kind!=='ExtendDuration'?({CombatGrace:'脫戰提前毫秒',CombatDelay:'戰鬥延遲毫秒',RangedDuration:'遠程持續毫秒'}[kind]??kind)
          :key==='fraction'&&kind!=='HealthThreshold'?'返還比例':effectLabels[key]??labels[key]??key;
         add(label,typeof v==='boolean'?(v?'是':'否'):v);
       }
     }
   }
   return rows
 }
 const field=(k,equip=false)=>(equip&&baseLabels[k])||labels[k]||k.replaceAll('_',' ');
 const num=n=>typeof n==='number'?String(+n.toFixed(4)):n;
 const icon=(k,alt='')=>available.has(String(k))?`<img src="${RiftHUD.iconUrl(k)}" alt="">`:`<span class="number">${alt}</span>`;
 const cards=items=>'<dl class="stats">'+items.map(([k,v])=>`<div><dt>${k}</dt><dd>${num(v)}</dd></div>`).join('')+'</dl>';
 const stats=(rows,equip=false)=>'<div class="scroll"><table><thead><tr><th>欄位</th><th>資料值</th></tr></thead><tbody>'+rows.map(([k,v])=>`<tr><td>${field(k,equip)}<code>${k}</code></td><td>${num(v)}</td></tr>`).join('')+'</tbody></table></div>';
 const heroes=RiftHUD.champions;
 const list=[
   heroes.map(v=>({name:v.cn,detail:v.title,icon:v.key,source:v.source,row:v})),
   [...RiftHUD.gear.values()].map(v=>({name:v.cn,detail:v.id+' · '+v.name,icon:v.id,source:v.source,row:v})),
   tables.jungle.monsters.map((v,i)=>({name:creatures[i],detail:v.kind,source:tables.jungle.sources[v.source],row:v})),
   [...tables.lane.minions,...tables.lane.forts].map((v,i)=>{
     const kind=['Melee','Caster','Siege','Super','Turret','Turret','Turret','Inhibitor','Turret','Nexus'][i];
     return {name:structures[i],detail:i<4?'首波基準':'建築基準',kind,
       source:tables.lane.sources[i<4?kind+'_minion':kind],row:v}
   }),
   preview.kits.map(k=>({name:preview.labels[k.key],detail:k.key,source:k.source,row:k}))
 ];
 let mode=0,selection=0,ability=2,rank=1,level=1;
 function data(){
   const row=list[mode][selection],v=row.row,src=row.source;
   $('subject').innerHTML=icon(row.icon,String(v.id??selection+1))+`<div><h2>${row.name}</h2><p>${row.detail}</p></div><div class="source"><a href="${src.url}" target="_blank" rel="noopener noreferrer">LoL Wiki ↗</a><br>修訂 ${src.revision}　·　${src.date}</div>`;
   $('levelBox').hidden=mode!==0&&mode!==2;
   const min=v.min_level||1;level=Math.max(min,level);
   $('level').min=min;$('level').value=level;$('levelNumber').value=level;
   if(mode===0)champ(v);
   if(mode===1)item(v);
   if(mode===2)monster(v);
   if(mode===3)lane(v);
   if(mode===4)draft(v);
 }
 function draft(kit){
   const slot='PQWER'[ability], spell=kit.spells[ability], key=kit.key+'.'+slot;
   const buttons=kit.spells.map((s,i)=>`<button data-j="${i}" class="${i===ability?'active':''}"><b>${'PQWER'[i]}</b>${s.name}</button>`).join('');
   const pending=preview.pending.map(k=>preview.labels[k]).join('、');
   const rows=Object.entries(spell.stats).map(([k,v])=>[k,v.join(' / ')]);
   const details=stats([['cast',spell.cast],['cost',(spell.cost.mana??spell.cost).join(' / ')],['cd',spell.cd.join(' / ')],...rows]);
   $('data').innerHTML=`<div class="description"><span class="tag">未開放選角</span> 已核對定義與流程圖，實戰行為需逐項驗證。</div>
     <small>第一波候選已取得 ${preview.kits.length} / ${Object.keys(preview.labels).length} 份技能稿。${pending?'待補稿的英雄有'+pending+'。':''}</small>
     <div id="slots">${buttons}</div><h3>${spell.name}</h3>
     ${preview.notes[key]?'<p class="description">'+preview.notes[key]+'</p>':''}
     ${skillDiagram(kit.key,slot,spell,true)}${details}
     <details class="sg-source"><summary>V3 JSON</summary><pre></pre></details>`;
   document.querySelector('.sg-source pre').textContent=JSON.stringify(spell,null,2);
   for(const el of document.querySelectorAll('[data-j]'))el.onclick=()=>{ability=+el.dataset.j;data()};
 }
 function selectionInfo(radius,height,key,redHeight){
   const link=(id,label)=>`<a href="${tables.selection.reference_url.replaceAll('{key}',id)}" target="_blank" rel="noopener noreferrer">${label} ↗</a>`;
   const refs=key.startsWith('sru_order')?link(key,'藍方')+' · '+link(key.replace('order','chaos'),'紅方'):link(key,'角色資料');
   const heights=redHeight==null?num(height):`藍方 ${num(height)}、紅方 ${num(redHeight)}`;
   return `<p class="description"><span class="tag">滑鼠選取</span>選取半徑 ${num(radius)}　選取高度 ${heights}　<small>CommunityDragon · ${refs}</small></p>`
 }
 function champ(v){
   const g=tables.general,n=level-1,growth=n*(g.growth_start+n*g.growth_step);
   const val=k=>v[k]+v[k+'_up']*growth;
   const as=v.base_as+v.as_ratio*v.as_up*growth;
   const metrics=[['生命',val('hp')],['魔力',val('mana')],['基礎攻擊',val('ad')],['基礎跑速',v.ms],
       ['物理防禦',val('armor')],['魔法防禦',val('mr')],['攻速（次／秒）',as],['普攻射程',v.range],
       ['戰鬥半徑',v.radius],['通行半徑',v.path_radius],['生命回復／5 秒',val('hp5')],['魔力回復／5 秒',val('mp5')]];
   const moves=tables.abilities[selection].spells,d=moves[ability];
   const ev=tables.coverage[v.key][ability];
   const isP=ability===0,cap=isP?1:ability===4?3:5;
   rank=Math.min(rank,cap);
   const slotBar=moves.map((s,j)=>`<button data-j="${j}" class="${j===ability?'active':''}">${icon(j?v.icons[j-1]:v.passiveIcon)} <b>${'PQWER'[j]}</b>${j?v.skills[j-1]:'被動'}</button>`).join('');
   let panel=cards(metrics)+selectionInfo(v.selection_radius,tables.selection.champion_heights[v.key],v.key)+`<small>不含裝備、開場加速和臨時增益。英雄等級和技能階級可獨立查閱。</small><div id="slots">${slotBar}</div>
     <div class="description"><span class="tag">${ev.grade==='A'?'規則案例':'部分近似'}</span>${ev.note}</div><h3>${d.name}</h3>`;
   if(!isP)panel+='<div id="ranks">技能階級 '+Array.from({length:cap},(_,j)=>`<button data-r="${j+1}" class="${j===rank-1?'active':''}">${j+1}</button>`).join('')+'</div>';
   panel+=skillDiagram(v.key,'PQWER'[ability],d);
   panel+='<details class="sg-source"><summary>V3 JSON</summary><pre></pre></details>';
   const pick=arr=>arr[Math.min((isP?level:rank)-1,arr.length-1)];
   const costs={cost:d.cost.mana??d.cost};
   if(d.cost.per_second!=null)costs['每秒消耗魔力']=[d.cost.per_second];
   if(d.cost.by_stack){
     const seq=d.cost.by_stack.cost_by_stack;
     costs['消耗魔力（0～'+(seq.length-1)+' 層）']=[seq.join(' / ')];
   }
   const fields={cast:[d.cast],cast_tick:[Math.ceil(1000*d.cast/tables.tick_ms-1e-8)||0],cd:d.cd,...costs,...d.stats,...effectFields(d)};
   if(d.effects.some(e=>e.basic_effects[0].SendProjectile?.mode==='Fan'))panel+=arrows(d,pick);
   if(isP){
     panel+=stats(Object.entries(fields).map(([k,a])=>[k,a.length===2?num(a[0])+' – '+num(a[1]):pick(a)]))
   }else{
     const columns=Array.from({length:cap},(_,i)=>i);
     const rr=Object.entries(fields).map(([k,arr])=>`<tr><td>${field(k)}<code>${k}</code></td>${columns.map(i=>`<td class="${rank===i+1?'active':''}">${num(arr[Math.min(i,arr.length-1)])}</td>`).join('')}</tr>`).join('');
     panel+=`<div class="scroll"><table><thead><tr><th>欄位</th>${columns.map(i=>`<th data-grade="${i+1}" class="${rank===i+1?'active':''}">第 ${i+1} 級</th>`).join('')}</tr></thead><tbody>${rr}</tbody></table></div>`;
   }
   $('data').innerHTML=panel+'<p class="description">係數採小數表示，距離為地圖單位。標有 estimate 的欄位是工程估算。規則案例表示有指定情境的測試，未涵蓋所有可能連招。</p>';
   for(const el of document.querySelectorAll('[data-j]'))el.onclick=()=>{ability=+el.dataset.j;rank=1;data()};
   const raw=RiftSkillGraphs.kits.find(k=>k.key===v.key).spells[ability];
   document.querySelector('.sg-source pre').textContent=JSON.stringify(raw,null,2);
   for(const el of document.querySelectorAll('[data-r]'))el.onclick=()=>{rank=+el.dataset.r;data()};
 }
 function arrows(spell,pick){
   const s=spell.stats;
   const hit=spell.effects.find(effect=>effect.triggers.includes('OnProjectileHit'));
   const amount=hit.basic_effects.find(op=>op.Damage).Damage.amount;
   const terms=[[amount.by_rank?pick(amount.by_rank):0,'基礎傷害'],
     [amount.bonus_ad,'額外物攻'],[amount.ad_by_rank?pick(amount.ad_by_rank):amount.ad,'總物攻'],[amount.ap,'魔攻']];
   const damage=terms.map(([n,label],i)=>i===0?label+' '+num(n):n?num(n*100)+'% '+label:'').filter(Boolean).join('　＋　');
   const n=pick(s.count),angle=pick(s.angle);let lines='';
   for(let i=0;i<n;i++){
     const a=(i/(n-1)-.5)*angle*Math.PI/180;
     const x=18+305*Math.cos(a),y=146+305*Math.sin(a);
     lines+=`<path d="M18 146 L${x} ${y}" marker-end="url(#arrow)" stroke="#91edff" stroke-width="1.6"/>`;
   }
   return `<div class="preview"><svg viewBox="0 0 360 292" role="img" aria-label="${n} 支箭，總夾角 ${angle} 度"><defs><marker id="arrow" markerWidth="7" markerHeight="7" refX="5" refY="3" orient="auto"><path d="M0 0 L6 3 L0 6 L1 3Z" fill="#d6feff"/></marker></defs><path d="M18 146H335" stroke="#406d79" stroke-dasharray="3 4"/>${lines}<circle cx="18" cy="146" r="5" fill="#dfbc7e"/></svg>
   <div><div class="angle">${n} 支　${angle}°</div>${damage}<br>射程 ${pick(s.range)}　·　速度 ${pick(s.speed)}<p><small>上視方向示意。夾角由最外側兩箭量起，未繪出各箭起點偏移。</small></p></div></div>`
 }

function item(v){
   let panel=cards([['總價',v.cost],['售回',v.sell||'不可售回'],['合成費',v.cost-v.recipe.reduce((a,b)=>a+RiftHUD.gear.get(b).cost,0)],['編號',v.id]]);
   if(v.recipe.length)panel+='<h3>合成材料</h3><section class="parts">'+v.recipe.map(id=>{
     const b=RiftHUD.gear.get(id);return `<button data-item="${id}">${icon(id,id)} ${b.cn}　${b.cost}</button>`
   }).join('')+'</section>';
   const entries=Object.entries({...v.stats,...effectFields(v)}).map(([k,value])=>[k,Array.isArray(value)?value.map(num).join(' / '):value]);
   panel+='<h3>數值欄位</h3>'+(entries.length?stats(entries,true):'<p>此道具的作用由使用事件處理。</p>');
   if(v.stats.jungle){
     const shared=effectFields({id:v.id,effects:tables.jungle.companion_effects});
     panel+='<h3>打野夥伴共用效果</h3>'+stats(Object.entries(shared).map(([k,values])=>[k,values.map(num).join(' / ')]),true);
   }
   if(v.group)panel+=`<p class="description">互斥群組　${v.group}</p>`;
   $('data').innerHTML=panel;
   for(const el of document.querySelectorAll('[data-item]'))el.onclick=()=>{selection=list[1].findIndex(x=>x.row.id===+el.dataset.item);$('find').value='';update()}
 }
 function monster(v){
   const k=level-1;
   const seconds=x=>x>0?Math.floor(x/60)+' 分 '+x%60+' 秒':'依事件';
   const s=cards([['生命',v.hp[k]],['攻擊',v.ad[k]],['物理防禦',v.armor[k]],['魔法防禦',v.mr[k]],
    ['首次出現',seconds(v.initial)],['刷新',seconds(v.respawn)],['金錢',v.gold[k]],['經驗',v.xp[k]]]);
   $('data').innerHTML=s+'<h3>營地與戰鬥</h3>'+stats([['leash',v.leash||'不適用'],['range',v.range],['attack_period',v.attack_speed?num(1/v.attack_speed)+' 秒':'無普攻'],['ms',v.ms],['radius',v.radius],['path_radius',v.path_radius]])+
    (v.provisional?`<p class="description">估算或簡化欄位　${v.provisional}</p>`:'')+'<p class="description">數值以出生時的營地等級套表。隊伍增益及打野裝的額外獎勵另計。</p>';
 }
 function lane(v){
   const l=tables.lane;
   const kind=list[mode][selection].kind;
   const pick=tables.selection.units[kind];
   const geometry=pick?selectionInfo(pick.selection_radius,pick.selection_height,pick.key,pick.red_selection_height):'';
   const rows=Object.entries(v);
   if(kind==='Turret')rows.push(['turret_radius',l.turret_radius]);
   $('data').innerHTML=cards([['首波出兵',l.first_wave+' 秒'],['前期出兵間隔',l.wave_intervals[0]+' 秒'],['兵種強化間隔',l.upgrade+' 秒'],['塔攻擊距離',l.turret_range]])+
    geometry+'<h3>基礎數值</h3>'+stats(rows,true)+'<p class="description">塔傷比例為小兵最大生命值的比例，套用物理防禦前計算。各階段升級與局內效果另計。</p>';
 }
 function rows(){
   const q=$('find').value.trim().toLowerCase();
   const items=list[mode].map(({name,detail,icon:k},i)=>(name+' '+detail).toLowerCase().includes(q)?
      `<button class="${i===selection?'active':''}" data-i="${i}">${icon(k,k||i+1)}<span><b>${name}</b><small>${detail}</small></span></button>`:'').join('');
   $('list').innerHTML=items||'<small>沒有符合的項目</small>';
   for(const el of document.querySelectorAll('[data-i]'))el.onclick=()=>{selection=+el.dataset.i;rank=1;level=1;update();window.scrollTo({top:0})};
 }
 function update(){
   $('tabs').innerHTML=modes.map((t,k)=>`<button data-tab="${k}" class="${k===mode?'active':''}">${t}</button>`).join('');
   for(const el of document.querySelectorAll('[data-tab]'))el.onclick=()=>{mode=+el.dataset.tab;selection=0;level=1;rank=1;$('find').value='';$('list').scrollTop=0;update();window.scrollTo({top:0})};
   rows();data()
 }
 $('level').oninput=()=>{level=+$('level').value;data()};$('find').oninput=rows;
 update()
})();
