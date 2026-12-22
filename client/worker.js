// Dedicated fixed-step worker. Controller decisions are outside the core; a
// real player and a replay both enter through the same submission mailbox.
'use strict';
let game,config,seat=0,controlled=0,flags=0;
let loop=0,paused=true,origin=0,base=0,speed=1,ended=false;
let tape=null,cursor=0,frameId=0,lastPublish=0,lastHeartbeat=0;
const post=(type,fields={})=>self.postMessage({type,...fields});
function fail(e){
  clearTimeout(loop);paused=true;post('fault',{error:e.message||String(e),stack:e.stack});
}
function publish(extra={}){
  const frame=game.delta(seat);
  const now=performance.now();
  post('frame',{frame,frameId:++frameId,sent:performance.timeOrigin+now,paused,controlled,replaying:!!tape,...extra});
  lastPublish=now
}
function timing(){
  origin=performance.now();base=game.tick;lastHeartbeat=origin
}
function arm(){
  clearTimeout(loop);
  if(paused||ended)return;
  const next=origin+(game.tick-base+1)*game.description.tick_ms/speed;
  loop=setTimeout(update,Math.max(0,next-performance.now()-0.6))
}
function finish(){
  if(ended)return;
  ended=true;paused=true;clearTimeout(loop);
  const digest=game.hash();
  publish({ended:true,digest,replayVerified:tape?digest===tape.hash:null});
  post('end',{digest,verified:tape?digest===tape.hash:null,winner:game.winner,tick:game.tick});
}
function replayTo(target){
  const list=tape.commands;
  target=Math.min(target,tape.until);
  while(cursor<list.length&&list[cursor].submitted<=target){
    const cmd=list[cursor++];
    if(cmd.submitted<game.tick||cmd.submitted>tape.until)throw Error('重播的指令時間不正確');
    game.run(cmd.submitted-game.tick);
    if(game.tick!==cmd.submitted)throw Error('重播提早結束');
    game.seq[cmd.seat]=cmd.seq-1;
    const err=game.submit(cmd.seat,cmd.kind,cmd.tick);
    if(err)throw Error('重播指令 '+(cursor-1)+' 無法套用 '+err)
  }
  game.run(target-game.tick)
}
function update(){
  try{
    if(paused||ended)return;
    const now=performance.now();
    // Nothing is skipped. On a slow display send only the latest complete tick.
    const goal=Math.min(game.tick+12,base+Math.floor((now-origin)*speed/game.description.tick_ms));
    if(goal>game.tick){
      if(tape)replayTo(goal);else game.run(goal-game.tick);
      if(game.terminal||tape&&game.tick>=tape.until){finish();return}
      if(now-lastPublish>=6)publish();
    }
    if(now-lastHeartbeat>=1000){
      post('clock',{tick:game.tick,backlog:Math.max(0,base+Math.floor((now-origin)*speed/game.description.tick_ms)-game.tick),
        rejected:game.rejected,submitted:game.submitted});
      lastHeartbeat=now
    }
    arm()
  }catch(e){fail(e)}
}
function start(msg){
  clearTimeout(loop);
  seat=msg.seat;speed=1;ended=false;cursor=0;frameId=0;tape=msg.tape||null;
  if(seat<0||seat>=10||!Number.isInteger(seat))throw Error('選擇的席位無效');
  if(tape){
    if(tape.version!==2||tape.rules?.join(',')!==game.description.rules.join(',')||
      !Array.isArray(tape.commands)||!Number.isInteger(tape.until)||tape.until>Math.ceil(3600000/game.description.tick_ms)||
      tape.until<0||tape.commands.length>500000)throw Error('無法讀取這份回放，版本或檔案格式不符');
    controlled=0;
    game.start(tape.seed,null,{roster:tape.roster});
    replayTo(0)
  }else{
    controlled=msg.mask??(1023^(1<<seat));
    const seed=msg.seed;
    const sides=['Blue','Red'].map(team=>new PlayerSeats(config,team,controlled));
    const pressure=['Barrage','Teamfight'].includes(msg.scenario);
    if(pressure)controlled=0;
    const roster=msg.lineup?.map(i=>game.description.champions[i]);
    game.start(seed,pressure?null:sides,{record:true,roster,map:pressure?msg.scenario:'Rift'})
  }
  paused=!!msg.paused;
  timing();publish({initial:true});arm()
}
self.onmessage=({data:m})=>{
  try{
    switch(m.op){
      case 'init':
        config=m.data;
        game=new WasmRift(m.wasm);
        if(config.tick_ms!==game.description.tick_ms)throw Error('Mismatched client and world clocks');
        post('ready',{description:game.description});break;
      case 'start':start(m);break;
      case 'action':{
        if(paused||ended||tape||!game?.route)return;
        const i=m.seat??seat;
        if(i<0||i>=10||controlled&(1<<i))return;
        const tick=game.tick;const error=game.submit(i,m.kind);
        post('receipt',{i,tick,error,seq:game.seq[i],input:m.input,received:performance.timeOrigin+performance.now()});
        break;
      }
      case 'pause':
        if(ended||!game.route)return;
        paused=m.value??!paused;timing();publish();arm();break;
      case 'seat':
        if(!game.route)return;
        if(m.seat<0||m.seat>=10||!Number.isInteger(m.seat))throw Error('選擇的席位無效');
        // Subscribing to a different team starts at its current snapshot.
        // A teammate's cursor stays valid because event IDs are team-local.
        const prior=seat;
        seat=m.seat;
        if(!tape&&m.take){
          controlled=1023^(1<<seat);
          for(const side of game.control||[])side.mask=controlled;
        }
        game.cursors[seat]=Math.floor(prior/5)===Math.floor(seat/5)?game.cursors[prior]:Number.MAX_SAFE_INTEGER;
        publish({initial:true});break;
      case 'speed':
        if(!tape)return;
        speed=[0.5,1,2,4,8,16].includes(m.value)?m.value:1;timing();arm();break;
      case 'tape':
        if(game.route)post('tape',{tape:tape||game.tape(),seat});break;
      case 'hash':if(game.route)post('hash',{tick:game.tick,hash:game.hash()});break;
      case 'stop':clearTimeout(loop);paused=true;ended=true;break;
    }
  }catch(e){fail(e)}
};
