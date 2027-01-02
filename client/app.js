'use strict';
(()=>{
 const $=id=>document.getElementById(id);
 const pointer={x:innerWidth/2,y:innerHeight/2,onWorld:false,inViewport:false};
 const query=new URLSearchParams(location.search),practiceOnly=!!globalThis.RiftRuntime?.practiceOnly;
 const live=!practiceOnly&&query.has('live');
 const instrumentation=query.has('measure');
 const start=performance.now();
 const fixedTeams=practiceOnly||live||query.get('teams')==='fixed'||(instrumentation&&['Barrage','Teamfight'].includes(query.get('scenario')));
 const customDraft=!fixedTeams&&query.get('teams')!=='paired'&&!!$('draftChoices');
 const lobbyHint=customDraft?'點兩側選位置　·　下方選英雄':'右鍵移動或攻擊　·　? 操作說明';
 const randomSeed=()=>crypto.getRandomValues(new Uint32Array(1))[0];
 const nextSeed=()=>query.has('seed')?Number(query.get('seed'))>>>0:randomSeed();
 let matchSeed,description;
 // Older local wrappers also load app.js and may omit the practice toolbar.
 const practicePanel=$('practiceTools');
 let practice=false,canPractice=false;
 let game=null,view,ui,worker,chosen=0,prepared=false,viewReady=false,playing=false,readOnly=false,paused=false,finished=false;
 let aim='',aimMode='',hoverSpell='',drag=null,miniDrag=false,held=false,timer=-1,latest=0,previous=null,entered=0;
 let fov=40,counter=0,stamp=performance.now(),fps=0,frames=0,baseTick=0,lastSample=0,tickHz=0;
 let last=performance.now(),lastMove=null,waiting=false;
 const frameMs=1000/60,paintTolerance=.2;
 let nextPaint=0;
 let socket;
 const stats={started:start,loaded:0,errors:[],frames:[],ticks:[],receipts:[],applied:[],inputs:[],lost:0,firstFrame:0,gameClock:null};
 const decode=s=>Uint8Array.fromBase64?Uint8Array.fromBase64(s):Uint8Array.from(atob(s),c=>c.charCodeAt(0));
 const clamp=n=>Math.min(7425,Math.max(-7425,n));
 const active=()=>playing&&!loading&&!paused&&!finished&&!readOnly&&game;
 // The battle screen is local to the client, including file:// launches.
 const loadingScreen=document.createElement('section');
 loadingScreen.id='matchLoading';loadingScreen.hidden=true;
 loadingScreen.setAttribute('aria-label','對戰準備');
 loadingScreen.innerHTML=`
   <div class="load-compass" aria-hidden="true"></div>
   <div class="load-content">
     <div class="load-heading"><span>召喚峽谷</span><i></i><span id="loadMode"></span></div>
     <div class="load-team blue-side"></div>
     <div class="load-status" role="status">
       <div class="load-rule"></div>
       <div class="load-vs">VS</div>
       <div class="load-rule"></div>
     </div>
     <div class="load-team red-side"></div>
     <div class="load-progress">
       <span id="loadMessage" aria-live="polite"></span><b id="loadPercent"></b>
       <progress id="matchProgress" max="100" value="0" aria-label="載入進度"></progress>
       <div class="load-options"><button id="loadRetry" class="accent" hidden>重試</button>
       <button id="loadBack" class="outline" hidden>返回選角</button></div>
     </div>
   </div>`;
 document.body.append(loadingScreen);
 let loading=false,firstPaint=false,requestStart=null;
 const paint=()=>new Promise(resolve=>requestAnimationFrame(resolve));
 function progress(fraction,label){
   const pct=Math.round(fraction*100);
   $('matchProgress').value=pct;$('loadPercent').textContent=pct+'%';
   $('loadMessage').textContent=label
 }
 function showLoading(){
   loading=true;firstPaint=false;entered=performance.now();
   $('lobby').inert=true;$('hud').inert=true;
   $('help').hidden=$('tip').hidden=true;
   $('loadMode').textContent=readOnly?(live?'即時觀戰':'對戰回放'):practice?'練習模式':'5 對 5';
   $('loadBack').hidden=$('loadRetry').hidden=true;
   const roles=RiftDraft.roles;
   for(const [team,row] of loadingScreen.querySelectorAll('.load-team').entries()){
     row.replaceChildren();
     for(const role of [0,1,2,3,4]){
       const i=team*5+role,h=ui.lineup[i],card=document.createElement('div');
       card.dataset.seat=i;
       if(!readOnly&&i===chosen)card.className='is-me';
       const portrait=new Image();portrait.src=h.skin;portrait.alt='';
       const name=document.createElement('b'),lane=document.createElement('small');
       name.textContent=h.cn;lane.textContent=roles[role];
       card.append(portrait,name,lane);row.append(card)
     }
   }
   progress(0,'確認雙方陣容');loadingScreen.hidden=false
 }
 function hideLoading(){
   stats.entryMs=performance.now()-entered;
   stats.controlsAt=performance.now();
   loading=false;loadingScreen.hidden=true;
   $('lobby').inert=$('hud').inert=false;
   $('loadRetry').onclick=$('loadBack').onclick=null;
   requestStart=null
 }
 async function prepareMatch(begin){
   requestStart=begin;
   showLoading();
   try{
     // Let the browser paint the lineup before decoding the roster. There
     // is no countdown and no simulation or input during this interval.
     await paint();await paint();
     await view.prepareBattle(ui.lineup,progress);
     await Promise.all(ui.lineup.map(h=>ui.portraits[h.index].decode().catch(()=>{})));
     stats.warmMs=performance.now()-entered;
     progress(1,live?'連接對局':'進入峽谷');
     await paint();
     playing=true;
     begin()
   }catch(e){
     playing=false;
     $('loadMessage').textContent='載入失敗 · '+e.message;
     $('loadRetry').hidden=false;
     $('loadRetry').onclick=()=>prepareMatch(requestStart);
     if(!live){
       $('loadBack').hidden=false;
       $('loadBack').onclick=()=>{hideLoading();returnLobby()}
     }
   }
 }
 // The local Worker already supports a paused start. Present Tick 0 behind
 // the cover before releasing it. Native play/watch are connected only after
 // preflight and always consume the host's own current state.
 async function firstFrame(){
   if(firstPaint||!loading)return;
   firstPaint=true;
   if(!live){
     await paint();await paint();
     if(!loading||finished)return;
     tell({op:'pause',value:false})
   }
 }

 const replayNotice=document.createElement('dialog');
 replayNotice.id='replayNotice';
 replayNotice.className='panel';
 replayNotice.setAttribute('aria-labelledby','replayTitle');
 replayNotice.setAttribute('aria-describedby','replayReason');
 replayNotice.innerHTML=`
   <h2 id="replayTitle">回放版本不相容</h2>
   <p id="replayReason"></p>
   <dl>
     <dt>回放版本</dt><dd id="recordedVersion"></dd>
     <dt>目前版本</dt><dd id="currentVersion"></dd>
   </dl>
   <form method="dialog"><button class="accent" autofocus>確定</button></form>`;
 document.body.append(replayNotice);

 function releaseLabel({r,a,b}){
   const valid=n=>Number.isSafeInteger(n)&&n>0;
   if(!valid(r))return '';
   const rules='R'+String(r).padStart(3,'0');
   return valid(a)&&valid(b)?rules+'.A'+String(a).padStart(3,'0')+'.B'+String(b).padStart(4,'0'):rules
 }
 // Fail before changing the draft or sending a start request. Use the running
 // worker's description, not a potentially newer manifest on disk.
 function replayProblem(t){
   const d=description;
   if(Number.isSafeInteger(t.r)&&t.r!==d.release.r)return '這份回放使用不同的遊戲規則。';
   if(t.version!==d.replay_version)return '目前只支援 V'+d.replay_version+' 回放格式。';
   if(t.r!==d.release.r)return '這份回放沒有記錄遊戲規則版本。';
   if(t.digest_version!==d.digest_version){
     const old=Number.isSafeInteger(t.digest_version)?'v'+t.digest_version:'未記錄';
     return '回放摘要版本不符（'+old+'），目前支援 v'+d.digest_version+'。'
   }
   const fp=t.rules_fingerprint;
   if(!Array.isArray(fp)||fp.length!==d.rules_fingerprint.length||
      fp.some((v,i)=>v!==d.rules_fingerprint[i]))return '遊戲規則的指紋不符，無法重現這場對局。';
 }
 function showReplayNotice(tape,reason){
   const format=Number.isSafeInteger(tape.version)?'格式 V'+tape.version+'（未記錄遊戲版本）':'未記錄';
   $('recordedVersion').textContent=releaseLabel(tape)||format;
   $('currentVersion').textContent=releaseLabel(description.release);
   $('replayReason').textContent=reason;
   replayNotice.showModal()
 }
 function error(e){
   if(loading)hideLoading();
   console.error(e);const text=e.message||String(e);
   stats.errors.push(text);$('error').hidden=false;$('error').querySelector('p').textContent=text
 }
 function tell(msg){
   if(live){if(socket?.readyState===1)socket.send(JSON.stringify(msg));return}
   worker.postMessage(msg)
 }
 function action(kind){
   if(!active())return;
   const input=performance.timeOrigin+performance.now();
   if(instrumentation)stats.inputs.push({input,kind,tick:game.tick});
   tell({op:'action',kind,input})
 }
 function frame(f,m){
   if(!playing)return;
   globalThis.renderTeamPlan?.(m.plan??null);
   const now=performance.now();paused=m.paused??paused;
   const first=m.initial||!game||f.route.match_id!==game.route.match_id||f.route.generation!==game.route.generation||f.seat!==game.seat||f.tick<game.tick;
   if(first||paused||m.ended||!f.me.hp){
     hoverSpell='';if(view.aim)setAim('')
   }else if(aimMode==='charge'&&game?.me.charge_start!=null&&f.me.charge_start==null){
     setAim('')
   }
   game=f;
   if(first){
     // Present the paused opening snapshot before the loading cover lifts.
     if(loading)nextPaint=0;
     counter=0;stamp=now;$('perf').textContent='';latest=f.tick;lastSample=now;baseTick=f.tick;view.sceneReset();
     ui.reset();ui.readOnly=readOnly;ui.bind(f.seat);LocalSound.reset();
     if(!stats.firstFrame)stats.firstFrame=now-entered
   }
   if(instrumentation){
     for(const e of f.events)if(e.seq!==null&&e.source?.slot===f.seat)stats.applied.push([e.seq,e.tick,e.kind,now]);
     stats.lost+=f.dropped||0;
     stats.ticks.push([now,f.tick,m.sent?performance.timeOrigin+now-m.sent:0,f.units.length,f.projectiles.length])
   }
   view.frameIn(f,now,first);
   if(m.ended)finished=true;
   $('hud').hidden=false;$('lobby').hidden=true;
   if(practice){
     $('practiceLevel').disabled=f.me.level>=18;
     $('practiceLevel').firstElementChild.textContent=f.me.level>=18?'已滿級':'升一級';
   }
   if(first&&f.tick===0&&!readOnly)ui.notify(practice?'其他英雄待命　·　Tab 接手英雄　·　練習不錄回放':'Ctrl + Q / W / E 升級技能　·　P 商店',3300);
   if(loading){
     if(live||m.ended||firstPaint&&!paused)hideLoading();
     else if(first)firstFrame()
   }
   if(m.paused&&!loading){$('menu').hidden=false;$('menuTitle').textContent='已暫停'}
   else if(!finished)$('menu').hidden=true;
   if(now-lastSample>1300&&!paused){
     tickHz=(f.tick-baseTick)*1000/(now-lastSample);baseTick=f.tick;lastSample=now
   }
 }
 function switchSeat(i){
   if(loading||!playing||!Number.isInteger(i)||i<0||i>9)return;
   chosen=i;tell({op:'seat',seat:i,take:!readOnly});
 }
 function event(m){
   if(m.type==='frame'){frame(m.frame,m);return}
   if(m.type==='practice'&&playing&&practice&&m.seat===game?.seat){
     if(m.error){
       ui.notify(({Dead:'需等英雄復活',Unavailable:'已達最高等級',Disabled:'動作結束後再試',InvalidPoint:'請選擇地圖內的位置'})[m.error]||'練習操作失敗');
     }else if(m.action==='Gold')ui.notify('＋1,000 金幣',900);
     else if(m.action==='LevelUp')ui.notify('已升至 '+m.level+' 級',900);
     else if(m.action.Teleport){
       view.focus=m.pos;view.locked=true;lastMove=null;marker(m.pos);
     }
     return
   }
   if(m.type==='fault'){error(new Error(m.error+' '+(m.stack||'')));return}
   if(m.type==='clock'){stats.gameClock=m;return}
   if(m.type==='receipt'){
     if(m.error)ui.notify(m.error);
     if(instrumentation)stats.receipts.push({...m,returned:performance.timeOrigin+performance.now()});return
   }
   if(m.type==='tape'){
     const a=document.createElement('a');a.download='rift-'+m.tape.seed+'-'+m.tape.until+'.rift';
     a.href=URL.createObjectURL(new Blob([JSON.stringify(m.tape)],{type:'application/json'}));
     a.click();setTimeout(()=>URL.revokeObjectURL(a.href),10000);return
   }
   if(m.type==='end'){
     finished=true;paused=true;$('menu').hidden=false;
     $('continue').hidden=true;
     $('menuTitle').textContent=m.winner?(m.winner===(game.seat<5?'Blue':'Red')?'勝利':'敗北'):(m.verified===null?'時間到':'回放結束');
     $('result').textContent=RiftHUD.clock(m.tick)+(m.verified===null?'':m.verified?'　回放驗證通過':'　回放狀態不一致');
     stats.final=m;return
   }
   if(m.type==='hash')stats.hash=m;
 }
 function prepareWorker(){
   return new Promise((resolve,reject)=>{
     const src=URL.createObjectURL(new Blob([RiftRuntime.worker],{type:'text/javascript'}));
     worker=new Worker(src);
     worker.onmessage=({data:m})=>{
       if(m.type==='ready'){URL.revokeObjectURL(src);description=m.description;canPractice=!!practicePanel&&!!m.practice;stats.rules=description.rules;resolve();return}
       if(m.type==='fault')reject(Error(m.error));
       event(m)
     };
     worker.onerror=e=>{const ex=new Error('對局核心載入失敗　'+e.message);reject(ex);error(ex)};
     const wasm=decode(RiftRuntime.wasm);
     worker.postMessage({op:'init',data:playerConfig(),wasm},[wasm.buffer]);
   })
 }
 function lineupFor(seed,seat,key,previous=[]){
   const roster=RiftDraft.deal(seed,seat,key,previous.map(h=>h.key));
   return roster.map(k=>RiftHUD.champions.find(h=>h.key===k))
 }
 function draft(seed,reroll=false){
   const hero=ui.lineup[chosen];
   const previous=ui.lineup;
   const preferred=customDraft&&matchSeed!==undefined&&RiftDraft.pools[chosen%5].includes(hero.key)
     ?hero.key:undefined;
   do{
     matchSeed=seed;
     ui.lineup=customDraft?lineupFor(seed,chosen,preferred):
       fixedTeams?RiftHUD.defaultLineup.slice():pairedRoster(seed).map(i=>RiftHUD.defaultLineup[i]);
     if(!reroll||fixedTeams||ui.lineup.some((h,i)=>h!==previous[i]))break;
     seed=randomSeed();
   }while(true);
   // Retain a selected preview even if the user inspects every other
   // member of the same draft. Pinning a key does not load its model.
   view.pinned=new Set(RiftModels.rosterKeys(ui.lineup));
   const sameHero=ui.lineup.indexOf(hero);
   if(!customDraft&&sameHero>=0)chosen=sameHero;
 }
 function lobby(seed,reroll=false){
   draft(seed,reroll);
   ui.lobby(choose);
   choose(chosen)
 }
 function choose(i,pick){
   if(loading||playing||!Number.isInteger(i)||i<0||i>=10)return;
   if(customDraft){
     const key=pick??ui.lineup[i].key;
     if(!RiftDraft.pools[i%5].includes(key))return;
     const next=lineupFor(matchSeed,i,key,ui.lineup);
     if(next.some((h,j)=>h!==ui.lineup[j])){
       ui.lineup=next;
       ui.lobby(choose);
       view.pinned=new Set(RiftModels.rosterKeys(next))
     }
     ui.pickState(i);
   }
   chosen=i;
   ui.choose(i);
   if(viewReady)view.showHero(ui.lineup[i].index).catch(e=>{$('loadState').textContent=e.message})
 }
 function startMatch(tape=null,seed=matchSeed,practiceRequested=false){
   if(practiceOnly&&(tape||!canPractice))return;
   if(!prepared||loading||live||replayNotice.open)return;
   if(tape){
     const reason=replayProblem(tape);
     if(reason)return showReplayNotice(tape,reason);
     const roster=tape.roster?.map(key=>RiftHUD.champions.find(h=>h.key===key.toLowerCase()))??RiftHUD.defaultLineup.slice();
     if(roster.length!==10||roster.some(h=>!h))throw Error('回放陣容無效');
     const seat=roster.indexOf(ui.lineup[chosen]);
     if(seat>=0)chosen=seat;
     ui.lineup=roster;
   }else if(seed!==matchSeed)draft(seed);
   if(playing)tell({op:'stop'});
   practice=canPractice&&!tape&&(practiceRequested===true||practiceOnly);
   if(practicePanel)practicePanel.hidden=!practice;
   $('saveTape').hidden=practice;
   ui.reset();LocalSound.reset();view.motion.speed=1;
   view.motion.buffer=tape?RiftMotion.replayBuffer(1):RiftMotion.playBuffer;
   game=null;playing=false;finished=false;paused=false;readOnly=!!tape;hoverSpell='';held=false;setAim('');lastMove=null;
   stats.frames.length=stats.inputs.length=stats.ticks.length=stats.receipts.length=stats.applied.length=0;stats.lost=0;stats.firstFrame=0;stats.final=null;
   $('result').textContent='';$('continue').hidden=false;
   $('playback').hidden=!tape;$('toggleSpeed').textContent='1×';
   $('menu').hidden=true;
   $('enter').disabled=true;
   $('loadState').textContent='正在建立對局';
   const message={op:'start',seed,seat:chosen,lineup:ui.lineup.map(h=>h.index),tape,paused:true,practice,
     scenario:instrumentation?query.get('scenario'):null};
   return prepareMatch(()=>tell(message));
 }
 function returnLobby(){
    if(live||loading)return;
    playing=false;game=null;paused=false;finished=false;
    practice=false;if(practicePanel)practicePanel.hidden=true;setAim('');
    tell({op:'stop'});LocalSound.reset();ui.reset();view.sceneReset();$('hud').hidden=true;
    $('lobby').hidden=false;$('enter').disabled=false;
    $('loadState').textContent=lobbyHint;lobby(nextSeed())
 }
 function pause(value){
   if(loading||!playing||finished)return;
   tell({op:'pause',value});
 }
 function cursor(e){
   pointer.x=e.clientX;pointer.y=e.clientY;
   // Picking belongs to the canvas. Edge scrolling uses the entire viewport,
   // including the HUD, minimap and its border.
   pointer.onWorld=e.target===view.world;
   pointer.inViewport=e.pointerType!=='touch'&&pointer.x>=0&&pointer.x<innerWidth&&pointer.y>=0&&pointer.y<innerHeight;
 }
 function leaveViewport(){pointer.onWorld=false;pointer.inViewport=false}
 function locationAtPointer(){
   const r=$('mini').getBoundingClientRect();
   return pointer.x>r.left&&pointer.y>r.top&&pointer.x<r.right&&pointer.y<r.bottom?
     ui.mapPos({clientX:pointer.x,clientY:pointer.y}):view.ground(pointer.x,pointer.y)
 }
 function marker(point,attack=false){view.marker(point,attack)}
 function practiceTool(action){
   if(!practice||!active())return;
   if(action==='Teleport'){
     setAim(aim==='T'?'':'T');
     if(aim==='T')ui.notify('左鍵點擊場地或小地圖瞬移　·　右鍵取消',2500);
   }else tell({op:'practice',seat:game.seat,action})
 }
 function spellTarget(skill,p){
   const kind=skill.target,kinds=skill.target_kinds??[];
   return view.hit(pointer.x,pointer.y,kind==='Ally'?'ally':kind==='Enemy'?'enemy':'any',kinds)
     ?? (kind==='Ally'?view.forgivenAlly(p,kinds,skill.stats?.forgiveness_radius?.[0]):null)
 }
 function issue(label){
   if(!active())return;
   const p=locationAtPointer(),n='QWER'.indexOf(label);
   if(label==='T'){practiceTool({Teleport:p});return}
   if(n>=0){
     const skill=ui.hero.kit[n];const kind=skill.target;
     if(kind==='Passive'){ui.notify('這是被動技能');return}
     if(!game.me.rank[n]){ui.notify('Unlearned');return}
     let target=null;
     if(kind==='Enemy'||kind==='Ally'||kind==='Any'){
       const kinds=skill.target_kinds??[];
       const u=spellTarget(skill,p);
       if(!u&&(kind!=='Ally'||!kinds.includes('Hero'))){ui.notify('InvalidTarget');return}
       target=u?u.id:game.me.id;
     }
     action({Cast:{slot:label,point:p,target}});return
   }
   if(label==='A'){action({AttackMove:p});marker(p,true);return}
   if(label==='4'){action({Ward:p});return}
   const number='123567'.indexOf(label);
   if(number>=0){action({UseItem:{slot:number,point:p}});return}
   if(label==='D'||label==='F'){
     const what=ui.summoners[label==='D'?0:1];
     if(what==='Smite'){
        const target=view.hit(pointer.x,pointer.y,'enemy');if(target)action({Smite:target.id});else ui.notify('InvalidTarget')
     }else action({[what]:p})
   }
 }
 function setAim(label,mode='click'){
    if(aim)ui.keys?.['QWER'.indexOf(aim)]?.el.classList.remove('aiming');
    aim=label;aimMode=label?mode:'';
    if(label){
      held=false;
      ui.keys?.['QWER'.indexOf(label)]?.el.classList.add('aiming')
    }
    view.world.classList.toggle('attack',!!label);
    if(practicePanel)$('practiceTeleport').setAttribute('aria-pressed',String(aim==='T'));
    view.aim=aim||hoverSpell?previewAim:null
 }
 function confirmAim(){
   if(aimMode==='click'||aimMode==='shift'){issue(aim);setAim('')}
 }
 function previewAim(v){
   const m=v.frame?.me;
   if(!m||!active()||!$('shop').hidden||!$('help').hidden||!$('scoreboard').hidden)return;
   const a=m.pos,b=locationAtPointer(),label=aim||hoverSpell,index='QWER'.indexOf(label);
   if(aim==='T'){v.ring(b,65,'#63e4f4cc',2,'#31dded40');return}
   if(index===-1){
     const ability=ui.summoners[aim==='D'?0:1]?.toLowerCase();
     const radius=aim==='A'?m.range:aim==='4'?RiftContent.jungle.ward_range:RiftContent.jungle[ability+'_range'];
     if(radius)v.ring(a,radius,'#63e4f4cc',1.4,'#24bac415');
     return
   }
   const skill=ui.hero.kit[index],key=ui.hero.key+'.'+label;
   const target=aim&&['Enemy','Ally','Any'].includes(skill.target)?spellTarget(skill,b):null;
   v.indicators.preview(key,skill,m.rank[index]||1,a,b,target,!!aim,aimMode==='charge')
 }
 function order(e,repeat=false){
   if(!active())return;
   cursor(e);
   // Vi can move while charging. Keep the keyup release armed and avoid
   // issuing a blocked basic attack when the movement click hits an enemy.
   const charging=aimMode==='charge';
   if(!charging)setAim('');
   const unit=charging?null:view.hit(pointer.x,pointer.y,'enemy');
   if(unit&&!repeat){
      action({Attack:unit.id});marker(unit.pos,true);ui.selected=RiftView.entityKey(unit.id);held=false;return
   }
   const p=view.ground(pointer.x,pointer.y);
   if(!repeat||!lastMove||Math.hypot(p.x-lastMove.x,p.y-lastMove.y)>80){
     action({Move:p});marker(p);lastMove=p
   }
 }

function inputs(){
   $('skills').addEventListener('pointerover',e=>{
     const key=e.target.closest('.ability')?.getAttribute('aria-label');
     hoverSpell=key&&'QWER'.includes(key)&&active()?key:'';
     view.aim=aim||hoverSpell?previewAim:null
   });
   $('skills').addEventListener('pointerleave',()=>{
     hoverSpell='';if(!aim)view.aim=null
   });
   document.addEventListener('pointerdown',e=>{
     if(e.button===2&&aimMode!=='charge'&&aim&&'QWER'.includes(aim)){
       e.preventDefault();e.stopPropagation();hoverSpell='';setAim('')
     }
   },true);
   window.addEventListener('resize',()=>view.resize());
   view.world.addEventListener('pointerenter',cursor);
   view.world.addEventListener('pointerleave',()=>{pointer.onWorld=false});
   document.documentElement.addEventListener('pointerleave',leaveViewport);
   window.addEventListener('pointercancel',()=>{drag=null;held=miniDrag=false;hoverSpell='';leaveViewport();setAim('')});
   document.addEventListener('contextmenu',e=>e.preventDefault());
   // During play, keyboard input belongs to the game or the shop search.
   // Delegation also covers buttons rebuilt on seat and inventory changes.
   document.addEventListener('focusin',e=>{
     if(playing&&e.target instanceof HTMLButtonElement)e.target.blur()
   });
   window.addEventListener('pointermove',e=>{
     cursor(e);
     if(miniDrag&&playing){view.locked=false;view.focus=ui.mapPos(e);return}
     if(!playing||paused)return;
     if(drag){
        const a=view.ground(drag.x,drag.y),b=view.ground(e.clientX,e.clientY);
        view.locked=false;
        view.focus={x:clamp(view.focus.x+a.x-b.x),y:clamp(view.focus.y+a.y-b.y)};
        drag={x:e.clientX,y:e.clientY}
     }else if(held&&performance.now()-timer>85&&e.target===view.world){
        order(e,true);timer=performance.now()
     }
   });
   window.addEventListener('pointerup',e=>{if(e.button===2)held=false;if(e.button===1)drag=null;if(!e.button)miniDrag=false});
   const closeBoard=()=>{
     if(!$('scoreboard').hidden){$('scoreboard').hidden=true;$('tip').hidden=true}
   };
   window.addEventListener('blur',()=>{drag=null;held=false;miniDrag=false;hoverSpell='';leaveViewport();setAim('');closeBoard()});
   view.world.onpointerdown=e=>{
     e.preventDefault();cursor(e);
     if(!playing||paused||!game)return;
     if(e.button===1){drag={x:e.clientX,y:e.clientY};view.locked=false;return}
     if(e.button===2){
       if(aim&&aimMode!=='charge'){setAim('');return}
       held=true;timer=performance.now();order(e);return
     }
     if(e.button===0){
       if(aim){confirmAim();return}
       ui.selected=RiftView.entityKey(view.hit(e.clientX,e.clientY)?.id)??null
     }
   };
   $('mini').onpointerdown=e=>{
     e.preventDefault();cursor(e);const p=ui.mapPos(e);
     if(aim==='T'&&e.button===2){setAim('');return}
     if(e.button===2&&!readOnly){action({Move:p});marker(p)}
     else if(!e.button&&aim)confirmAim()
     else if(!e.button){view.locked=false;view.focus=p;miniDrag=true}
   };
   $('audio').onclick=()=>LocalSound.toggle($('audio'));
   $('pickDebug').onclick=()=>{
     view.pickDebug=!view.pickDebug;
     $('pickDebug').setAttribute('aria-pressed',String(view.pickDebug));
     $('pickLegend').hidden=!view.pickDebug
   };
   $('lock').onclick=()=>{view.locked=!view.locked};
   $('pauseBtn').onclick=$('options').onclick=()=>pause();
   $('continue').onclick=()=>pause(false);
   $('openTape').disabled=true;
   $('openTape').onclick=()=>$('file').click();
   $('file').onchange=async e=>{
      const file=e.target.files[0];if(!file)return;
      try{
        if(file.size>48*1024*1024)throw Error('回放檔案太大');
        const tape=JSON.parse(await file.text());
        if(!tape||typeof tape!=='object'||Array.isArray(tape))throw Error('回放檔案格式無效');
        if(!playing)startMatch(tape)
      }catch(err){error(err)}
      finally{e.target.value=''}
   };
   $('toggleSpeed').onclick=()=>{
      const speeds=[1,2,4,8,16,.5];const i=speeds.indexOf(parseFloat($('toggleSpeed').textContent));
      const speed=speeds[(i+1)%speeds.length];view.motion.setSpeed(speed,performance.now(),RiftMotion.replayBuffer(speed));$('toggleSpeed').textContent=speed+'×';tell({op:'speed',value:speed})
   };
   $('restart').onclick=()=>{if(practice)startMatch(null,matchSeed,true);else{draft(nextSeed());startMatch()}};
   $('shuffle').hidden=fixedTeams;
   $('shuffle').onclick=()=>lobby(randomSeed(),true);
   $('roster').onclick=returnLobby;
   $('saveTape').onclick=()=>tell({op:'tape'});
   function enterBattle(training){
     if(!live&&navigator.userActivation?.isActive)LocalSound.enter($('audio'));
     startMatch(null,matchSeed,training)
   }
   $('enter').onclick=()=>enterBattle(false);
   if(practicePanel){
     $('practiceStart').onclick=()=>enterBattle(true);
     $('practiceGold').onclick=()=>practiceTool('Gold');
     $('practiceLevel').onclick=()=>practiceTool('LevelUp');
     $('practiceTeleport').onclick=()=>practiceTool('Teleport');
     $('practiceToggle').onclick=()=>{
       const actions=$('practiceActions');
       actions.hidden=!actions.hidden;
       $('practiceToggle').setAttribute('aria-expanded',String(!actions.hidden));
     };
   }
   document.querySelectorAll('[data-close]').forEach(btn=>btn.onclick=()=>{$(btn.dataset.close).hidden=true;$('tip').hidden=true});
   document.querySelectorAll('.helpBtn').forEach(el=>el.onclick=()=>{$('help').hidden=!$('help').hidden});
   document.querySelectorAll('.fullBtn').forEach(el=>el.onclick=()=>{
     if(document.fullscreenElement)document.exitFullscreen();else document.documentElement.requestFullscreen()
   });
   document.addEventListener('keydown',e=>{
     if(replayNotice.open||loading)return;
     if(e.key==='Escape'){
       for(const id of ['help','scoreboard','shop'])if(!$(id).hidden){$(id).hidden=true;$('tip').hidden=true;$('search').blur();return}
       if(aim){setAim('');return}
       if(playing)pause();return
     }
     if(!playing){
       if(e.key==='Enter'&&!e.repeat&&prepared&&$('help').hidden&&!e.target.closest('button,a'))$('enter').click();
       return
     }
     if(e.key==='Tab'){
       e.preventDefault();if(!e.repeat&&$('menu').hidden&&$('help').hidden)ui.board();
       return
     }
     if(e.target===$('search')||e.altKey||e.metaKey)return;
     // Consume repeats too. Otherwise Chrome activates the focused HUD
     // button on Space release, even after a click on the level-up plus.
     if(e.code==='Space'&&game&&!paused&&$('help').hidden&&$('shop').hidden){
       e.preventDefault();
       if(!e.repeat){view.locked=true}
       return
     }
     if(e.repeat)return;
     if(e.code==='KeyV'&&!e.ctrlKey&&!e.shiftKey&&$('help').hidden&&$('shop').hidden){
       e.preventDefault();$('pickDebug').click();return
     }
     const label=e.code.startsWith('Digit')?e.code[5]:e.code.replace(/^Key/,'');
     if(!paused&&label==='P'){e.preventDefault();setAim('');ui.shop();return}
     if(!game||paused||!$('help').hidden||!$('shop').hidden)return;
     if(label==='Y'){view.locked=!view.locked;return}
     if(!active())return;
     if(practice&&!e.ctrlKey&&!e.shiftKey&&['L','G','T'].includes(label)){
       e.preventDefault();
       practiceTool(({L:'LevelUp',G:'Gold',T:'Teleport'})[label]);return
     }
     if('QWER'.split('').includes(label)){
       e.preventDefault();
       if(e.ctrlKey){action({Learn:label});return}
       if(e.shiftKey){setAim(label,'shift');return}
       const n='QWER'.indexOf(label),skill=ui.hero.kit[n];
       if(!game.me.hp)return;
       if(!game.me.rank[n]||skill.target==='Passive'){issue(label);return}
       if(skill.charge){
         if(game.me.charge_start==null){
           if(!game.me.actions.cast[n]){issue(label);return}
           issue(label)
         }
         setAim(label,'charge')
       }else setAim(label,'release');
       return
     }
     if(e.ctrlKey)return;
     if(label==='A'){setAim('A');return}
     if(label==='B')action('Recall');
     else if(label==='S'||label==='H')action('Stop');
     else if('1234567DF'.split('').includes(label))issue(label)
   });
   document.addEventListener('keyup',e=>{
      if(e.key==='Tab')closeBoard();
      if(aim&&e.code==='Key'+aim&&(aimMode==='release'||aimMode==='charge')){
        const slot=aim;
        setAim('');
        if(active()&&game.me.hp>0&&$('help').hidden&&$('shop').hidden&&$('scoreboard').hidden)issue(slot)
      }
      if(e.key==='Shift'&&aimMode==='shift')setAim('')
   });
 }
 function animate(now){
    // Keep the 60 Hz deadline across fractional refresh ratios (e.g. 144 Hz).
    // Allow for rAF timestamp rounding, and discard missed slots after a stall.
    if(now+paintTolerance<nextPaint){requestAnimationFrame(animate);return}
    nextPaint=(now+paintTolerance-nextPaint>=frameMs?now:nextPaint)+frameMs;
    const dt=Math.max(0,Math.min(.09,(now-last)*.001));last=now;
    if(playing&&game){
      if(!view.locked&&pointer.inViewport&&!drag&&!miniDrag&&!paused){
         const edge=7;
         const dx=pointer.x>=innerWidth-edge?1:pointer.x<edge?-1:0;
         const dy=pointer.y>=innerHeight-edge?1:pointer.y<edge?-1:0;
         view.focus.x=clamp(view.focus.x+dx*dt*1900);view.focus.y=clamp(view.focus.y+dy*dt*1900)
      }
      const canOrder=!!(active()&&game.me.hp>0&&!aim&&!drag&&!miniDrag);
      // Inputs use game immediately. The HUD and sound receive only this
      // paint's state and the events that crossed the presentation clock.
      const slice=view.render(now,dt,pointer,canOrder,paused,finished);
      if(slice){
        const f=slice.frame;
        if(slice.reset)LocalSound.reset();
        ui.frame(f,slice.reset);
        ui.draw(now,finished||slice.reset);
        LocalSound.frame(f,view.focus,paused,view.motion.speed,view.arenaFX?.cues)
      }
      if(instrumentation){const r=view.renderer.info.render;stats.frames.push([now,performance.now(),game.tick,r.calls,r.triangles,view.actors.size,view.focus.x,view.focus.y])}
      if(!counter)stamp=now;
      if(!readOnly&&now-stamp>=1000-paintTolerance){
        fps=Math.round(counter*1000/(now-stamp));counter=0;stamp=now;
        $('perf').textContent=fps+' FPS'+(tickHz>0?'　'+Math.round(tickHz)+' Tick/s':'');
      }
      counter++
    }else if(viewReady&&!loading)view.lobby(now,dt);
    requestAnimationFrame(animate)
 }
 async function loadIndicators(){
    await Promise.all(['assets/indicators','indicators'].map(name=>new Promise((ok,fail)=>{
      const script=document.createElement('script');
      script.src='./client/'+name+'.js';
      script.onload=()=>{script.remove();ok()};
      script.onerror=()=>{script.remove();fail(Error('無法載入 '+name))};
      document.head.append(script)
    })));
    view.indicators=new RiftIndicators(view);
    await view.indicators.load()
 }
 async function boot(){
    if(practiceOnly)chosen=RiftRuntime.startSeat;
    view=new RiftView();ui=new RiftHUD.HUD(view,action,switchSeat);ui.arm=setAim;
    if(customDraft){
      ui.picker(key=>choose(chosen,key));
      view.drafting=true;
    }
    lobby(nextSeed());inputs();
    const show=(k)=>{
       $('progress').style.width=Math.round(100*k)+'%';
       $('loadState').textContent=(k<.9?'正在載入地形與模型':'正在準備畫面')+'　'+Math.round(k*100)+'%'
    };
    const kernel=live?Promise.resolve():prepareWorker();
    // Prime the HUD's first paint behind the opaque loading screen. Keep
    // controls inaccessible, and always restore them even if assets fail.
    const hud=$('hud');
    try{
      hud.inert=true;hud.style.zIndex='-1';
      // Include the practice controls so their first paint cannot stall departure.
      if(practicePanel&&!live)practicePanel.hidden=false;
      ui.bind(chosen);hud.hidden=false;
      await Promise.all([kernel,LocalSound.prepare(),loadIndicators(),view.load(show,ui.lineup[chosen].key+'-base')])
    }finally{
      if(practicePanel)practicePanel.hidden=true;
      hud.hidden=true;hud.inert=false;hud.style.zIndex=''
    }
    prepared=true;viewReady=true;stats.loaded=performance.now()-start;
    $('openTape').disabled=live||practiceOnly;
    if(practicePanel)$('practiceStart').disabled=live||!canPractice;
    $('lobby').classList.add('ready');$('enter').disabled=false;
    $('loadState').textContent=lobbyHint;
    if(!live)await view.showHero(ui.lineup[chosen].index);
    last=performance.now();requestAnimationFrame(animate);
    if(live){
       $('lobby').hidden=true;readOnly=query.get('live')==='watch';ui.readOnly=readOnly;
       if(!readOnly)chosen=Number(query.get('seat'))||0;
       $('roster').hidden=$('restart').hidden=$('saveTape').hidden=true;
       if(typeof globalThis.connectRift!=='function')throw Error('請由本機主機開啟觀戰模式');
       if(readOnly){view.motion.buffer=8;view.motion.speed=Number(query.get('rate'))||1}
       await prepareMatch(()=>{socket=globalThis.connectRift({event,error,query})});
    }
 }
 if(instrumentation)globalThis.RiftTest={
    stats,get view(){return view},get ui(){return ui},get ready(){return prepared},get frame(){return game},
    get loading(){return loading},get paused(){return paused},get playing(){return playing},start:startMatch,choose,switchSeat,returnLobby,action,pause,
    report:()=>view.perf(),hash:()=>tell({op:'hash'}),
    clear(){stats.frames.length=stats.ticks.length=stats.receipts.length=stats.inputs.length=stats.applied.length=0}
 };
 boot().catch(error)
})();
