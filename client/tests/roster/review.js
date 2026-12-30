'use strict';
const labels=[
 ['普攻命中後，觀察敵人在緩速期間移動時身後的冰霧。','先累積專注，再看強化射擊與一般普攻的差別。','觀察扇面分布、箭頭和冰霧拖尾。','注意鷹翼拍動、飛行高度和抵達時留下的視野效果。','大型冰箭與小箭採用不同模型，觀察箭尖命中時機。'],
 ['對手撤離後維持相同等級，觀察回血加快時出現的綠色微光。','啟動、接近、揮劍、沉默分段處理。','起始護盾和之後的減傷提示分開。','對照劍刃弧線、旋轉方向和停止時間。','對照天降巨劍、命中位置和地面裂紋。'],
 ['觀察第三層後的追加打擊。','角色隱去後，命中與重新現身依顯示狀態播放。','起手後接持續冥想，角色被打斷時停止。','發光位置跟隨劍身的兩個掛點。','觀察開啟時的金色光團與疾跑流光。官方片中起步前的藍圈來自對手。'],
 ['測試中以擊殺英雄觸發，對照精魄回收和治療。','去程和回程各有獨立的球體、拖尾與粒子設定。','先看三團狐火，再看它們飛往確認目標。','注意立體心形的方向、煙霧和小愛心。','三次位移各有獨立的追蹤彈，可觀察每次轉向後的命中位置。'],
 ['先施加日光，再由隊友命中。','蓄起盾光後，下一次普攻才是盾擊。','外圈擴散後，命中所延長的防禦狀態繼續顯示。','長劍飛行、抓到目標和身體跟進是三個階段。','觀察預警圈、中心區和落地衝擊的位置。'],
 ['先用 Q、W、E 疊到三層，再用 R 命中兩人疊滿五層，觀察左手護具亮度。','注意青白箭頭和細長尾流。','比較飛行光環和到達目標後的附著位置。','位移前後兩次閃光，以及從落點射出的彈體。','先看蓄力弓，再看大範圍月牙和尾流。'],
 ['以連續普攻驗證一到五層出血。','舉斧蓄力後逆時針橫掃，觀察斧刃、披風和外圈的方向。','啟動後先持斧蓄勢，下一次普攻才逆時針揮斧。','斧頭伸出後，只有實際發生移動與控制才顯示拉回。','第一斧擊殺易大師後再劈向蓋倫，對齊第二次落斧的碎石、紅光和地面飛濺。'],
 ['以強化普攻觸發，護盾隨實際剩餘量消失。','蓄力、突進、撞擊各有獨立視覺狀態。','這一招是被動。觀察兩層後的第三次命中。','拳套充能後，衝擊沿命中方向向後延伸。','鎖定、追擊、跳起和落地分段播放。'],
 ['先對達瑞斯施放 E，再用普攻消耗光照。觀察彩色彈道與破印前後的亮度。','光球穿過第一人後繼續飛行，兩名敵人各自定身。','兩端光點隨法杖旋轉，護盾分別附著在角色身上。','比較飛行、落地後的範圍和再次施放引爆。','先看預警線，再看光束發射後一閃即逝的暗線。'],
 ['先承受傷害，再用 Q 定身並接上 W，觀察命中與自身回血。','比較暗色能量、鎖鏈和定身時的腳下光圈。','注意地面暗影的圓形邊界和能量流動。','黑盾的外殼和亮邊隨魔法護盾狀態顯示。','兩名敵人先被鎖住，其中一人跑出範圍，只有留下來的目標會被暈眩。']
];
const $=id=>document.getElementById(id),local=$('local'),ref=$('ref');
const keys='PQWER',icon=path=>(roster[0].practice?'../assets/':'../../assets/')+path+'.png';
let i=0,j=1,speed=1,online=false,revision=0,wanted=true;
function seekBoth(){
  const clip=motions[5*i+j];
  playback(false);
  if(local.readyState)local.currentTime=clip.anchor;
  if(clip.ref!=null&&ref.readyState&&online)ref.currentTime=clip.ref
}
function button(parent,src,title,action,active,caption){
  const b=document.createElement('button'),img=new Image();
  img.src=icon(src);img.alt='';b.append(img);b.title=title;b.setAttribute('aria-label',title);
  b.setAttribute('aria-pressed',active);const text=document.createElement('span');text.textContent=caption;
  b.append(text);b.onclick=action;parent.append(b)
}
function playback(on){
  wanted=on;
  for(const video of [ref,local]){
    video.playbackRate=speed;
    if(on&&video.getAttribute('src'))video.play().catch(()=>{});
    else video.pause()
  }
  $('play').textContent=on?'一起暫停':'一起播放'
}
function remote(){
  const token=revision,sp=roster[i].spells[j],base='https://lol.dyn.riotcdn.net/x/videos/'+sp.video;
  ref.hidden=!sp.video;
  if(!sp.video){
    ref.onerror=ref.onloadeddata=null;ref.pause();ref.removeAttribute('src');ref.load();
    $('network').hidden=false;$('enable').disabled=true;$('enable').textContent='無獨立影片';
    $('netHint').textContent='英雄資料未提供影片，可從上方英雄頁核對技能說明。';
    return
  }
  $('network').hidden=false;$('netHint').textContent='正在連線至 Riot…';$('enable').disabled=true;$('enable').textContent='載入官方示範';
  const tryUrl=(url,backup)=>{
    const fail=()=>{
      if(token!==revision)return;
      if(backup){tryUrl(base,false);return}
      $('enable').disabled=false;$('enable').textContent='重試';
      $('netHint').textContent='目前無法載入，可改從英雄頁查看。'
    };
    const timer=setTimeout(()=>{if(token===revision&&ref.readyState<2&&ref.src===url)fail()},12500);
    ref.onerror=()=>{clearTimeout(timer);fail()};
    ref.onloadeddata=()=>{
      clearTimeout(timer);
      if(token!==revision)return;
      $('network').hidden=true;$('enable').disabled=false;ref.playbackRate=speed;
      if(wanted)ref.play().catch(()=>{});
      else if(motions[i*5+j].ref!=null)ref.currentTime=motions[i*5+j].ref
    };
    ref.src=url;ref.load()
  };
  tryUrl(base.replace('.webm','.mp4'),true)
}
function show(hero,skill){
  i=hero;j=skill;revision++;const h=roster[i],s=h.spells[j];
  history.replaceState(null,'','#'+h.slug+'-'+s.key);
  $('roster').replaceChildren();$('skills').replaceChildren();
  roster.forEach((ch,k)=>button($('roster'),ch.portrait,ch.name,()=>show(k,j),k===i,ch.name));
  h.spells.forEach((a,k)=>button($('skills'),a.icon,a.key+' · '+a.name,()=>show(i,k),k===j,a.key));
  $('phase').textContent=h.name+'     /     '+(j===0?'被動':s.key)+'     ·     '+String(i*5+j+1).padStart(2,'0')+' / '+motions.length;
  $('label').textContent=s.name;
  const name=document.createElement('small');name.textContent=s.en;$('label').append(name);
  $('note').textContent=s.note??labels[i][j];
  const record=motions[i*5+j];
  $('evidence').textContent='練習模式實測　·　'+(record.ref==null?(s.video?'官方被動影片尚未核實，僅標定本機畫面。':'本機英雄資料未列出獨立示範影片。'):
    '官方 '+record.ref.toFixed(2)+' 秒　/　本機 '+record.anchor.toFixed(2)+' 秒');
  $('official').href='https://www.leagueoflegends.com/'+(h.practice?'zh-tw':'en-us')+'/champions/'+h.slug+'/';
  if(h.practice)$('practice').href='arena.html?hero='+h.slug;
  $('board').href=h.slug+'.webp';
  const pair={ahri:'QE',lux:'QWE'};
  if(pair[h.slug]?.includes(s.key)){
    const a=document.createElement('a');a.href='../P4-'+h.slug+'-'+s.key.toLowerCase()+'.webp';
    a.textContent='查看玩家截圖對照 ↗';a.target='_blank';$('evidence').append(a)
  }
  if(record.slug==='darius-r'){
    const a=document.createElement('a');a.href='../Darius-R-impact.webp';
    a.textContent='查看落斧近照 ↗';a.target='_blank';$('evidence').append(a)
  }
  local.src='motion/'+record.slug+'.mp4';local.load();
  local.onloadeddata=()=>{local.playbackRate=speed;if(!wanted)local.currentTime=record.anchor};
  if(online)remote();
  else if(!s.video)remote();
  else{$('enable').disabled=false;$('enable').textContent='載入 Riot 示範';$('netHint').textContent='透過網路播放官方影片'}
  playback(true)
}
function step(d){const index=(5*i+j+d+motions.length)%motions.length;show(Math.floor(index/5),index%5)}
$('enable').onclick=()=>{online=true;remote()};
$('sync').onclick=seekBoth;
$('restart').onclick=()=>{for(const v of [local,ref])if(v.readyState)v.currentTime=0;playback(true)};
$('play').onclick=()=>playback(!wanted);
$('prev').onclick=()=>step(-1);$('next').onclick=()=>step(1);
for(const b of document.querySelectorAll('[data-speed]'))b.onclick=()=>{
  speed=Number(b.dataset.speed);local.playbackRate=ref.playbackRate=speed;
  for(const bb of document.querySelectorAll('[data-speed]'))bb.setAttribute('aria-pressed',bb===b)
};
window.addEventListener('keydown',e=>{
  if(e.altKey||e.ctrlKey||e.metaKey||e.target.tagName==='VIDEO')return;
  const key=e.key.toUpperCase();
  if(keys.includes(key))show(i,keys.indexOf(key));
  else if(key==='ARROWLEFT'||key==='ARROWRIGHT')step(key==='ARROWLEFT'?-1:1);
  else if(key===' '){e.preventDefault();playback(!wanted)}
});
const initial=location.hash.substring(1).split('-');
show(Math.max(0,roster.findIndex(h=>h.slug===initial[0])),keys.includes(initial[1])?keys.indexOf(initial[1]):1);
