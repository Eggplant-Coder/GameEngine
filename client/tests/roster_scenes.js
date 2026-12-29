// Reproducible skill probes. All positions, health, marks, shields, hits,
// stacks and orders below go through the existing local practice interface.
globalThis.RosterScenes=(()=>{
  const rows=[
    ['Ashe',     '艾希',     [430,455,710,860,820], [[15,22,39],[3,14,19],[5,15,23],[8,20,33],[6,18,28]]],
    ['Garen',    '蓋倫',     [175,284,350,212,296], [[248,273,295],[4,15,23],[2,9,22],[5,28,67],[9,18,23]]],
    ['MasterYi', '易大師',   [175,450,280,194,610], [[97,135,142],[4,17,30],[3,15,45],[4,13,26],[3,16,32]]],
    ['Ahri',     '阿璃',     [175,705,438,750,720], [[277,289,298],[16,25,43],[6,14,22],[8,20,24],[7,45,91]]],
    ['Leona',    '雷歐娜',   [310,178,305,745,684], [[87,99,121],[5,12,18],[9,79,96],[6,15,28],[6,20,32]]],
    ['Ezreal',   '伊澤瑞爾', [490,807,658,838,965], [[20,64,115],[7,16,23],[7,16,28],[7,13,19],[17,36,43]]],
    ['Darius',   '達瑞斯',   [190,355,176,460,194], [[16,112,207],[8,22,25],[10,19,25],[6,11,16],[122,130,162]]],
    ['Vi',       '菲艾',     [180,550,178,177,630], [[12,22,38],[12,36,44],[16,61,103],[5,15,19],[14,36,48]]],
    ['Lux',      '拉克絲',   [443,695,940,689,813], [[28,43,67],[7,20,31],[11,20,32],[20,39,62],[16,33,37]]],
    ['Morgana',  '魔甘娜',   [320,725,522,490,419], [[40,61,76],[7,20,32],[10,28,54],[2,13,39],[8,32,107]]]
  ];
  function setup(w,i,key,angle,rank=1){
    const [champ,cn,dist,times]=rows[i],slot='PQWER'[key],d=dist[key];
    const cleave=champ==='Darius'&&(slot==='Q'||slot==='W');
    const foe=cleave?1:i===8&&slot==='W'?6:i<5?7:2;
    const castSlot=key===0?['A','A','A','A','W','Q','A','E','E','W'][i]:slot;
    const label=champ+'.'+slot;
    const a=angle??(label==='Darius.R'?Math.PI+.77:cleave?.87:i===6?.54:Math.PI*.25),dx=-Math.cos(a),dy=Math.sin(a);
    const A={x:-385-dx*d*.5,y:201-dy*d*.5},B={x:A.x+dx*d,y:A.y+dy*d};
    const roster=w.description.roster.slice();
    // Use the same recipient as the official Illumination demonstration.
    if(label==='Lux.P')[roster[2],roster[6]]=[roster[6],roster[2]];
    w.start(7923,null,{practice:true,map:'Rift',roster});
    const tool=(seat,action)=>w.check({op:'practice',route:w.route,seat,action});
    const ownLevel=label==='Ahri.P'?18:label==='Darius.R'?11:6+(rank-1)*5;
    const oppLevel=label==='Ahri.P'||label==='Darius.R'?1:10;
    for(let n=1;n<ownLevel;n++)tool(i,'LevelUp');
    for(let n=1;n<oppLevel;n++)tool(foe,'LevelUp');
    tool(i,{Teleport:A});tool(foe,{Teleport:label==='Lux.W'?{x:A.x+dx*442,y:A.y+dy*442}:B});
    if(label==='Ezreal.P')tool(3,{Teleport:{x:B.x+dx*206,y:B.y+dy*206}});
    if(label==='Lux.Q')tool(1,{Teleport:{x:A.x+dx*396,y:A.y+dy*396}});
    if(label==='Morgana.R')tool(1,{Teleport:{x:A.x-19,y:A.y+443}});
    if(label==='Darius.R')tool(1,{Teleport:{x:A.x-152,y:A.y+230}});
    if(label==='Leona.P')tool(0,{Teleport:{x:A.x-290,y:A.y-120}});
    const learn=castSlot==='A'?[]:[castSlot];
    if(label==='Morgana.P')learn.push('Q');
    if(label==='Darius.R')learn.push('R');
    if(label==='MasterYi.R')for(let r=1;r<rank;r++)learn.push('R');
    if(label==='Ezreal.P')learn.push('W','E','R');
    for(const k of learn)w.submit(i,{Learn:k});
    // A self-cast has no target heading. Take an actual step first for
    // the four-facing motion regression, then stop before the action.
    if(cleave&&angle!=null)w.submit(i,{Move:B});
    w.run(3);
    const initial=w.delta(i),source=initial.units.find(u=>u.seat===i),enemy=initial.units.find(u=>u.seat===foe);
    if(cleave&&angle!=null)w.submit(i,'Stop');
    if(!enemy||source.champion!==champ)throw Error('Fixture setup '+label);
    const cast=(requested=castSlot,point=B)=>{
      const spec=RiftContent.abilities[i].spells['PQWER'.indexOf(requested)];
      const target=spec.target==='Enemy'?enemy.id:spec.target==='Ally'?source.id:null;
      w.submit(i,{Cast:{slot:requested,target,point}})
    };
    const attack=()=>w.submit(i,{Attack:enemy.id});
    const hurt=()=>w.submit(foe,{Attack:source.id});
    const move=(x,y)=>w.submit(i,{Move:{x,y}});
    const orders=n=>{
      if(n===1){
        if(label==='Garen.P'||label==='Morgana.P')hurt();
        else if(label==='Ahri.P'){attack();hurt()}
        else if(castSlot==='A'||label==='Vi.W'||label==='Ashe.Q'||label==='Darius.R')attack();
        else cast()
      }
      if(label==='Ashe.Q'&&n===144)cast();
      if(label==='Ashe.P'&&n===19){
        w.submit(i,'Stop');
        w.submit(foe,{Move:{x:B.x+129,y:B.y-387}})
      }
      if((label==='Garen.P'||label==='Morgana.P')&&n===29)w.submit(foe,'Stop');
      if(label==='Garen.P'&&n===31){
        w.submit(foe,{Move:{x:B.x+1060,y:B.y-490}});
        move(A.x-59,A.y+45)
      }
      if(label==='Morgana.P'&&n===26)cast('Q');
      if(label==='Morgana.P'&&n===50)cast();
      if(label==='Morgana.R'&&n===42)w.submit(1,{Move:{x:A.x+30,y:A.y+1460}});
      if(label==='Darius.R'){
        if(n===102)w.submit(i,'Stop');
        if(n===115)cast();
        if(n===147){
          const second=initial.units.find(v=>v.seat===1);
          w.submit(i,{Cast:{slot:'R',target:second.id,point:second.pos}})
        }
      }
      if(label==='Ahri.R'&&n===39)cast('R',{x:B.x+281,y:B.y+80});
      if(label==='Ahri.R'&&n===78)cast('R',{x:A.x-50,y:A.y+65});
      if(label==='Leona.P'&&n===104)w.submit(0,{Attack:enemy.id});
      if(label==='Ezreal.P'&&n===22)cast('W');
      if(label==='Ezreal.P'&&n===43)cast('E',{x:A.x-145,y:A.y+257});
      if(label==='Ezreal.P'&&n===68)cast('R');
      if(label==='Vi.Q'&&n===30)cast();
      if(label==='Lux.E'&&n===59||label==='Lux.P'&&n===37)cast();
      if(label==='Ahri.Q'&&n===22)move(A.x+61,A.y-159);
      if(label==='Lux.W'&&n===21)move(A.x+16,A.y-144);
      if(label==='MasterYi.R'&&n===4)move(B.x+125,B.y-55);
      if(label==='Darius.W'&&n===15)attack();
      if(n===4&&['Vi.P','Vi.E','Garen.Q','Leona.Q','MasterYi.E'].includes(label))attack();
      if(label==='Ezreal.W'&&n===36||label==='Lux.P'&&n===49)attack()
    };
    const shift=label==='Ashe.Q'?143:0;
    const frames=times[key].map(t=>t+shift);
    let n=0;
    return {initial,champ,cn,slot,label,key,i,foe,d,castSlot,frames,shift,A,B,
      count:frames[2]+14,get n(){return n},
      step(ticks=1){
        // A spectator packet contains all events since the last read.
        for(let j=0;j<ticks;j++){orders(++n);w.run(1)}
        return w.delta(i)
      }
    }
  }
  return {rows,setup}
})();
