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
 const roles=['下路','上路','打野','中路','輔助'];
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
 const itemTip=id=>{const v=gear.get(+id);return v?`<b>${v.cn}</b><small>${v.name}　·　${v.cost} 金</small>${statsText(v)}<span class="sub">${details[v.id]||''}</span>`:''};
 const abilityTip=(i,j,rank=1)=>{
   const a=champs[i].kit[j];let k=rank-1;
   const val=x=>x[Math.min(x.length-1,Math.max(0,k))];
   const cost=a.cost.mana??a.cost;
   const mana=a.cost.by_stack?a.cost.by_stack.cost_by_stack.join(' / '):
     a.cost.per_second?'每秒 '+a.cost.per_second:val(cost);
   return `<b>${champs[i].skills[j]}　[${'QWER'[j]}]</b><small>${a.target==='Passive'?'被動':val(a.cd)+' 秒　·　'+mana+' 魔力'+(a.stats.range?'　·　射程 '+val(a.stats.range):'')}</small>${desc[i]?.[j]??''}<span class="sub">${a.name}</span>`
 };
 function tooltip(el,get){
   el.onmouseenter=e=>{
     const tip=$('tip');const v=get();if(!v)return;
     tip.innerHTML=v;tip.hidden=false;
     const rect=el.getBoundingClientRect();
     tip.style.left=Math.min(innerWidth-315,Math.max(8,rect.x+rect.width*.5-150))+'px';
     tip.style.top=(rect.top>tip.offsetHeight+18?rect.top-tip.offsetHeight-10:rect.bottom+10)+'px';
   };
   el.onmouseleave=()=>{$('tip').hidden=true};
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
     $('gold').onclick=()=>this.shop();$('sell').onclick=()=>{if(this.sale>=0)this.send({Sell:this.sale})};
     $('search').oninput=()=>this.refreshShop();
     this.reset()
   }
   reset(){
     clearTimeout(this.recipeClick);
     this.seat=-1;this.f=null;this.selected=null;this.sale=-1;
     this.scores=[0,0];this.bySeat=Array(10).fill(null);this.prevShop='';
     this.feed=[];this.rows=[];this.lastTick=-1;this.lastTarget=null;
     $('notice').textContent='';$('status').textContent='';$('feed').replaceChildren();
     $('announcer').textContent='';$('tip').hidden=true;$('target').hidden=true;
     for(const id of ['shop','help','scoreboard','menu'])$(id).hidden=true
   }
   picker(pick){
     const tray=$('draftChoices');
     const lookup=new Map(champs.map(h=>[h.key,h]));
     $('lobby').classList.add('drafting');
     tray.hidden=false;
     document.querySelector('.selection-label b').textContent='先選席位，再挑英雄';
     for(const index of [1,2,3,0,4]){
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
       for(const slot of [1,2,3,0,4]){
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
     this.seat=i;this.ally=i<5?0:1;this.hero=this.lineup[i];this.jungle=i%5===2;
     this.summoners=this.jungle?['Smite','Flash']:['Flash','Heal'];
     $('portrait').firstElementChild.src=this.hero.skin;
     $('skills').replaceChildren();
     const icons=[...this.hero.icons,...this.summoners.map(k=>'Summoner'+k)];
     this.keys=icons.map((ico,j)=>{
       const el=document.createElement('button');const label='QWERDF'[j];
       el.className='ability'+(j>3?' summoner':'');el.setAttribute('aria-label',label);
       el.innerHTML=icon(ico)+`<i>${label}</i><strong></strong><div class="lvl"></div><div class="plus" hidden>+</div>`;
       const plus=el.querySelector('.plus');
       plus.onclick=e=>{e.stopPropagation();this.send({Learn:label})};
       el.onclick=e=>{if(j<4&&e.ctrlKey)this.send({Learn:label});else this.arm?.(label)};
       tooltip(el,()=>j<4?abilityTip(this.hero.index,j,this.f?.me.rank[j]||1):({Flash:'<b>閃現</b><br>朝游標瞬移，最遠 400。',Heal:'<b>治癒</b><br>治療自己和附近一名友軍。',Smite:'<b>重擊</b><br>指定野怪或小兵，對目標造成真實傷害。'})[this.summoners[j-4]]);
       $('skills').append(el);
       return {el,plus,cd:el.querySelector('strong'),rank:el.querySelector('.lvl')}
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
     for(let n=this.ally*5;n<this.ally*5+5;n++)if(n!==i){
       const el=document.createElement('button');el.title=this.lineup[n].cn;el.innerHTML=icon(this.lineup[n].key)+'<i></i><span></span>';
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
       this.feed.length=0;$('feed').replaceChildren();
       this.hideTitle=0;$('announcer').textContent=''
     }
     for(const u of f.units)if(u.seat!==null)this.bySeat[u.seat]=u;
     for(const e of f.events){
       if(e.kind==='Death'&&e.target?.slot<10){
         // Per-world score arrives on every frame. Never infer it from event gaps.
         if((f.tick-e.tick)*tickMs<834){
           const el=document.createElement('div');
           const killer=e.source?.slot<10?icon(this.lineup[e.source.slot].key):'';
           el.innerHTML=killer+' ⚔ '+icon(this.lineup[e.target.slot].key);
           $('feed').prepend(el);this.feed.push({el,until:e.tick*tickMs+5100})
         }
       }
       if((f.tick-e.tick)*tickMs>417)continue;
       if(e.kind==='Death'&&e.target?.slot>=10&&e.target.slot<40){
         const site=RiftContent.geometry.forts[e.target.slot-10];
         this.announce((site.team===this.view.team?'我方':'敵方')+(site.role==='inhibitor'?'兵營':'防禦塔')+'已被摧毀',e.tick)
       }
       if(e.kind==='Objective'){
         const name=objectives[RiftContent.jungle.monsters[e.value%100]?.kind]??'史詩野怪';
         this.announce((Math.floor(e.value/100)===this.ally?'我方':'敵方')+'擊殺'+name,e.tick)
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
     while(this.feed.length&&this.feed[0].until<=f.tick*tickMs)this.feed.shift().el.remove();
     // The map also follows free camera movement. DOM stats are discrete:
     // never defer a new sample or visibility change to a wall-clock timer.
     this.drawMap();
     if(this.selected!=null&&!this.view.shown.has(this.selected))this.selected=null;
     const tick=Math.floor(f.tick);
     if(!force&&this.lastTick===tick&&this.lastTarget===this.selected&&!f.events.length)return;
     this.lastTick=tick;this.lastTarget=this.selected;
     const h=f.me,t=f.tick;
     statbar('hp',h.hp,h.max_hp);statbar('mana',h.mana,h.max_mana);
     txt($('portrait').lastElementChild,h.level);
     txt($('clock'),clock(t));txt($('kda'),h.kills+' / '+h.deaths+' / '+h.assists);
     txt($('cs'),h.cs);txt($('gold'),'◈  '+Math.floor(h.gold)+'    P');
     txt($('ourScore'),this.scores[this.ally]);txt($('enemyScore'),this.scores[1-this.ally]);
     html($('attrs'),[['物攻',h.ad],['物防',h.armor],['魔攻',h.ap],['魔防',h.mr],['攻速',h.attack_speed.toFixed(2)],['跑速',h.ms]].map(([label,val])=>`<div>${label}<b>${typeof val==='number'?Math.round(val):val}</b></div>`).join(''));
     const buffs=[];
     for(let j=0;j<6;j++){
       const el=this.keys[j];
       const lvl=h.rank[j];
       el.el.classList.toggle('unlearned',j<4&&!lvl);
       el.plus.hidden=j>3||!h.actions.learn[j]||this.readOnly;
       if(j<4)html(el.rank,'<span></span>'.repeat(lvl));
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
     $('death').hidden=h.hp>0;
     if(!h.hp)txt($('death'),h.respawn>t?'復活倒數　'+Math.ceil((h.respawn-t)*tickMs/1000):'已陣亡');
     $('lock').classList.toggle('active',this.view.locked);
     for(const a of this.mates){
       const u=this.bySeat[a.seat];if(!u)continue;
       const ready=!!(f.ally_ultimate_ready&(1<<a.seat));
       a.el.classList.toggle('ult-ready',ready);
       a.el.title=this.lineup[a.seat].cn+(ready?' · 大絕已就緒':' · 大絕未就緒');
       a.el.children[1].style.width=Math.round(100*u.hp/u.max_hp)+'%';
       a.el.firstElementChild.style.filter=u.hp===0?'grayscale(1)':'';
       txt(a.el.lastElementChild,u.level);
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
     const f=this.f;const b=$('scoreboard');
     b.hidden=false;
     let s='';
     for(let team=0;team<2;team++){
       s+=`<h3 class="team${team}">${team===0?'藍隊':'紅隊'}　${this.scores[team]} 擊殺</h3>`;
       for(const idx of [1,2,3,0,4]){
         const i=idx+5*team,u=this.bySeat[i],isMe=i===this.seat;
         const h=isMe?f.me:u?.score||null;
         const shown=f.units.some(v=>v.seat===i);
         const items=f.tab[i].items.map(v=>v?icon(v):'').join('');
         s+=`<div class="scoreline ${isMe?'is-me':''}">${icon(this.lineup[i].key)}<b>${this.lineup[i].cn}　${u?.level||''}</b><span class="equipment">${items}</span><span>${h?([h.kills,h.deaths,h.assists].join(' / ')):shown?'視野內':'未顯示'}</span><small>${h?h.cs+' CS':roles[i%5]}</small>${isMe?'<small>目前席位</small>':'<button data-i="'+i+'">'+(this.readOnly?'觀看':'接手')+'</button>'}</div>`
       }
     }
     html(b,s);
     for(const el of b.querySelectorAll('[data-i]'))el.onclick=()=>{b.hidden=true;this.switch(+el.dataset.i)}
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
