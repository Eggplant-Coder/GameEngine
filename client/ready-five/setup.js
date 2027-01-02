// Presentation metadata for the five registered kits. Both clients use the same game tables.
globalThis.RiftFive=(()=>{
  const heroes=RiftReadyRoster,data=RiftContent;
  const line=['Nasus','Amumu','Kassadin','Ashe','Blitzcrank','Garen','Vi','Veigar','Ezreal','Leona'];
  const hints={
    Nasus:['強化下一次普攻，擊殺可永久增加傷害。','點選敵方英雄，使其移動和攻擊逐漸變慢。','在落點留下火焰，傷害範圍內敵人並降低物防。','體型增大，持續傷害附近敵人。'],
    Amumu:['擲出繃帶，命中敵人時將自己拉過去。','切換哭泣光環。開啟時消耗魔力並持續造成傷害。','攻擊周圍的敵人。受到普攻會縮短冷卻。','束縛附近的敵人並施加詛咒。'],
    Kassadin:['指向敵人，獲得魔法護盾並發射法球。','強化下一次普攻，命中回復魔力。','對前方扇形區域造成傷害與緩速。','傳送到落點。短時間內連續施放會提高消耗和傷害。'],
    Blitzcrank:['伸出右拳，將沿途碰到的第一名敵人拉回。','短暫提高跑速和攻速，結束時會減速。','強化下一次普攻並擊飛敵人。','放電破盾並沉默附近敵人，技能就緒時普攻可附加延遲落雷。'],
    Veigar:['小法球可穿透兩名敵人。擊殺會增加層數。','落點先有預警，稍後才造成傷害。','短暫延遲後豎起牢籠，敵人碰到邊緣時才會暈眩。','指定敵方英雄，目標生命越低傷害越高。']
  };
  const icons=new Set();
  for(const row of heroes){
    const {hero,key,spells}=row;
    const i=data.champions.findIndex(h=>h.key===key);
    if(i<0||data.abilities[i].key!==key||!data.models[key+'-base'])
      throw Error('缺少已登錄英雄資料 '+key);
    row.hints=hints[hero];icons.add(key);
    for(const s of spells)icons.add(s.icon)
  }
  const animations={};
  for(const {hero}of heroes){
    const rules=animations[hero]={};
    for(const [n,slot]of [...'QWER'].entries()){
      const empower=['Nasus.Q','Kassadin.W','Blitzcrank.E'].includes(hero+'.'+slot);
      rules[slot]={clip:hero==='Blitzcrank'&&slot==='W'?null:'spell'+(n+1),empower};
      // Spell2 is the arming pose. It never swings the right-hand blade
      // through the enemy. Attack1 does that on the subsequent Basic.
      if(hero==='Kassadin'&&slot==='W')rules.W.swing='attack1'
    }
  }
  const missiles=['Amumu.Q','Kassadin.Q','Blitzcrank.Q','Veigar.Q','Veigar.R'];
  // Local animation time at contact, independent of the actual game windup.
  return {heroes,icons,line,animations,missiles,attack:{'nasus-base':10/30,'amumu-base':.30,'kassadin-base':8/30,
    'blitzcrank-base':13/30,'veigar-base':.22},empowered:{'nasus-base':6/30,'kassadin-base':8/30,'blitzcrank-base':9.4/30}}
})();
