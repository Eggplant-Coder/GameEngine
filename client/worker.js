// Dedicated fixed-step worker. Controller decisions are outside the core; a
// real player and a replay both enter through the same submission mailbox.
'use strict';
let game,config,seat=0,controlled=0,flags=0;
let loop=0,paused=true,origin=0,base=0,speed=1,ended=false;
let tape=null,cursor=0,frameId=0,lastPublish=0,lastHeartbeat=0;
let practice=false;
const post=(type,fields={})=>self.postMessage({type,...fields});
function fail(e){
  clearTimeout(loop);paused=true;post('fault',{error:e.message||String(e),stack:e.stack});
}
function publish(extra={}){
  const frame=game.delta(seat);
  const now=performance.now();
  const side=game.control?.[seat<5?0:1];
  const plan=side&&!ended?RiftBots.signal(side.players):null;
  post('frame',{frame,frameId:++frameId,sent:performance.timeOrigin+now,paused,controlled,practice,replaying:!!tape,plan,...extra});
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
  const digest=practice?null:game.replayDigest();
  const verified=tape?game.tick===tape.until&&cursor===tape.commands.length&&digest===tape.hash:null;
  publish({ended:true,digest,replayVerified:verified});
  post('end',{digest,verified,winner:game.winner,tick:game.tick});
  if(verified===false)throw Error('回放驗證失敗 Tick '+game.tick+'/'+tape.until+' 預期 '+tape.hash+' 實際 '+digest)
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
  practice=!tape&&msg.practice===true;
  if(seat<0||seat>=10||!Number.isInteger(seat))throw Error('選擇的席位無效');
  if(tape){
    controlled=0;
    game.startReplay(tape);
    replayTo(0)
  }else if(practice){
    controlled=0;
    const roster=msg.lineup?.map(i=>game.description.champions[i]);
    game.start(msg.seed,null,{practice:true,roster});
    // Only the separate practice build supplies a starting exercise.
    self.preparePractice?.(game,seat)
  }else{
    controlled=msg.mask??(1023^(1<<seat));
    const seed=msg.seed;
    const pressure=['Barrage','Teamfight'].includes(msg.scenario);
    if(pressure)controlled=0;
    const sides=pressure?null:['Blue','Red'].map(team=>RiftBots.create(config,team,controlled,seed));
    const roster=msg.lineup?.map(i=>game.description.champions[i]);
    game.start(seed,sides,{record:true,roster,map:pressure?msg.scenario:'Rift'})
  }
  paused=!!msg.paused;
  timing();publish({initial:true});
  if(tape&&tape.until===0){finish();return}
  arm()
}
self.onmessage=({data:m})=>{
  try{
    switch(m.op){
      case 'init':
        config=m.data;
        game=new WasmRift(m.wasm);
        if(config.tick_ms!==game.description.tick_ms)throw Error('Mismatched client and world clocks');
        post('ready',{description:game.description,practice:true});break;
      case 'start':start(m);break;
      case 'practice':{
        if(!practice||tape||paused||ended||!game?.route||m.seat!==seat)return;
        const result=game.call({op:'practice',route:game.route,seat,action:m.action});
        post('practice',{seat,action:m.action,...result});
        if(!result.error)publish();
        break;
      }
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
        if(!tape&&!practice&&m.take){
          controlled=1023^(1<<seat);
          for(const side of game.control||[]){
            side.mask=controlled;
            // The new view is published immediately, before the next decision.
            side.players.delete(seat);
          }
        }
        game.cursors[seat]=Math.floor(prior/5)===Math.floor(seat/5)?game.cursors[prior]:Number.MAX_SAFE_INTEGER;
        publish({initial:true});break;
      case 'speed':
        if(!tape)return;
        speed=[0.5,1,2,4,8,16].includes(m.value)?m.value:1;timing();arm();break;
      case 'tape':
        if(game.route&&!practice)post('tape',{tape:tape||game.tape(),seat});break;
      case 'hash':if(game.route)post('hash',{tick:game.tick,hash:game.hash()});break;
      case 'stop':clearTimeout(loop);paused=true;ended=true;practice=false;break;
    }
  }catch(e){fail(e)}
};
