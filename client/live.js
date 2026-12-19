// The native foreground and watch-only views never instantiate WASM.
// A separate worker invokes the supplied controller with team-local data.
globalThis.connectRift=({event,error,query})=>{
 const watch=query.get('live')==='watch',port=Number(query.get('port'));
 const code=location.hash.slice(1);if(!/^[0-9a-f]{48}$/.test(code)||port<1024||port>65535)throw Error('無效的主機連線');
 const ws=new WebSocket('ws://127.0.0.1:'+port+'/'+code);
 const seat=Number(query.get('seat'))||0;const seed=Number(query.get('seed'))||7001;
 const count=Number(query.get('worlds'))||1;
 const send=obj=>{if(ws.readyState===1)ws.send(JSON.stringify(obj))};
 let controller,period=0,open=false;
 const begin=()=>{if(open&&period)send({op:'start',seat,mask:query.has('fixed')?0:1023^(1<<seat),period})};
 if(!watch&&!query.has('fixed')){
   const source=`
    let adapters;
    self.onmessage=({data})=>{
      try{
        if(data.init){
          adapters=['blue','red'].map(team=>new ReferenceSeats(data.init,team,0));
          postMessage({period:adapters[0].period});return
        }
        const inputs=[];
        for(let i=0;i<2;i++){
          if(!data.groups[i])continue;
          adapters[i].mask=data.mask;
          inputs.push(...adapters[i].update(data.groups[i]));
        }
        if(inputs.length)postMessage({op:'orders',inputs,generation:data.generation});
      }catch(e){postMessage({failure:e.stack||e.message})}
    }`;
   const url=URL.createObjectURL(new Blob([RiftRuntime.worker,'\n',source],{type:'text/javascript'}));
   controller=new Worker(url);
   controller.onmessage=({data})=>{
     if(data.period){URL.revokeObjectURL(url);period=data.period;begin()}
     else if(data.failure)error(Error(data.failure));
     else send(data);
   };
   const grid=Uint8Array.fromBase64?Uint8Array.fromBase64(RiftSource.data.nav).buffer:Uint8Array.from(atob(RiftSource.data.nav),c=>c.charCodeAt(0)).buffer;
   controller.postMessage({init:{seed,heroes:RiftContent.champions,layout:RiftSource.data.layout,items:RiftContent.items,meta:RiftSource.data.meta,grid}},[grid]);
 }else if(!watch)period=1;
 if(watch){
    const b=document.getElementById('playback');b.hidden=false;
    b.innerHTML='<button id="prevMatch">‹</button><span id="observing">觀戰中</span><button id="nextMatch">›</button>';
    let at=0;
    function select(d){at=(at+count+d)%count;send({op:'watch',index:at})}
    document.getElementById('prevMatch').onclick=()=>select(-1);
    document.getElementById('nextMatch').onclick=()=>select(1);
    for(const id of ['pauseBtn','options','roster','restart','saveTape'])document.getElementById(id).hidden=true;
    ws.watchAt=i=>{at=i;document.getElementById('observing').textContent='觀戰　'+(i+1)+' / '+count}
 }
 ws.onopen=()=>{open=true;begin()};
 ws.onmessage=({data})=>{
   const m=JSON.parse(data);
   if(m.type==='control'){controller?.postMessage(m);return}
   if(m.type==='invalid')return;
   if(watch&&m.type==='frame'){ws.watchAt(m.index);m.replaying=true}
   event(m)
 };
 ws.onerror=()=>error(Error('找不到本機遊戲主機'));
 ws.onclose=()=>{controller?.terminate();document.getElementById('notice').textContent='已中斷與本機主機的連線'};
 return ws;
};
