()=>{
 const canvas=document.createElement('canvas'),ctx=canvas.getContext('2d',{alpha:false});
 canvas.width=1024;canvas.height=576;
 const ms=RiftContent.tick_ms;
 let config,trial,cursor;
 function all(){
  return RosterScenes.rows.flatMap(([name,cn,d,frames],i)=>frames.map((times,key)=>{
    const slug=name.toLowerCase()+'-'+'pqwer'[key];
    const shift=slug==='ashe-q'?143:0;
    const start=Math.max(0,times[0]+shift-20);
    const tail={'garen-e':104,'lux-w':59,'masteryi-w':83,'morgana-r':125,'vi-r':72,'leona-w':116,'darius-r':207,
      'lux-e':77,'ahri-q':68,'ahri-e':52,'leona-p':65,'vi-w':119,'ezreal-w':66,'lux-p':68}[slug]||0;
    const end=Math.max(start+50,times.at(-1)+shift+15,tail);
    return {seat:i,key,slug,start,end,pre:start?4:15,frames:Math.ceil((end-start)*ms*.06)+(start?4:15)}
  }))
 }
 function start(options){
   config=options;cursor=0;
   trial=RosterReview.start(options.seat,options.key);
   for(let n=1;n<options.start;n+=4)trial.feed(n)
 }
 function next(n){
   const frames=[];
   while(n--){
     const at=config.start+Math.max(0,cursor++-config.pre)*1000/(60*ms);
     trial.feed(at);
     RosterReview.frame(ctx,0,0,canvas.width,canvas.height,RosterReview.crop(trial.scene));
     frames.push(canvas.toDataURL('image/jpeg',.949).split(',')[1])
   }
   // The 60 Hz capture crosses deaths on sub-tick frames. Validate both
   // landings on that exact timeline before the encoder replaces the clip.
   if(cursor===config.frames&&config.slug==='darius-r')trial.report();
   return frames
 }
 window.motionProbe={all,start,next}
}
