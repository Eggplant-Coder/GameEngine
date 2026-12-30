'use strict';
const volley=[['鎖定',4],['發射',11],['命中',25],['再次鎖定',143]];
const champions=['艾希','蓋倫','易大師','阿璃','雷歐娜','伊澤瑞爾','達瑞斯','菲艾','拉克絲','魔甘娜',
  '納瑟斯','阿姆姆','卡薩丁','布里茨','維迦'];
const clips=[
  ['red-alert','紅塔鎖定','連續射擊',6.15,volley,
    '英雄進入塔下後，警示音會在第一發飛彈離開水晶前響起。持續被鎖定時，每發都有充能與命中音。走出射程再進來會再響一次警示。'],
  ['blue-alert','藍塔鎖定','水晶與瞄準線',6.15,volley,
    '從紅隊英雄的視角看藍塔。水晶發亮，瞄準線跟著角色移動。腳下的紅色標記提醒你正在被敵塔鎖定。'],
  ['red-tower','紅塔倒塌','17 塊碎片',8.23,[['摧毀',35],['爆裂',65],['落地',105],['殘骸',192]],
    '最後一擊後，塔身沿裂縫發光。17 塊碎片依紅塔原始動畫散開，煙塵消退後留下塔基。'],
  ['blue-tower','藍塔倒塌','16 塊碎片',8.23,[['摧毀',36],['爆裂',66],['落地',106],['殘骸',193]],
    '藍塔使用獨立的碎裂動作。留意水晶和塔身分開的時點，以及第一聲石塊斷裂後的爆炸聲。'],
  ['dragon','生化科技飛龍','元素龍',13.9,[['登場',8],['起飛',65],['龍息',77],['倒下',226]],
    '實測這場生成的是生化科技飛龍。龍受到攻擊後轉身振翅，龍息從下顎連到命中位置，護盾完全吸收時也看得到。'],
  ['elder','遠古巨龍','三人討伐',16.38,[['龍坑',10],['第一擊',77],['倒下',327]],
    '同一隊取得四條元素龍後，三名英雄在龍坑迎戰遠古巨龍。注意雙翼展開的大小、攻擊方向和落地動作。'],
  ['herald','峽谷預示者','重擊與翻倒',20.63,[['登場',8],['重擊',77],['換手',153],['倒下',514]],
    '預示者受到攻擊後轉身，以兩種重擊動作交替回擊。可直接跳到「倒下」檢查最後一擊、翻倒與消失。'],
  ['crab','峽谷河蟹','逃跑與視野祭壇',5.78,[['浮出水面',8],['逃跑',66],['下沉',103],['祭壇',139]],
    '河蟹受擊後逃跑並在水面留下波紋。擊殺後，河蟹在原地下沉，視野祭壇出現在對局指定的位置。'],
  ['grub','虛空幼蟲','出土與召喚小蟲',16.85,[['出土',17],['反擊',78],['擊殺',137],['攻塔小蟲',425]],
    '三隻幼蟲在八分鐘時出土。艾希依序擊殺牠們，取得三層效果後，使用練習模式移到中路攻塔。留意塔基左側出現的小蟲。'],
  ['last-hit','小兵尾刀','金幣回饋',7.43,[['第一刀',26],['第二刀',138]],
    '蓋倫在中路連續補到兩隻小兵，每次獲得 20 金幣。普攻和命中使用英雄自己的音效，尾兵成功時再播所有英雄共用的金幣聲。'],
  ['attacks','15 位英雄普攻對照','共用金幣聲',45,champions.map((name,i)=>[name,i*3]),
    '每位英雄各補一隻小兵，三秒換一位。點英雄名稱可直接跳到他的片段。出手與命中聲依英雄而異，拿到金幣時的聲音固定。']
];
const $=s=>document.querySelector(s),video=$('video'),audio=$('audio');
const time=tick=>22/60+tick*.033;
const lane=()=>['last-hit','attacks'].includes(clips[current][0]);
let current=0,rate=1;
function button(root,title,action){
  const b=document.createElement('button');
  b.type='button';b.textContent=title;b.onclick=action;
  root.append(b);return b
}
const menu=clips.map(([id,title,detail,length],i)=>{
  const b=button($('#scenes'),'',()=>select(i)),thumb=new Image();
  thumb.src=id+'.webp';thumb.alt='';
  const label=document.createElement('span'),meta=document.createElement('small');
  meta.textContent=detail+'　·　'+length.toFixed(1)+' 秒';
  label.append(title,meta);b.append(thumb,label);
  return b
});
function stopSample(){
  audio.pause();audio.currentTime=0;
  $('#sound span').textContent=lane()?'單獨聽金幣聲':'單獨聽鎖定警示音'
}
function play(){
  stopSample();video.playbackRate=rate;
  video.play().catch(()=>{$('#start').hidden=false})
}
function highlight(){
  const children=$('#marks').children;
  let best=-1;
  for(let i=0;i<children.length;i++)if(video.currentTime>=Number(children[i].dataset.time)-.012)best=i;
  for(let i=0;i<children.length;i++)children[i].setAttribute('aria-current',String(best===i))
}
function select(i){
  current=(i+clips.length)%clips.length;
  const [slug,title,,duration,phases,note]=clips[current];
  history.replaceState(null,'','#'+slug);
  document.title=title+' · 峽谷實測';
  $('#counter').textContent=String(current+1).padStart(2,'0')+' / '+String(clips.length).padStart(2,'0');
  $('#section').textContent=(current<4?'防禦塔':lane()?'對線':'河道野怪')+'　/　'+duration.toFixed(1)+' 秒';
  $('#heading').textContent=title;$('#description').textContent=note;
  $('#gold-links').hidden=!lane();
  stopSample();video.pause();
  video.poster=slug+'.webp';video.src=slug+'.mp4';
  video.load();$('#start').hidden=false;$('#clip').href=slug+'.mp4';
  menu.forEach((b,k)=>b.setAttribute('aria-pressed',String(current===k)));
  const row=$('#marks');row.replaceChildren();
  row.classList.toggle('heroes',slug==='attacks');
  for(const [label,tick]of phases){
    const t=slug==='attacks'?tick:time(tick);
    const b=button(row,label,()=>{
      video.currentTime=t;play()
    });
    b.dataset.time=t;
    if(slug!=='attacks'){
      const stamp=document.createElement('span');stamp.textContent=t.toFixed(2)+'s';b.append(stamp)
    }
  }
  highlight()
}
video.onplay=()=>{stopSample();$('#start').hidden=true};
video.onloadedmetadata=()=>{video.playbackRate=rate};
video.ontimeupdate=highlight;
video.onended=()=>{$('#start').hidden=false};
$('#start').onclick=play;
$('#sound').onclick=()=>{
  if(!audio.paused){stopSample();return}
  video.pause();$('#sound span').textContent='停止試聽';
  const name=lane()?'last-hit/gold':'world/tower-alert';
  audio.src='../../assets/audio/'+name+'.wav';
  audio.volume=lane()?.36:.42;
  audio.play().catch(stopSample)
};
audio.onended=stopSample;
for(const b of document.querySelectorAll('[data-rate]'))b.onclick=()=>{
  rate=Number(b.dataset.rate);video.playbackRate=rate;
  for(const p of document.querySelectorAll('[data-rate]'))p.setAttribute('aria-pressed',String(p===b))
};
window.addEventListener('keydown',e=>{
  if(e.altKey||e.metaKey||e.ctrlKey||e.target===video)return;
  if(e.key==='ArrowLeft'||e.key==='ArrowRight'){e.preventDefault();select(current+(e.key==='ArrowLeft'?-1:1))}
  if(e.code==='Space'&&e.target.tagName!=='BUTTON'){e.preventDefault();if(video.paused)play();else video.pause()}
});
select(Math.max(0,clips.findIndex(c=>c[0]===location.hash.slice(1))));
