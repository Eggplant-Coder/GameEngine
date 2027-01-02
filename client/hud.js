const RiftHUD=(()=>{
 const $=id=>document.getElementById(id);
 const html=(el,s)=>{if(el._html!==s){el.innerHTML=s;el._html=s}};
 const txt=(el,s)=>{if(el.textContent!==String(s))el.textContent=s};
 // Original PNGs from the local roster. Keep all item paths and keys stable.
 const skin0Icons=['darius','ezreal','morgana','vi','AshePassive','GarenPassive','AhriPassive','LeonaPassive','LuxPassive',
   'EzrealPassive','EzrealQ','EzrealW','EzrealE','EzrealR','DariusPassive','DariusQ','DariusW','DariusE','DariusR',
   'MorganaPassive','MorganaQ','MorganaW','MorganaE','MorganaR','ViPassive','ViQ','ViW','ViE','ViR'];
 const originalIcons=new Set(skin0Icons);
 const url=k=>'./client/assets/'+(globalThis.RiftFive?.icons.has(k)?'ready-five/':originalIcons.has(k)?'skin0/':'')+'icons/'+k+'.png';
 const icons=new Set(RiftContent.icons);
 const names=['艾希','蓋倫','易大師','阿璃','雷歐娜','伊澤瑞爾','達瑞斯','菲艾','拉克絲','魔甘娜'];
 const en=['ASHE','GAREN','MASTER YI','AHRI','LEONA','EZREAL','DARIUS','VI','LUX','MORGANA'];
 const roles=RiftDraft.roles;
 const objectives={FirstScuttle:'峽谷河蟹',Scuttle:'峽谷河蟹',Herald:'峽谷預示者',Elder:'遠古巨龍',
   Infernal:'火龍',Mountain:'地龍',Cloud:'風龍',Ocean:'水龍',Chemtech:'生化科技飛龍',
   Hextech:'海克斯科技飛龍',Baron:'巴龍',Grub:'虛空幼蟲'};
 const passiveIcons=['AshePassive','GarenPassive','MasterYi_Passive1','AhriPassive','LeonaPassive',
   'EzrealPassive','DariusPassive','ViPassive','LuxPassive','MorganaPassive'];
 const skills=[
  ['AsheQ','Volley','AsheSpiritOfTheHawk','EnchantedCrystalArrow'],
  ['GarenQ','GarenW','GarenE','GarenR'],['AlphaStrike','Meditate','WujuStyle','Highlander'],
  ['AhriQ','AhriW','AhriE','AhriR'],['LeonaShieldOfDaybreak','LeonaSolarBarrier','LeonaZenithBlade','LeonaSolarFlare'],
  ['EzrealQ','EzrealW','EzrealE','EzrealR'],['DariusQ','DariusW','DariusE','DariusR'],['ViQ','ViW','ViE','ViR'],
  ['LuxLightBinding','LuxPrismaticWave','LuxLightStrikeKugel','LuxR'],['MorganaQ','MorganaW','MorganaE','MorganaR']
 ];
 const labels=[
   ['射手的專注','萬箭齊發','鷹擊長空','魔法水晶箭'],['致命打擊','勇氣','審判','蒂瑪西亞制裁'],
   ['先聲奪人','冥想','無極劍道','高原血統'],['幻玉','魅火','傾城','飛仙'],
   ['日輪聖盾','日蝕','太陽聖劍','日輪聖芒'],['秘術射擊','精華躍動','奧術躍遷','精準彈幕'],
   ['毀滅風暴','殘廢打擊','索魂奪命','諾克薩斯斷頭台'],['火瀑連擊','三重極速','震地突擊','勁爆炫妞'],
   ['光明束縛','稜光障壁','光明異點','終極閃光'],['暗影禁錮','痛苦腐蝕','黑暗之盾','靈魂枷鎖']
 ];
 const desc=[
   ['四層專注後，普攻變成連續五箭。','向前方發射扇形箭雨，每個敵人只承受一次傷害。','派出獵鷹沿途開啟視野。','射出巨箭，命中英雄後暈眩並在周圍爆裂。'],
   ['解除緩速並加速，下一次普攻沉默敵人。','短時間獲得護盾、韌性並降低受到的傷害。','旋轉攻擊周圍敵人，再次施放可停止。','指定敵方英雄，依已損失生命造成真實傷害。'],
   ['指定敵人，短暫消失並連續斬擊。','持續回復生命和減傷，移動可取消。','普攻附加真實傷害。','提高跑速和攻速，擊殺或助攻可延長時間。'],
   ['幻玉去程造成魔法傷害，回程造成真實傷害。','短暫加速，三道狐火追擊附近敵人。','魅惑首名命中的敵人，迫使對方走近。','向游標衝刺並攻擊附近敵人，可在時限內再次施放。'],
   ['下一次普攻額外造成暈眩。','提高雙防，稍後對周圍造成傷害。','穿透敵人並衝向最後一名命中的英雄。','落下日光，暈眩中心敵人並緩速外圍。'],
   ['擊中首名敵人，觸發命中效果並減少冷卻。','標記英雄、史詩野怪或建築，再用攻擊或技能引爆。','瞬移並攻擊附近的敵人，優先尋找標記。','發射貫穿戰場的能量波。'],
   ['外圈斧刃傷害較高，命中英雄或大型野怪可回血。','強化下一次普攻並緩速敵人。','拉回錐形範圍內的敵人。','依流血層數斬擊英雄，成功擊殺可再次施放。'],
   ['按住蓄力，放開後向前突進，撞上英雄時停止。','被動。第三次命中造成額外傷害並降低物防。','強化下一次普攻，對目標後方造成錐形傷害。','指定敵方英雄追擊，沿途撞開其他敵人。'],
   ['定身前兩名命中的敵人。','魔杖往返時為自己和穿過的友方英雄加盾。','緩速並照亮區域，再次施放引爆。','向遠方發射光束，觸發並刷新光芒印記。'],
   ['定身第一名命中的敵人。','持續傷害區域內的敵人，對低血量目標更有效。','替友方英雄抵擋魔法傷害與控制。','束縛附近英雄。未離開鎖鏈範圍的目標會再次受傷並暈眩。']
 ];
 const itemNames=['長劍','速度之靴','匕首','布甲','紅水晶','暴風之劍','十字鎬','狂戰士護脛','吸血鬼權杖','增幅典籍','爆裂魔杖','巨型魔棒','藍水晶','仙女護符','抗魔斗篷','鎖子甲','巨人腰帶','生命藥水','多蘭之劍','反曲弓','控制守衛','多蘭之戒','多蘭之盾','靈巧披風','無盡之刃','死亡之帽','黑色切割者','步履破壞者','殞落王者之劍','荊棘之甲','日炎聖盾','中婭沙漏','盧登回音','日輪的加冕','法師之靴','鍍板鋼蓋','水星之靴','愛歐尼亞之靴','嗜血者','海妖殺手','幻影之舞','星蝕','閃耀劍','疾風雛幼','踏苔蜥幼苗','焰爪小狼','淨蝕','燃燒寶石','海神之斧','荊棘之背心','斑比的熔渣','探索者護腕','失落之章','海克斯科技發電機','發光微粒','縛爐之斧','狂熱','考菲爾德的戰錘','三相之力','迅捷之羽','負極斗篷','惡魔法典','殘暴之力','多明尼克的問候','妖夢鬼刀','史特拉克手套','虛空之杖','黎安卓的折磨','自然之力','最後耳語','正午箭袋','掘道者','枯萎珠寶','幽魂面具','命定灰燼','翼月甲板'];
 const gear=new Map(RiftContent.items.map((it,i)=>[it.id,{...it,cn:itemNames[i]||it.name}]));
 for(const row of globalThis.RiftFive?.heroes??[]){
   const i=RiftContent.champions.findIndex(v=>v.key===row.key);
   names[i]=row.cn;en[i]=row.hero.toUpperCase();
   passiveIcons[i]=row.spells[0].icon;
   skills[i]=row.spells.slice(1).map(s=>s.icon);
   labels[i]=row.spells.slice(1).map(s=>s.name);
   desc[i]=row.hints
 }
 const champs=RiftContent.champions.map((h,i)=>{
   const kit=RiftContent.abilities[i].spells.slice(1);
   return {...h,index:i,skin:url(h.key),cn:names[i]??h.key,title:en[i]??h.key.toUpperCase(),
     passiveIcon:passiveIcons[i]??h.key,icons:skills[i]??kit.map(()=>h.key),
     skills:labels[i]??kit.map(a=>a.name),kit};
 });
 const defaultLineup=RiftContent.default_roster.map(i=>champs[i]);
 const stats={hp:'生命',ad:'攻擊',ap:'魔攻',mr:'魔防',armor:'物防',mana:'魔力',haste:'技能加速',ms:'跑速',
   attack_speed:'攻速',lifesteal:'吸血',omnivamp:'全能吸血',crit:'暴擊',crit_bonus:'暴擊傷害',
   magic_pen:'魔法穿透',armor_pen:'物理穿透',pct_magic_pen:'魔法穿透',lethality:'物理致命',tenacity:'韌性',ms_percent:'跑速',mana_regen:'魔力回復',ap_ratio:'魔攻增幅'};
 const details={2003:'持續回復生命。',2055:'放置一支控制守衛，揭露並停用附近敵方守衛。',3153:'普攻附加目前生命值比例傷害。',3078:'施放技能後強化下一次普攻。',3057:'施放技能後強化下一次普攻。',3075:'反彈普攻傷害。',3071:'物理傷害可疊加破甲。',3190:'使用後為附近友軍加盾。',6631:'使用後傷害並緩速附近敵人。',3077:'使用後傷害附近敵人。',6655:'技能命中時對附近敵人發射額外魔法彈。',3046:'無視一般單位碰撞。',3068:'戰鬥中持續灼燒身旁敵人。',1101:'打野夥伴，需重擊。',1102:'打野夥伴，需重擊。',1103:'打野夥伴，需重擊。'};
 const companionLimit=RiftContent.jungle.companion_effects.find(e=>e.triggers.includes('OnPurchase')).basic_effects[0].CompanionProgress.evolve;
 for(const item of gear.values()){
   const effect=trigger=>item.effects?.find(e=>e.triggers.includes(trigger));
   const use=effect('OnUse');
   if(use?.basic_effects[0].Control?.kind==='Stasis'){
     const once=use.adjustment.Consumption.once;
     details[item.id]=(once?'限用一次，':'使用後')+'進入 '+use.duration_ms/1000+' 秒停滯狀態。';
   }
   if(item.id===1043)details[item.id]='普攻命中附加 '+effect('OnHit').basic_effects[0].Damage.amount.by_rank[0]+' 點物理傷害。';
   if(item.id===1054)details[item.id]='每 5 秒回復 '+effect('OnRegenPulse').basic_effects[0].ResourceRegen.Health.hp5+' 生命。受傷後增加回復量。';
   if(item.id===6672)details[item.id]='每 '+effect('OnHit').stacking.max+' 次命中造成額外傷害。';
 }
 const failed={InvalidTarget:'無法指定這個目標',OutOfRange:'距離過遠',Unlearned:'請先升級技能',Cooldown:'尚在冷卻',NoResource:'魔力、充能或層數不足',Disabled:'目前無法行動',Unavailable:'目前無法使用',Full:'背包已滿',NoSkillPoint:'沒有可分配的技能點',Dead:'等待復活',InsufficientGold:'金錢不足',InvalidPoint:'請選擇有效落點',UnknownItem:'這個欄位沒有道具'};
 const statsText=i=>Object.entries(i.stats).filter(([k])=>stats[k]).map(([k,v])=>stats[k]+' +'+(v>0&&v<1?+(100*v).toFixed(2)+'%':v)).join('　');
 const icon=id=>icons.has(String(id))?`<img draggable="false" alt="" src="${url(id)}">`:`<small class="missing">${gear.get(+id)?.cn.slice(0,2)||'◇'}</small>`;
 const tickMs=RiftContent.tick_ms;
 const clock=t=>String(Math.floor(t*tickMs/60000)).padStart(2,'0')+':'+String(Math.floor(t*tickMs/1000)%60).padStart(2,'0');
 const seconds=(ready,t)=>{
   const ms=(ready-t)*tickMs;
   return ms>0?(ms<1000?(ms/1000).toFixed(1):Math.ceil(ms/1000)):''
 };
 const slots='123567';
 // Base costs, per-second toggles and per-stack costs come from the live kit.
 function resourceCost(cost,rank,stacks){
   if(cost.per_second)return cost.per_second+'/秒';
   const values=cost.mana??cost;
   let amount=values[Math.min(values.length-1,Math.max(0,rank-1))]??0;
   if(cost.by_stack){
     const table=cost.by_stack.cost_by_stack;
     amount=(cost.by_stack.replaces_base_cost?0:amount)+table[Math.min(stacks,table.length-1)]
   }
   return amount||''
 }
 const attributes=[
   ['物理攻擊','ad',1218],['魔法攻擊','ap',1290],['物理防禦','armor',1338],['魔法防禦','mr',1698],
   ['攻擊速度','attack_speed',1362],['攻擊距離','range'],['暴擊率','crit'],['移動速度','ms',1722]
 ];
 const itemTip=id=>{const v=gear.get(+id);return v?`<b>${v.cn}</b><small>${v.name}　·　${v.cost} 金</small>${statsText(v)}<span class="sub">${details[v.id]||''}</span>`:''};
 const abilityTip=(i,j,rank=1)=>{
   const a=champs[i].kit[j];let k=rank-1;
   const val=x=>x[Math.min(x.length-1,Math.max(0,k))];
   const cost=a.cost.mana??a.cost;
   const mana=a.cost.by_stack?a.cost.by_stack.cost_by_stack.join(' / '):
     a.cost.per_second?'每秒 '+a.cost.per_second:val(cost);
   return `<b>${champs[i].skills[j]}　[${'QWER'[j]}]</b><small>${a.target==='Passive'?'被動':val(a.cd)+' 秒　·　'+mana+' 魔力'+(a.stats.range?'　·　射程 '+val(a.stats.range):'')}</small>${desc[i]?.[j]??''}<span class="sub">${a.name}</span>`
 };
 function showTip(el,value){
   const tip=$('tip');
   if(!value){tip.hidden=true;return}
   tip.innerHTML=value;tip.hidden=false;
   const rect=el.getBoundingClientRect(),w=tip.offsetWidth,h=tip.offsetHeight;
   const level=el.querySelector('.plus:not([hidden])')?.getBoundingClientRect();
   const anchor=level?level.top-level.height*.8:rect.top;
   const top=anchor>=h+18?anchor-h-10:rect.bottom+10;
   tip.style.left=Math.max(8,Math.min(innerWidth-w-8,rect.left+(rect.width-w)/2))+'px';
   tip.style.top=Math.max(8,Math.min(innerHeight-h-8,top))+'px'
 }
 function tooltip(el,get){
   el.onmouseenter=()=>showTip(el,get());
   el.onmouseleave=()=>{$('tip').hidden=true}
 }
 // Public TAB data only. Seats and the hero roster are independent.
 const laneOrder=[0,1,2,3,4],boardOrder=[...laneOrder,...laneOrder.map(i=>i+5)];
 const spellsFor=seat=>RiftContent.seat_roles[seat%5]==='jungle'?['Smite','Flash']:['Flash','Heal'];
 const spellNames={Flash:'閃現',Smite:'重擊',Heal:'治癒'};
 const elements=['Infernal','Mountain','Ocean','Cloud','Hextech','Chemtech'];
 const glyph={
   range:'M11 1h2v3a8 8 0 0 1 7 7h3v2h-3a8 8 0 0 1-7 7v3h-2v-3a8 8 0 0 1-7-7H1v-2h3a8 8 0 0 1 7-7zm1 5a6 6 0 1 0 0 12 6 6 0 1 0 0-12m0 3 3 3-3 3-3-3z',
   crit:'M1 2l11 7-1-7 5 8 4-5 2 16H4l5-4-8-4 8 1z',
   kill:'M19 2h3v4L10 17l2 3-2 1-3-3-3 4-2-2 4-4-3-3 1-2 3 2z',
   tower:'M3 3h4v3h3V3h4v3h3V3h4v7l-4 3-1 6 2 3H6l2-3-1-6-4-3zM9 11l3 4 3-4-3-2z',
   Baron:'M1 3l6 4 1-5 4 5 4-5 1 5 6-4-3 10-4 2-4 8-4-8-4-2zM5 9l3 4 3-1zm14 0-6 3 3 1zM10 15l2 4 2-4z',
   Grub:'M3 6l4-4 5 1 5-1 4 4-2 5 4 4-4 6-7 1-7-1-4-6 4-4zM9 7l3 4 3-4-3-2zm-5 8 3 4 3-4-3-2zm10 0 3 4 3-4-3-2z',
   Herald:'M1 4l5 4 6-6 6 6 5-4-3 12-8 6-8-6zM5 12q7 9 14 0-7-8-14 0M10 12l2-3 2 3-2 3z',
   dragon:'M1 2l7 4 4-4 4 4 7-4-3 10-3-3-1 5-4 8-4-8-1-5-3 3zM9 8l3 5 3-5-3-2z',
   switch:'M2 7h13V3l7 6-7 5v-4H2zm20 10H9v4l-7-6 7-4v4h13z',
   watch:'M1 12Q12-4 23 12 12 28 1 12M6 12a6 6 0 1 0 12 0 6 6 0 1 0-12 0M9 12a3 3 0 1 0 6 0 3 3 0 1 0-6 0',
   bot:'M3 3h14l-4 4H7v6l-4 4zm18 4v14H7l4-4h6v-6zM9 9h6v6H9z',
   top:'M3 3h14l-4 4H7v6l-4 4zm18 4v14H7l2-2h10V9zM9 9h6v6H9z',
   jungle:'M1 5l7 6L5 1q8 6 7 16l7-16-2 9 6-5-6 11-5 7-5-7z',
   mid:'M3 3h13l-4 4H7v5l-4 4zm18 5v13H8l4-4h5v-5zM2 20 20 2h3v3L5 23H2z',
   support:'M1 5h8l3 4 3-4h8l-5 6-4-1 2 9-4 4-4-4 2-9-4 1zM9 2h6l-3 5z'
 };
 const mark=k=>`<svg aria-hidden="true" viewBox="0 0 24 24"><path fill="currentColor" fill-rule="evenodd" d="${glyph[k]}"/></svg>`;
 const campData=new Map(RiftContent.jungle.monsters.map(m=>[m.kind,m]));
 const firstSpawn=kind=>campData.get(kind==='dragon'?'Infernal':kind)?.initial;
 const boardClock=ms=>ms>0?Math.floor(Math.ceil(ms/1000)/60)+':'+String(Math.ceil(ms/1000)%60).padStart(2,'0'):'';
 const boardCounts=[['Baron','巴龍'],['Grub','虛空幼蟲'],['Herald','峽谷預示者'],['tower','摧毀防禦塔']];
 const boardTimers=['Baron','Herald','Grub','dragon'];
 const timerTitle=k=>k==='dragon'?'元素飛龍':objectives[k];
 function dragonSlots(list){
   const slots=[];
   list.forEach((n,i)=>{
     const type=elements[i];
     for(let j=0;j<n&&slots.length<4;j++)slots.push(`<i class="${type}" title="${objectives[type]}">${mark('dragon')}</i>`)
   });
   return slots.join('')+'<i></i>'.repeat(4-slots.length)
 }
 function scoreHeader(ui,f){
   const towers=[0,0],progress=ui.boardProgress;
   for(const fort of ui.view.forts??[]){
     if(fort.hp>0)continue;
     const building=RiftContent.geometry.forts[fort.site];
     if(building?.role.endsWith('-turret'))towers[building.team==='Blue'?1:0]++
   }
   const timers=boardTimers.map(k=>{
     const due=progress.next[k]??firstSpawn(k)*1000;
     const remain=boardClock(due-f.tick*tickMs);
     const seen=f.units.some(u=>u.hp>0&&(k==='dragon'?elements.includes(u.monster):u.monster===k));
     return `<div title="${timerTitle(k)}　${remain|| (seen?'已出現':'無公開倒數')}">${mark(k)}<span>${remain||(seen?'◆':'—')}</span></div>`
   }).join('');
   const side=t=>{
     const stats={tower:towers[t],Grub:f.grubs?.[t],Herald:progress.Herald[t],Baron:progress.Baron[t]};
     return `<div class="sb-totals side${t}">${boardCounts.map(([k,name])=>
       `<span title="${name}">${mark(k)}${stats[k]??'—'}</span>`).join('')}</div>`
   };
   return `<div class="sb-timers" aria-label="野怪倒數">${timers}</div>
     <div class="sb-drakes" title="元素飛龍">${dragonSlots(f.drakes?.[0]??[])}<b>${mark('dragon')}</b>${dragonSlots(f.drakes?.[1]??[])}</div>
     <div class="sb-head">${side(0)}<div class="sb-kills" title="隊伍擊殺"><span class="side0">${ui.scores[0]}</span>${mark('kill')}<span class="side1">${ui.scores[1]}</span></div>${side(1)}</div>`
 }
 function statbar(id,value,max){
   const box=$(id);box.hidden=!max;if(!max)return;
   const w=Math.max(0,Math.min(100,100*value/max)).toFixed(2)+'%';
   if(box.firstElementChild.style.width!==w)box.firstElementChild.style.width=w;
   txt(box.lastElementChild,Math.ceil(value)+' / '+Math.ceil(max))
 }
 function price(id,items){
   const v=gear.get(id);let total=v.cost;
   for(const part of v.recipe){
     const ix=items.indexOf(part),sub=gear.get(part);
     if(ix>=0){total-=sub.cost;items[ix]=0}
     else total-=sub.cost-price(part,items)
   }
   return Math.max(0,total)
 }
 class HUD{
   constructor(view,input,seat){
     this.view=view;this.send=input;this.switch=seat;
     this.f=null;this.ready=0;this.name='';this.prevShop='';this.chosen=1055;this.sale=-1;this.filter=0;this.selected=null;
     this.lineup=defaultLineup.slice();
     this.portraits=champs.map(v=>{const p=new Image();p.src=v.skin;return p});
     this.map=new Image();this.map.src='./client/assets/maps/rift-minimap.webp';
     this.mapCanvas=$('mini');this.mapCtx=this.mapCanvas.getContext('2d');
     this.mapCanvas.width=this.mapCanvas.height=540;
     $('ourScore').nextElementSibling.textContent='vs';
     const passive=document.createElement('div');
     passive.id='passive';
     $('skills').before(passive);
     const recall=document.createElement('button');
     recall.id='recall';recall.type='button';recall.title='回城 (B)';
     recall.setAttribute('aria-label',recall.title);
     recall.innerHTML=`<img src="${url('Recall')}" alt="" draggable="false"><i>B</i>`;
     recall.onclick=()=>this.send('Recall');
     $('items').after(recall);
     $('attrs').innerHTML=attributes.map(([label,key,x])=>
       `<div title="${label}" aria-label="${label}"><i class="stat-${key}"${x?' style="--sx:-'+x/20+'em"':''}>${x?'':mark(key)}</i><b></b></div>`
     ).join('');
     this.statValues=[...$('attrs').querySelectorAll('b')];
     $('gold').onclick=()=>this.shop();$('sell').onclick=()=>{if(this.sale>=0)this.send({Sell:this.sale})};
     $('search').oninput=()=>this.refreshShop();
     this.reset()
   }
   reset(){
     clearTimeout(this.recipeClick);
     this.seat=-1;this.f=null;this.selected=null;this.sale=-1;
     this.scores=[0,0];this.bySeat=Array(10).fill(null);this.prevShop='';
     this.boardNodes=null;this.boardProgress=null;this.oldNotices=[];
     this.rows=[];this.lastTick=-1;this.lastTarget=null;
     $('notice').textContent='';$('status').textContent='';html($('feed'),'');
     $('announcer').textContent='';$('tip').hidden=true;$('target').hidden=true;
     for(const id of ['shop','help','scoreboard','menu'])$(id).hidden=true
   }
   picker(pick){
     const tray=$('draftChoices');
     const lookup=new Map(champs.map(h=>[h.key,h]));
     $('lobby').classList.add('drafting');
     tray.hidden=false;
     document.querySelector('.selection-label b').textContent='先選席位，再挑英雄';
     for(const index of [0,1,2,3,4]){
       const group=document.createElement('div'),title=document.createElement('div');
       group.className='pool';group.dataset.role=index;title.textContent=roles[index];
       group.style.gridTemplateColumns='repeat('+RiftDraft.pools[index].length+',var(--tile))';
       group.append(title);
       for(const key of RiftDraft.pools[index]){
         const hero=lookup.get(key);
         const button=document.createElement('button');
         button.type='button';button.className='pick';button.dataset.pick=key;
         button.innerHTML='<img alt=""><span></span>';
         button.firstChild.src=hero.skin;
         button.lastChild.textContent=hero.cn;
         button.onclick=()=>pick(key);
         group.append(button)
       }
       tray.append(group)
     }
   }
   pickState(i){
     const h=this.lineup[i],team=i<5?'藍隊':'紅隊';
     $('lobby').dataset.side=i<5?'blue':'red';
     document.querySelector('.selection-label b').textContent=team+'　·　'+roles[i%5];
     for(const btn of $('draftChoices').querySelectorAll('.pick')){
       const active=btn.dataset.pick===h.key;
       const role=Number(btn.parentElement.dataset.role);
       btn.disabled=role!==i%5;
       btn.parentElement.classList.toggle('available',!btn.disabled);
       btn.setAttribute('aria-pressed',String(active));
       btn.title=btn.disabled?'先選擇'+roles[role]+'席位':team+roles[role]+'選擇'+btn.textContent;
       btn.setAttribute('aria-label',btn.disabled?btn.textContent+' · '+roles[role]:btn.title)
     }
   }
   lobby(select){
     for(const side of [0,1]){
       const team=$(side?'redRoster':'blueRoster');
       team.innerHTML=`<div class="side">${side?'紅隊':'藍隊'}</div>`;
       for(const slot of laneOrder){
         const i=side*5+slot,h=this.lineup[i],row=document.createElement('button');
         row.className='row';row.dataset.seat=i;row.dataset.champion=h.key;
         row.innerHTML=`<img src="${h.skin}" alt=""><span><b>${h.cn}</b><small>${roles[slot]}</small></span><i>0${team.children.length}</i>`;
         row.setAttribute('aria-label',(side?'紅隊':'藍隊')+roles[slot]+' '+h.cn);
         row.onclick=()=>select(i);team.append(row)
       }
     }
   }
   choose(i){
     document.querySelectorAll('.row').forEach(el=>{
       el.classList.toggle('selected',Number(el.dataset.seat)===i);
       el.setAttribute('aria-pressed',el.classList.contains('selected'))
     });
     const h=this.lineup[i];txt($('role'),h.title);txt($('name'),h.cn);
     $('abilities').innerHTML=h.icons.map(icon).join('');
     Array.from($('abilities').children).forEach((el,j)=>tooltip(el,()=>abilityTip(h.index,j)))
   }

bind(i){
     this.seat=i;this.ally=i<5?0:1;this.hero=this.lineup[i];this.jungle=RiftContent.seat_roles[i%5]==='jungle';
     this.summoners=spellsFor(i);
     $('portrait').firstElementChild.src=this.hero.skin;
     const passive=RiftContent.abilities[this.hero.index].spells[0];
     $('passive').innerHTML=`<img src="${url(this.hero.passiveIcon)}" alt="${passive.name}" draggable="false">`;
     tooltip($('passive'),()=>`<b>${this.hero.cn} · 被動</b><small>${passive.name}</small>`);
     $('skills').replaceChildren();
     const icons=[...this.hero.icons,...this.summoners.map(k=>'Summoner'+k)];
     this.keys=icons.map((ico,j)=>{
       const el=document.createElement('button');const label='QWERDF'[j];
       el.className='ability'+(j>3?' summoner':'');el.setAttribute('aria-label',label);
       el.innerHTML=icon(ico)+`<i>${label}</i><small class="cost"></small><strong></strong><div class="lvl"></div><div class="plus" hidden></div>`;
       const plus=el.querySelector('.plus');
       plus.title='升級 '+label+' (Ctrl + '+label+')';
       plus.onclick=e=>{
         e.stopPropagation();
         if(!this.readOnly&&this.f?.me.actions.learn[j])this.send({Learn:label})
       };
       el.onclick=e=>{if(j<4&&e.ctrlKey)this.send({Learn:label});else this.arm?.(label)};
       tooltip(el,()=>j<4?abilityTip(this.hero.index,j,this.f?.me.rank[j]||1):({Flash:'<b>閃現</b><br>朝游標瞬移，最遠 400。',Heal:'<b>治癒</b><br>治療自己和附近一名友軍。',Smite:'<b>重擊</b><br>指定野怪或小兵，對目標造成真實傷害。'})[this.summoners[j-4]]);
       $('skills').append(el);
       return {el,plus,cd:el.querySelector('strong'),cost:el.querySelector('.cost'),rank:el.querySelector('.lvl')}
     });
     $('items').replaceChildren();
     this.bag=Array.from({length:7},(_,j)=>{
       const el=document.createElement('button');el.className='gear'+(j===6?' ward':'');
       el.onclick=()=>j===6?this.arm?.('4'):this.arm?.(slots[j]);
       tooltip(el,()=>j===6?'<b>守衛</b><br>在游標處放置守衛，獲得附近視野。':itemTip(this.f.me.items[j]));
       $('items').append(el);
       return el
     });
     $('party').replaceChildren();
     this.mates=[];
     for(const role of laneOrder){
       const n=this.ally*5+role;if(n===i)continue;
       const el=document.createElement('button');el.title=this.lineup[n].cn;el.dataset.seatId=n;
       el.innerHTML=icon(this.lineup[n].key)+'<i class="ally-hp"></i><i class="ally-mana"></i><b class="ally-timer"></b><span></span>';
       el.onclick=()=>{const u=this.bySeat[n];if(!u)return;this.view.locked=false;this.view.focus={...u.pos}};
       $('party').append(el);this.mates.push({el,seat:n})
     }
     this.chosen=this.jungle?1103:['ahri','lux','morgana','veigar','kassadin'].includes(this.hero.key)?1056:['garen','leona','darius','nasus','blitzcrank'].includes(this.hero.key)?1054:1055;
     this.sale=-1;this.prevShop='';
   }
   notify(message,life=1600){
     txt($('notice'),failed[message]||message);
     this.hideNotice=performance.now()+life
   }
   announce(message,tick){
     txt($('announcer'),message);this.hideTitle=tick*tickMs+2700
   }
   frame(f,first=false){
     this.f=f;if(f.kills)this.scores=f.kills;
     if(first||this.seat!==f.seat){
       if(this.seat!==f.seat)this.bind(f.seat);
       this.selected=null;this.bySeat.fill(null);this.lastTick=-1;this.lastTarget=null;
       this.hideTitle=0;$('announcer').textContent=''
     }
     if(first||!this.boardProgress||f.dropped||f.tick<this.boardProgress.tick){
       const start=k=>f.tick*tickMs<firstSpawn(k)*1000?[0,0]:[null,null];
       this.boardProgress={Baron:start('Baron'),Herald:start('Herald'),next:{},last:-1};
       this.oldNotices=[]
     }
     this.boardProgress.tick=f.tick;
     for(const u of f.units)if(u.seat!==null)this.bySeat[u.seat]=u;
     // The World owns the bounded feed. A frame can contain the same notice
     // as its predecessor; render the current list, never score a Death twice.
     let feed='';
     // Offline V6 frames predate the persistent feed and TAB projection.
     if(!f.kill_feed){
       this.oldNotices=this.oldNotices.filter(e=>(f.tick-e.tick)*tickMs<5100);
       for(const e of f.events)if(e.kind==='Death'&&e.target?.slot<10&&(f.tick-e.tick)*tickMs<834)
         this.oldNotices.unshift(e);
       for(const e of this.oldNotices.slice(0,10)){
         const killer=e.source?.slot<10?icon(this.lineup[e.source.slot].key):'';
         feed+='<div>'+killer+' ⚔ '+icon(this.lineup[e.target.slot].key)+'</div>'
       }
     }
     for(let i=(f.kill_feed?.length??0)-1;i>=0;--i){
       const k=f.kill_feed[i], killer=this.lineup[k.killer_seat],victim=this.lineup[k.victim_seat];
       let assists='';
       for(let seat=0;seat<this.lineup.length;seat++){
         if(k.assist_mask&(1<<seat))assists+=icon(this.lineup[seat].key);
       }
       const side=Math.floor(k.killer_seat/5)===Math.floor(f.seat/5)?'ally':'enemy';
       feed+='<div class="'+side+'"><span class="assist-icons">'+assists+'</span>'+icon(killer.key)+mark('kill')+icon(victim.key)+'</div>';
     }
     html($('feed'),feed);
     for(const e of f.events){
       if((f.tick-e.tick)*tickMs>417)continue;
       if(e.kind==='Death'&&e.target?.slot>=10&&e.target.slot<40){
         const site=RiftContent.geometry.forts[e.target.slot-10];
         this.announce((site.team===this.view.team?'我方':'敵方')+(site.role==='inhibitor'?'兵營':'防禦塔')+'已被摧毀',e.tick)
       }
       if(e.kind==='Objective'){
         const mob=RiftContent.jungle.monsters[e.value%100],kind=mob?.kind;
         const side=Math.floor(e.value/100),progress=this.boardProgress;
         if(e.id!=null&&e.id<=progress.last)continue;
         progress.last=e.id??progress.last;
         if((kind==='Baron'||kind==='Herald')&&progress[kind][side]!=null)progress[kind][side]++;
         if(mob?.respawn){
           const timer=elements.includes(kind)||kind==='Elder'?'dragon':kind;
           const count=f.drakes?.[side]?.reduce((n,k)=>n+k,0)??0;
           // A release notification can precede its matching state by one sample.
           const pending=(f.sampleTick??f.tick)<=e.tick?1:0;
           const soul=timer==='dragon'&&(kind==='Elder'||count+pending>=4);
           const delay=soul?campData.get('Elder').respawn:mob.respawn;
           progress.next[timer]=e.tick*tickMs+1000*delay
         }
         this.announce((side===this.ally?'我方':'敵方')+'擊殺'+(objectives[kind]??'史詩野怪'),e.tick)
       }
       if(e.source?.slot===f.seat&&e.kind?.Rejected)this.notify(e.kind.Rejected);
       if(e.source?.slot===f.seat&&e.kind==='Level')this.announce('升級至 '+e.value+' 級',e.tick)
     }
     if(f.dropped>0)this.notify('已略過 '+f.dropped+' 筆舊事件')
   }
   draw(now,force=false){
     const f=this.f;if(!f)return;
     if(now>this.hideNotice)txt($('notice'),'');
     if(f.tick*tickMs>=this.hideTitle)txt($('announcer'),'');
     // The map also follows free camera movement. DOM stats are discrete:
     // never defer a new sample or visibility change to a wall-clock timer.
     this.drawMap();
     if(this.selected!=null&&!this.view.shown.has(this.selected))this.selected=null;
     const tick=Math.floor(f.tick);
     if(!force&&this.lastTick===tick&&this.lastTarget===this.selected&&!f.events.length)return;
     this.lastTick=tick;this.lastTarget=this.selected;
     const h=f.me,t=f.tick,score=f.scoreboard?.[f.seat]??h;
     statbar('hp',h.hp,h.max_hp);statbar('mana',h.mana,h.max_mana);
     txt($('portrait').lastElementChild,score.level);
     const xp=h.next_level_xp?Math.min(1,h.xp/h.next_level_xp):1;
     $('portrait').style.setProperty('--xp',(xp*360).toFixed(1)+'deg');
     $('portrait').title=h.next_level_xp?'經驗值 '+Math.floor(h.xp)+' / '+h.next_level_xp:'等級已滿';
     txt($('clock'),clock(t));txt($('kda'),score.kills+' / '+score.deaths+' / '+score.assists);
     txt($('cs'),score.cs);txt($('gold'),Math.floor(h.gold));
     txt($('ourScore'),this.scores[this.ally]);txt($('enemyScore'),this.scores[1-this.ally]);
     attributes.forEach(([,key],i)=>txt(this.statValues[i],key==='attack_speed'?h[key].toFixed(2):
       key==='crit'?Math.round(h.crit*100)+'%':Math.round(h[key])));
     $('recall').disabled=this.readOnly||!h.hp;
     $('recall').classList.toggle('channeling',h.recall_until>t);
     const points=!this.readOnly&&h.skill_points&&h.actions.learn.some(Boolean)?h.skill_points:0;
     $('skills').dataset.points=points?'技能升級  +'+points:'';
     $('status').classList.toggle('above-level',!!points);
     const buffs=[];
     for(let j=0;j<6;j++){
       const el=this.keys[j];
       const lvl=h.rank[j];
       el.el.classList.toggle('unlearned',j<4&&!lvl);
       el.plus.hidden=j>3||!points;
       if(j<4){
         const disabled=String(!h.actions.learn[j]);
         if(el.plus.getAttribute('aria-disabled')!==disabled)el.plus.setAttribute('aria-disabled',disabled);
         const cap=j===3?3:5;
         html(el.rank,'<span class="lit"></span>'.repeat(lvl)+'<span></span>'.repeat(Math.max(0,cap-lvl)));
         const recast=j===3&&h.recasts>0&&h.recast_until>t;
         txt(el.cost,recast?'':resourceCost(this.hero.kit[j].cost,lvl,h.stacks))
       }
       const ready=j<4?h.ready[j]:h[this.summoners[j-4].toLowerCase()+'_ready'];
       txt(el.cd,j<4&&h.actions.cast[j]?'':seconds(ready,t));
     }
     for(let j=0;j<7;j++){
       const item=j<6?h.items[j]:3340;
       const charges=j===6?`<span class=uses>${h.eye?'◆':h.wards}</span>`:'';
       const cd=j===6?h.ward_ready:h.item_ready[j];
       html(this.bag[j],(item?icon(item):'')+`<i>${j===6?'4':slots[j]}</i>${charges}<strong>${item?seconds(cd,t):''}</strong>`)
     }
     const self=this.bySeat[this.seat];
     if(self?.garen_q_active){
       buffs.push(self.windup?'Q 強化普攻':'Q 待命  '+(Math.max(0,h.stance-t)*tickMs/1000).toFixed(1)+' 秒')
     }
     if(h.recall_until>t)buffs.push('回城中  '+((h.recall_until-t)*tickMs/1000).toFixed(1)+' 秒');
     if(h.recasts>0)buffs.push('R  × '+h.recasts);
     if(h.charge_start!=null)buffs.push('蓄力  '+Math.round(100*Math.min(1,(t-h.charge_start)/Math.ceil(1250/tickMs)))+'%');
     if(h.stacks>0)buffs.push(({nasus:'虹吸打擊',kassadin:'虛空行走',veigar:'邪惡能量'}[this.hero.key]??'被動')+'  × '+h.stacks);
     if(this.hero.key==='amumu'&&f.areas.some(z=>z.kind===10+4*this.hero.index+1&&z.team===self?.team))buffs.push('絕望開啟');
     if(h.casting)buffs.push('施放中  '+h.casting);
     if(this.hero.key==='ashe'&&h.rank[0])buffs.push('專注  '+h.focus+' / 4');
     if(['ashe','vi'].includes(this.hero.key)&&h.rank[2])buffs.push('E  × '+h.e_charges);
     if(this.jungle)buffs.push('重擊  × '+h.smites+'　夥伴 '+h.treats+' / '+companionLimit);
     if(self)for(const [id,label] of [['blue','藍'],['red','紅'],['baron','巴龍'],['elder','遠古巨龍']])if(self.effects[id]>t)buffs.push(label+' '+Math.ceil((self.effects[id]-t)*tickMs/1000));
     txt($('status'),buffs.join('　 '));
     $('death').hidden=!(score.dead??(h.hp<=0));
     if(!$('death').hidden){
       const left=score.respawn_seconds??Math.ceil((h.respawn-t)*tickMs/1000);
       txt($('death'),left>0?'復活倒數　'+left:'已陣亡')
     }
     $('lock').classList.toggle('active',this.view.locked);
     for(const a of this.mates){
       const u=this.bySeat[a.seat],row=f.scoreboard?.[a.seat];
       const dead=row?.dead??(u?.hp===0);
       const ready=!dead&&!!(f.ally_ultimate_ready&(1<<a.seat));
       a.el.classList.toggle('ult-ready',ready);
       a.el.classList.toggle('dead',dead);
       const timer=dead&&row?.respawn_seconds?row.respawn_seconds+'s':'';
       a.el.title=this.lineup[a.seat].cn+' · '+(dead?'陣亡 '+timer:ready?'大絕已就緒':'大絕未就緒');
       a.el.style.setProperty('--health',!dead&&u?.max_hp?Math.round(100*u.hp/u.max_hp)+'%':'0%');
       a.el.style.setProperty('--resource',!dead&&u?.max_mana?Math.round(100*u.mana/u.max_mana)+'%':'0%');
       txt(a.el.querySelector('.ally-timer'),timer);
       txt(a.el.lastElementChild,row?.level||u?.level||'–');
     }
     const target=this.selected!==null?this.view.shown.get(this.selected):null;
     $('target').hidden=!target||target.hp<=0;
     if(target){
       const kind=target.champion?this.lineup[target.seat].cn:objectives[target.monster]||target.monster||({Melee:'近戰小兵',Caster:'遠程小兵',Siege:'砲車',Super:'超級士兵',Inhibitor:'兵營',Nexus:'主堡',Turret:'防禦塔',Ward:'守衛',Summon:'召喚物'})[target.kind];
       html($('target'),`<b>${kind}</b>　${target.level?'Lv. '+target.level:''}<small>${Math.ceil(target.hp)} / ${Math.ceil(target.max_hp)}　${target.vulnerable?'':'保護中'}</small>`)
     }
     if(!$('shop').hidden){
       const stamp=h.items.join(',')+'_'+Math.floor(h.gold)+'_'+h.actions.shop;
       if(stamp!==this.prevShop){this.refreshShop();this.prevShop=stamp}
     }
     if(!$('scoreboard').hidden)this.board();
   }

drawMap(){
     const c=this.mapCtx,f=this.f,v=this.view,n=this.mapCanvas.width;
     const q=x=>(x/14850+.5)*n;
     c.fillStyle='#041c22';c.fillRect(0,0,n,n);
     if(this.map.naturalWidth)c.drawImage(this.map,0,0,n,n);
     c.fillStyle='#03121e51';c.fillRect(0,0,n,n);
     for(let i=0;i<v.forts.length;i++){
       const a=RiftContent.geometry.forts[i];if(v.forts[i].hp<=0)continue;
       const x=q(a.pos.x),y=q(a.pos.y),s=a.role==='nexus'?12:6;
       c.fillStyle=a.team===this.view.team?'#47daf8':'#ff665f';
       c.fillRect(x-s,y-s,2*s,2*s);c.strokeStyle='#07111a';c.lineWidth=2;c.strokeRect(x-s,y-s,2*s,2*s);
     }
     for(const u of f.units){
       if(u.champion||!u.hp||['Inhibitor','Turret','Nexus'].includes(u.kind))continue;
       const x=q(u.pos.x),y=q(u.pos.y);c.fillStyle=u.team==='Neutral'?'#f1c887':u.team===this.view.team?'#56e3fa':'#ff7574';
       c.beginPath();c.arc(x,y,u.monster?6:u.kind==='Ward'?5:3,0,Math.PI*2);c.fill();
     }
     const units=f.units.filter(u=>u.champion&&u.hp>0);
     for(const u of units.sort((a,b)=>Number(a.seat===f.seat)-Number(b.seat===f.seat))){
       const x=q(u.pos.x),y=q(u.pos.y),r=f.seat===u.seat?19:16;
       c.save();c.beginPath();c.arc(x,y,r,0,Math.PI*2);c.fillStyle='#07141e';c.fill();
       c.strokeStyle=f.seat===u.seat?'#fff7bb':u.team===v.team?'#4bdaf4':'#ff6868';c.lineWidth=5;c.stroke();
       c.clip();const img=this.portraits[this.lineup[u.seat].index];if(img.naturalWidth)c.drawImage(img,x-r,y-r,2*r,2*r);c.restore()
     }
     const indicator=v.indicators?.minimap;
     if(indicator){
       const a=f.me.pos,r=indicator.range*n/14850,x=q(a.x),y=q(a.y);
       c.save();c.strokeStyle='#77ffff';c.lineWidth=2;c.beginPath();
       if(indicator.range<21000)c.arc(x,y,r,0,Math.PI*2);
       if(indicator.aiming){
         c.moveTo(x,y);c.lineTo(x+r*Math.cos(indicator.angle),y+r*Math.sin(indicator.angle))
       }
       c.stroke();c.restore()
     }
     // Fixed width in world units. Only height follows the camera footprint.
     const {camera,focus}=v,eye=camera.position;
     const distance=Math.hypot(eye.x-focus.x,eye.y,eye.z-focus.y);
     const span=2*distance*Math.tan(camera.fov*Math.PI/360)*n/14850;
     c.strokeStyle='#f2f7ecdc';c.lineWidth=2.5;
     const inset=c.lineWidth/2,limit=n-c.lineWidth;
     const width=3000*n/14850;
     const height=Math.min(limit,span*distance/eye.y);
     const origin=(center,size)=>Math.max(inset,Math.min(n-inset-size,q(center)-size/2));
     c.strokeRect(origin(focus.x,width),origin(focus.y,height),width,height);
   }
   mapPos(e){
     const r=$('mini').getBoundingClientRect(),u=x=>Math.max(-7425,Math.min(7425,(x-.5)*14850));
     return {x:u((e.clientX-r.left)/r.width),y:u((e.clientY-r.top)/r.height)}
   }
   board(){
     if(!this.f)return;
     const f=this.f,b=$('scoreboard'),seen=new Set(f.units.map(u=>u.seat));
     const order=boardOrder;
     if(b.hidden)$('tip').hidden=true;
     const row=i=>{
       const hero=this.lineup[i],role=i%5,team=i<5?0:1,mine=i===this.seat;
       const u=this.bySeat[i],tab=f.tab[i],visible=seen.has(i)||team===this.ally;
       // New frames already include the server-authorized last-known score.
       // Only older recordings use the previous visible score as a fallback.
       const h=f.scoreboard?.[i]??(mine?f.me:u?.score);
       const level=f.scoreboard?h?.level:mine?f.me.level:u?.level;
       const dead=f.scoreboard?h?.dead:mine?f.me.hp===0:seen.has(i)&&u?.hp===0;
       const wait=h?.respawn_seconds??(mine?Math.ceil((f.me.respawn-f.tick)*tickMs/1000):0);
       const known=visible||!!level||(!f.scoreboard&&!!tab?.champion);
       const kda=h?[h.kills,h.deaths,h.assists].join(' / '):'—';
       const switchText=(this.readOnly?'觀看':'接手')+' '+hero.cn;
       const button=mine?`<span class="sb-select" title="目前席位">${mark('watch')}</span>`:
         `<button type="button" class="sb-select" data-i="${i}" aria-label="${switchText}" title="${switchText}">${mark(this.readOnly?'watch':'switch')}</button>`;
       const summoners=spellsFor(i).map(s=>{
         const ready=mine?f.me[s.toLowerCase()+'_ready']:0;
         const cd=ready>f.tick?Math.ceil((ready-f.tick)*tickMs/1000):0;
         return `<span title="${spellNames[s]}">${icon('Summoner'+s)}${cd?'<small>'+cd+'</small>':''}</span>`
       }).join('');
       const items=Array.from({length:6},(_,slot)=>{
         const item=tab?.items[slot];
         return item?`<span data-gear="${item}">${icon(item)}</span>`:'<span></span>'
       }).join('');
       const ready=!!(f.ally_ultimate_ready&(1<<i));
       const ult=team===this.ally?`<i class="sb-ult ${ready?'ready':''}" title="${ready?'大絕已就緒':'大絕未就緒'}"></i>`:'';
       const status=dead?`<span class="respawn-count">${wait>0?wait+'s':'×'}</span>`:
         visible?'':'<span class="sb-fog" title="不在視野內">?</span>';
       return `<div class="scoreline side${team}${mine?' is-me':''}${dead?' is-dead':''}${known?'':' unseen'}" data-seat-id="${i}">
         ${button}<span class="sb-spells">${summoners}</span><span class="sb-role" title="${roles[role]}">${mark(RiftContent.seat_roles[role])}</span>
         <img class="board-icon" src="${hero.skin}" alt="${hero.cn}" draggable="false">
         <span class="sb-badges">${status}${ult}<b>${level||'–'}</b></span>
         <span class="sb-cs" title="${h?h.cs+' CS':'尚無補兵資訊'}">${h?.cs??'–'}</span>
         <span class="sb-kda" title="擊殺 / 死亡 / 助攻">${kda}</span>
         <div class="sb-kit"><b>${hero.cn}</b><span class="equipment">${items}<span class="sb-ward" title="偵查守衛">${known?icon(3340):''}${mine&&f.me.wards!=null?'<small>'+f.me.wards+'</small>':''}</span></span></div>
       </div>`
     };
     // Keep buttons and item hover targets stable across clock updates.
     if(!this.boardNodes){
       b.hidden=false;
       const markup=order.map(row);
       b.innerHTML='<div class="sb-top">'+scoreHeader(this,f)+'</div><div class="sb-rows">'+markup.join('')+'</div>';
       const nodes=[...b.querySelectorAll('.scoreline')];
       if(!nodes.length)return;
       nodes.forEach((el,n)=>el._row=markup[n]);
       this.boardNodes={header:b.firstElementChild,rows:nodes};
       b.onclick=e=>{
         const seat=e.target.closest('button[data-i]');
         if(!seat)return;
         b.hidden=true;$('tip').hidden=true;this.switch(+seat.dataset.i)
       };
       b.onmouseover=e=>{
         const cell=e.target.closest('[data-gear]');
         if(cell)showTip(cell,itemTip(cell.dataset.gear))
       };
       b.onmouseout=e=>{if(e.target.closest('[data-gear]'))$('tip').hidden=true}
     }else{
       b.hidden=false;
       const {header,rows}=this.boardNodes;
       html(header,scoreHeader(this,f));
       for(const [n,i]of order.entries()){
         const markup=row(i);
         if(rows[n]._row===markup)continue;
         if(rows[n].matches(':hover'))$('tip').hidden=true;
         rows[n].outerHTML=markup;
         rows[n]=b.lastElementChild.children[n];rows[n]._row=markup
       }
     }
   }
   shop(){
     if(this.readOnly)return;
     $('tip').hidden=true;$('shop').hidden=!$('shop').hidden;
     if(!$('shop').hidden)this.refreshShop()
   }
   refreshShop(){
     const h=this.f.me;
     txt($('funds'),'◈ '+Math.floor(h.gold));
     const filters=['全部','攻擊','魔法','防禦','移動','消耗品'];
     html($('filters'),filters.map((name,i)=>`<button class="${i===this.filter?'chosen':''}">${name}</button>`).join(''));
     Array.from($('filters').children).forEach((el,i)=>el.onclick=()=>{this.filter=i;this.refreshShop()});
     const text=$('search').value.trim().toLowerCase();
     const list=[...gear.values()].filter(v=>{
       if(!this.jungle&&v.stats.jungle)return false;
       const s=v.stats;
       if(![true,s.ad||s.crit||s.attack_speed,s.ap||s.mana||s.magic_pen||s.mana_regen,s.hp||s.mr||s.armor,s.ms||s.ms_percent,[2003,2055].includes(v.id)][this.filter])return false;
       return !text||[v.name,v.cn,String(v.id),statsText(v)].some(n=>n.toLowerCase().includes(text))
     });
     list.sort((a,b)=>a.cost-b.cost);
     const offer=v=>price(v.id,h.items.slice());
     // Preserve button nodes across selection and gold ticks for native dblclick.
     const line=v=>`<button data-id="${v.id}" aria-label="${v.cn}">${icon(v.id)}<span>${offer(v)}</span></button>`;
     html($('catalog'),list.map(line).join(''));
     const v=gear.get(this.chosen);
     html($('build'),icon(v.id)+`<h3>${v.cn}</h3><small>${v.name}</small><p>${statsText(v)}</p><small>${details[v.id]||''}</small><div id="recipe">${v.recipe.map(n=>line(gear.get(n))).join('')}</div><button id="buy" class="outline">購買　◈ ${offer(v)}</button>`);
     $('buy').disabled=offer(v)>h.gold||!h.actions.shop;
     const buy=id=>{
       clearTimeout(this.recipeClick);
       if(!this.f.me.actions.shop)return this.notify('請回到我方召喚平台購買');
       if(price(id,this.f.me.items.slice())>this.f.me.gold)return this.notify('InsufficientGold');
       this.send({Buy:id})
     };
     $('buy').onclick=()=>buy(this.chosen);
     for(const el of $('shop').querySelectorAll('[data-id]')){
       const id=+el.dataset.id;
       el.classList.toggle('chosen',id===this.chosen);
       el.classList.toggle('costly',offer(gear.get(id))>h.gold);
       const select=()=>{
         if(!el.isConnected||$('shop').hidden)return;
         this.chosen=id;this.refreshShop()
       };
       el.onclick=e=>{
         clearTimeout(this.recipeClick);
         // Opening a component replaces the recipe under the pointer.
         if(el.parentElement.id==='recipe'&&e.detail)this.recipeClick=setTimeout(select,400);
         else select()
       };
       el.ondblclick=()=>buy(id);
       el.oncontextmenu=e=>{e.preventDefault();buy(id)};
       tooltip(el,()=>itemTip(id))
     }
     html($('inventory'),h.items.map((id,j)=>`<button class="${this.sale===j?'chosen':''}" aria-label="裝備欄 ${j+1}">${id?icon(id):''}</button>`).join(''));
     Array.from($('inventory').children).forEach((el,j)=>{
       el.onclick=()=>{this.sale=j;this.refreshShop()};tooltip(el,()=>itemTip(h.items[j]))
     });
     const sold=gear.get(h.items[this.sale]);
     $('sell').disabled=!sold||!sold.sell||!h.actions.shop;
     txt($('sell'),sold?'出售　'+sold.sell:'出售');
     txt($('shopNote'),h.actions.shop?'左鍵雙擊或右鍵單擊道具即可購買':'回到我方召喚平台或死亡時才能交易')
   }
 }
 return {HUD,champions:champs,defaultLineup,gear,failed,clock,iconUrl:url};
})();
