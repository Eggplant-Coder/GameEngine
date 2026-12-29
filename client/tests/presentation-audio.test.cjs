// Validate the browser audio calls without speakers or access to audio assets.
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {readFileSync}=require('node:fs');
const {join}=require('node:path');
const {runInNewContext}=require('node:vm');
const source=readFileSync(join(__dirname,'../audio.js'),'utf8');
const id={slot:1,generation:1},focus={x:0,y:0};
const cue=(kind,tick=15)=>({id:tick,source:id,tick,kind});
const frame=(tick,...events)=>({tick,me:{id},units:[{id,pos:focus,champion:'Garen'}],events});
function audio(){
  const played=[],tones=[];
  const param={setValueAtTime(){},exponentialRampToValueAtTime(){},linearRampToValueAtTime(){}};
  const context={
    state:'suspended',currentTime:0,
    async resume(){this.state='running'},async suspend(){this.state='suspended'},
    createGain(){return {gain:param,connect(){}}},
    createOscillator(){
      const osc={frequency:param,connect(){},start(){},stop(){},disconnect(){this.closed=true}};
      tones.push(osc);return osc
    }
  };
  class Audio{
    constructor(path){this.path=path;this.calls=0;played.push(this)}
    async play(){this.paused=false;this.calls++}
    pause(){this.paused=true}
  }
  const sound=runInNewContext(source+'\nLocalSound',{
    Audio,AudioContext:class {constructor(){return context}},RiftContent:{tick_ms:33}
  });
  sound.toggle({setAttribute(){}});
  return {sound,context,played,tones}
}

test('only a fresh visible release plays audio, no attack on windup, stale or recycled ID',()=>{
  const {sound,played}=audio();
  sound.frame(frame(15,cue('Basic')),focus);
  sound.frame(frame(17,cue('BasicRelease')),focus);
  sound.frame(frame(18,{...cue('BasicRelease',18),source:{...id,generation:2}}),focus);
  assert.equal(played.length,0);
  sound.frame(frame(19.25,cue('BasicRelease',19)),focus);
  assert.equal(played.length,1);
  assert.match(played[0].path,/garen-aa/);
});

test('a playing clip and last hit chime follow pause, speed and match reset',()=>{
  const {sound,context,played,tones}=audio();
  sound.frame(frame(15,cue('BasicRelease'),cue('LastHit')),focus);
  assert.equal(tones.length,1);
  sound.frame(frame(15),focus,true);
  assert.ok(played[0].paused);
  assert.equal(context.state,'suspended');
  sound.frame(frame(15),focus,false,2);
  sound.frame(frame(16),focus,false,2);
  assert.equal(context.state,'running');
  assert.equal(played[0].calls,2);
  assert.equal(played[0].playbackRate,2);
  sound.reset();
  assert.ok(played[0].paused&&tones[0].closed);
  sound.frame(frame(0),focus);
  assert.equal(played[0].calls,2);
});
