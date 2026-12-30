// Reproducible action sequences for the five isolated P3.3 kits.
// Only practice commands and public player orders enter the simulator.
globalThis.FiveScenes=(()=>{
 const rows=[
  ['Nasus',[175,183,546,536,246],[[12,32,44],[5,12,16],[5,10,47],[10,18,57],[6,16,48]]],
  ['Amumu',[156,911,219,255,423],[[13,26,45],[12,19,28],[7,27,52],[6,11,17],[5,10,20]]],
  ['Kassadin',[490,605,178,430,434],[[7,15,25],[6,16,26],[5,11,15],[6,12,17],[6,10,16]]],
  ['Blitzcrank',[184,966,523,173,190],[[82,101,136],[12,20,27],[7,45,160],[5,16,23],[18,46,85]]],
  ['Veigar',[586,868,616,539,601],[[12,19,28],[12,19,25],[11,36,39],[14,35,70],[7,18,23]]]
 ];
 const roster=['Nasus','Amumu','Kassadin','Blitzcrank','Veigar','Garen','Lux','Vi','Ashe','Leona'];
 const key=n=>typeof n==='string'?n:'PQWER'[n];
 function trial(w,i,j,angle=Math.PI*.25){
   const [hero,dist,times]=rows[i],slot=key(j),label=hero+'.'+slot,foe=label==='Kassadin.P'?6:5;
   const d=dist[j],dx=-Math.cos(angle),dy=Math.sin(angle);
   const a={x:-375-dx*d*.5,y:205-dy*d*.5},b={x:a.x+dx*d,y:a.y+dy*d};
   const spec=RiftContent.abilities.find(k=>k.key===hero.toLowerCase()).spells;
   w.start(7781,null,{roster,practice:true,map:'Rift'});
   const tool=(seat,action)=>w.check({op:'practice',route:w.route,seat,action});
   const level=(seat,target)=>{for(let k=1;k<target;k++)tool(seat,'LevelUp')};
   level(i,label==='Blitzcrank.P'?1:6);
   level(foe,label==='Blitzcrank.P'?18:10);
   tool(i,{Teleport:a});tool(foe,{Teleport:b});
   if(label==='Veigar.Q')tool(6,{Teleport:{x:a.x+dx*451,y:a.y+dy*451}});
   if(j)w.submit(i,{Learn:slot});
   if(label==='Amumu.P')w.submit(i,{Learn:'E'});
   if(label==='Veigar.P')w.submit(i,{Learn:'Q'});
   if(label==='Kassadin.P')w.submit(foe,{Learn:'Q'});
   w.run(3);
   const initial=w.delta(i),source=initial.units.find(u=>u.seat===i),enemy=initial.units.find(u=>u.seat===foe);
   if(!enemy||source?.champion!==hero)throw Error('wrong test lineup '+label);
   const send=(seat,cmd)=>{const err=w.submit(seat,cmd);if(err)throw Error(label+': '+err)};
   const cast=(k=slot,point=b)=>send(i,{Cast:{slot:k,point,target:spec['PQWER'.indexOf(k)].target==='Enemy'?enemy.id:null}});
   const attack=()=>send(i,{Attack:enemy.id});
   let n=0;
   function orders(){
     if(n===1){
       if(label==='Nasus.P'||label==='Blitzcrank.P')send(foe,{Attack:source.id});
       else if(label==='Kassadin.P')send(foe,{Cast:{slot:'Q',target:null,point:a}});
       else if(label==='Veigar.P')cast('Q');
       else if(label==='Amumu.P'||label==='Blitzcrank.R')attack();
       else cast()
     }
     if(label==='Nasus.P'&&n===17)send(foe,'Stop');
     if(label==='Nasus.P'&&n===23)attack();
     if(['Nasus.Q','Blitzcrank.E','Kassadin.W'].includes(label)&&n===6)attack();
     if(label==='Amumu.P'&&n===30)cast('E');
     if(label==='Amumu.W'&&n===47)cast();
     if(label==='Blitzcrank.R'&&n===20)send(i,'Stop');
     if(label==='Blitzcrank.R'&&n===74)cast();
     if(label==='Blitzcrank.W'&&n===5)send(i,{Move:{x:b.x-165,y:b.y-260}});
     if(label==='Veigar.E'&&n===26)send(foe,{Move:{x:b.x+dx*613,y:b.y+dy*613}});
   }
   return {i,j,hero,slot,label,foe,d,initial,a,b,frames:times[j],get n(){return n},
     step(){n++;orders();w.run(1);return w.delta(i)}}
 }
 return {rows,roster,trial}
})();
