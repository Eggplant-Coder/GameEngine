() => {
  const canvas=document.createElement('canvas'),ctx=canvas.getContext('2d',{alpha:false});
  canvas.width=1024;canvas.height=576;
  const ms=RiftContent.tick_ms;
  let config,trial,cursor;
  const tail={'nasus-e':92,'nasus-r':89,'amumu-w':63,'amumu-r':79,'kassadin-q':60,
    'blitzcrank-p':150,'blitzcrank-w':176,'blitzcrank-r':114,'veigar-e':122,'veigar-w':64};
  function all(){
    return FiveScenes.rows.flatMap(([name,distances,frames],i)=>frames.map((times,key)=>{
      const slug=name.toLowerCase()+'-'+'pqwer'[key],start=Math.max(0,times[0]-23);
      const end=Math.max(start+48,times.at(-1)+16,tail[slug]||0),pre=start?4:15;
      return {seat:i,key,slug,start,end,pre,frames:Math.ceil((end-start)*ms*.06)+pre}
    }))
  }
  function start(options){
    config=options;cursor=0;
    trial=FiveReview.trial(options.seat,options.key);
    for(let n=1;n<options.start;n++)trial.feed(n)
  }
  function next(n){
    const frames=[];
    while(n--){
      const at=config.start+Math.max(0,cursor++-config.pre)*1000/(60*ms);
      trial.feed(at);
      FiveReview.capture(ctx,0,0,canvas.width,canvas.height,trial.width);
      frames.push(canvas.toDataURL('image/jpeg',.95).split(',')[1])
    }
    if(cursor===config.frames)trial.report();
    return frames
  }
  window.motionProbe={all,start,next}
}
