'use strict';
// The Worker attaches just the viewed team's plan to its existing frame.
(()=>{
  if(document.getElementById('teamPlanV2'))return;
  const box=document.createElement('aside');
  box.id='teamPlanV2';box.hidden=true;
  box.setAttribute('aria-live','polite');
  const title=document.createElement('strong'),body=document.createElement('div');
  box.append(title,body);
  document.getElementById('hud').appendChild(box);
  const style=document.createElement('style');
  style.textContent=`
    #teamPlanV2{position:absolute;bottom:calc(var(--map) + 24px);right:9px;
      width:calc(var(--map) + 3px);padding:9px 11px;box-sizing:border-box;
      pointer-events:none;border:1px solid #86734e;border-left:3px solid #63dacc;
      border-radius:4px;background:linear-gradient(110deg,#0e2b36f5,#03121af0);
      box-shadow:0 3px 16px #0007;color:#d1e8e9;line-height:1.6;font-size:13px}
    #teamPlanV2 strong{display:block;color:#ffda8c;font-size:14px;letter-spacing:.06em}
    #teamPlanV2 div{white-space:pre-line}
  `;
  document.head.appendChild(style);
  const names={top:'上路',mid:'中路',jungle:'打野',bot:'下路',support:'輔助'};
  const actions={join:'跟團',push:'先推再到',stay:'留線',here:'已到場'};
  let last='';
  globalThis.renderTeamPlan=d=>{
    const key=JSON.stringify(d);
    if(key===last)return;
    last=key;
    box.hidden=!d;
    if(!d)return;
    if(d.key){
      title.textContent='集合 · '+(d.key==='dragon'?'小龍':d.baron?'巴龍':'上河道');
      body.textContent=d.replies.map(([role,plan])=>names[role]+'　'+actions[plan]).join('\n')||'等待回覆';
    }else if(d.role){
      title.textContent=names[d.role]+' · 支援'+['上路','中路','下路'][d.lane];
      body.textContent='目標　'+d.target;
    }else{
      title.textContent='己方打野 · 開局路線';
      body.textContent=d.direction==='top→bot'?'上半區 → 下半區':'下半區 → 上半區';
    }
  };
})();
