// Browser-only evidence viewer. Never loaded by the lobby or battle renderer.
async ({title,rows})=>{
  const canvas=document.createElement('canvas'),g=canvas.getContext('2d');
  const W=720,G=14,L=30,head=115;
  const h=Math.round(rows[0].height/rows[0].width*W);
  canvas.width=W*2+G+L*2;canvas.height=head+(h+52)*rows.length+24;
  g.fillStyle='#0b1520';g.fillRect(0,0,canvas.width,canvas.height);
  function text(s,x,y,size,col='#edf5ff',weight=500,align='left'){
    g.font=weight+' '+size+'px "Segoe UI","Microsoft JhengHei",sans-serif';
    g.textAlign=align;g.fillStyle=col;g.fillText(s,x,y)
  }
  text(title,L,46,30,'#f1dcab',700);
  text('3840 × 2160     /     同倍率裁切',canvas.width-L,44,17,'#a5bdcb',500,'right');
  g.fillStyle='#354554';g.fillRect(L,65,canvas.width-2*L,1);
  text('原版截圖',L,99,20,'#e3eaf4',650);
  text('Client  實際施法',L+W+G,99,20,'#8adfd7',650);
  const observations=[];
  for(const [i,r] of rows.entries()){
    const y=head+i*(h+52),left=new Image(),right=new Image();
    left.src=r.reference;right.src=r.screen;await Promise.all([left.decode(),right.decode()]);
    if(left.width!==3840||left.height!==2160||right.width!==r.width||right.height!==r.height)
      throw Error('Capture dimensions changed');
    const sx=Math.round(r.x-r.width*r.ax),sy=Math.round(r.y-r.height*r.ay);
    if(sx<0||sy<0||sx+r.width>left.width||sy+r.height>left.height)throw Error('Crop outside reference');
    g.imageSmoothingQuality='high';
    g.drawImage(left,sx,sy,r.width,r.height,L,y,W,h);
    g.drawImage(right,0,0,r.width,r.height,L+W+G,y,W,h);
    text('#'+String(r.number).padStart(2,'0')+'    '+r.label,L,y+h+28,17,'#c6d4df',600);
    text('Tick '+r.tick,canvas.width-L,y+h+28,16,'#8babbf',500,'right');
    if(r.number>10||r.mode==='shield')continue;
    // Compare the bright centre in a fixed 350x350 window. This isn't a
    // similarity score. Background and particle overlap affect the mask.
    function measure(source,x,y){
      const c=document.createElement('canvas');c.width=c.height=350;
      const ctx=c.getContext('2d');ctx.drawImage(source,x-175,y-175,350,350,0,0,350,350);
      const pixels=ctx.getImageData(0,0,350,350).data,xx=[],yy=[],rgb=[0,0,0];
      for(let j=0;j<pixels.length;j+=4){
        const a=pixels[j],b=pixels[j+1],c=pixels[j+2];
        const hit=r.number<4?c>246&&b>180&&c-a>35:
          r.number<8?a>222&&a-b>80&&c>110:a>238&&b>227&&c>207;
        if(hit){
          xx.push(j/4%350);yy.push(Math.floor(j/4/350));
          rgb[0]+=a;rgb[1]+=b;rgb[2]+=c
        }
      }
      const n=xx.length;
      if(!n)return null;
      const extent=v=>v.sort((a,b)=>a-b)[Math.floor(n*.99)]-v[Math.floor(n*.01)];
      return [n,extent(xx),extent(yy),...rgb.map(x=>Math.round(x/n))]
    }
    observations.push([r.number,measure(left,r.x,r.y),measure(right,Math.round(r.width*r.ax),Math.round(r.height*r.ay))])
  }
  return {screen:canvas.toDataURL('image/webp',.965),observations}
}
