"""Compare all 15 ordinary attacks with one shared, confirmed lane payout."""
import argparse
import base64
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from record_world import soundtrack
from record_roster import FFMPEG, encode
from world_browser import ready, launch, sync_playwright, DEST

# Fixed-seed contact samples for framing only. Independently verify the real
# events before accepting a recording. All observations and cues are from JS.
FRAMES_PER_HERO=180  # Include the entire 1.69 s gold tail before the next action.
FRAMING=[
    ('Ashe',54),('Garen',34),('MasterYi',36),('Ahri',54),('Leona',52),
    ('Ezreal',54),('Darius',102),('Vi',36),('Lux',53),('Morgana',52),
    ('Nasus',35),('Amumu',103),('Kassadin',55),('Blitzcrank',39),('Veigar',108)
]
PROBE="""cfg=>{
 const ex=WorldReview.lastHits(1,cfg.hero,1),start=cfg.hit-27;
 const v=RiftTest.view,c=document.createElement('canvas'),ctx=c.getContext('2d');
 const actor=RiftHUD.champions.find(h=>h.key===cfg.hero.toLowerCase());
 c.width=1024;c.height=576;
 for(let t=1;t<start;t++)ex.feed(t);
 let cursor=0,poster='';
 function next(n,images=true){
   const frames=[];
   while(n--){
     const at=start+cursor*1000/(60*RiftContent.tick_ms);
     ex.feed(at);
     if(images){
       const w=v.world.width*1035/1920,h=w*9/16;
       for(const layer of [v.world,v.glass])ctx.drawImage(layer,(layer.width-w)*.5,(layer.height-h)*.5,w,h,0,0,c.width,c.height);
       const bg=ctx.createLinearGradient(0,0,368,0);
       bg.addColorStop(0,'#06121dec');bg.addColorStop(1,'#06121d00');
       ctx.fillStyle=bg;ctx.fillRect(0,0,368,70);
       ctx.fillStyle='#e3c588';ctx.fillRect(19,19,3,32);
       ctx.font='bold 24px "Microsoft JhengHei",sans-serif';ctx.fillStyle='#fff4df';
       ctx.fillText(actor.cn,35,43);
       ctx.font='bold 16px "Segoe UI",sans-serif';ctx.fillStyle='#d3e5eb';
       ctx.fillText(String(cfg.position).padStart(2,'0')+'  /  15',173,41);
       if(cursor===64)poster=c.toDataURL('image/webp',.94).split(',')[1];
       frames.push(c.toDataURL('image/jpeg',.95).split(',')[1])
     }
     cursor++
   }
   return frames
 }
 window.motionProbe={next,report:()=>({result:ex.report(),poster,start})}
}"""


def record(work, check):
    records=[];cues=[]
    with sync_playwright() as pw:
        b=launch(pw)
        try:
            for i,(hero,hit) in enumerate(FRAMING):
                if i in [0,10]:
                    if i:p.close()
                    p,errors=ready(b,preview=i==10)
                p.evaluate(PROBE,dict(hero=hero,position=i+1,hit=hit))
                if check:p.evaluate('n=>motionProbe.next(n,false)',FRAMES_PER_HERO)
                else:encode(p,dict(slug=hero,frames=FRAMES_PER_HERO),work)
                info=p.evaluate('motionProbe.report()')
                if errors:raise RuntimeError(errors)
                result=info['result']
                profile=p.evaluate('hero=>RiftAttackSounds[hero]',hero)
                coins=[e for e in result['cues'] if e['asset']=='last-hit/gold.wav']
                swing=[e for e in result['cues'] if e['asset'] in profile['release']]
                impact=[e for e in result['cues'] if e['asset'] in profile['impact']]
                assert len(swing)==len(impact)==len(coins)==len(result['rewards'])==1,(hero,result)
                payout=result['rewards'][0]
                assert payout['tick']==hit and payout['gold']>0,(hero,result)
                assert swing[0]['at']<=impact[0]['at']==coins[0]['at']==payout['shown'],result
                if hero=='Ahri':
                    fade=swing[0]['fade']
                    assert fade['ms']==100 and abs(fade['after']-(impact[0]['at']-swing[0]['at'])*33)<.01,result
                assert 'fade' not in impact[0] and 'fade' not in coins[0],result
                assert coins[0]['level']==.085 and all(c['at']>=info['start'] for c in result['cues']),result
                records.append(result)
                print(hero,'attack',round(swing[0]['at'],2),'hit and coin',round(impact[0]['at'],2),flush=True)
                if hero=='Ahri' and not check:
                    # Same video frames and source cues as the full comparison.
                    local=[dict(c,at=c['at']-info['start']) for c in result['cues']]
                    soundtrack(work/'motion/Ahri.mp4',work/'ahri-attack.mp4',
                               dict(pre=0,frames=FRAMES_PER_HERO,fps=60),dict(cues=local))
                for cue in result['cues']:
                    cues.append(dict(cue,at=i*FRAMES_PER_HERO*1000/(60*33)+cue['at']-info['start']))
                if not check and not i:(work/'attacks.webp').write_bytes(base64.b64decode(info['poster']))
        finally:b.close()
    if check:return
    playlist=work/'input.txt'
    playlist.write_text(''.join(f"file 'motion/{hero}.mp4'\n" for hero,_ in FRAMING),encoding='utf8')
    raw=work/'joined.mp4'
    subprocess.run([str(FFMPEG),'-hide_banner','-loglevel','error','-f','concat','-safe','1','-i',str(playlist),
                    '-c','copy','-an',str(raw)],check=True,creationflags=subprocess.CREATE_NO_WINDOW)
    soundtrack(raw,work/'attacks.mp4',dict(pre=0,frames=len(FRAMING)*FRAMES_PER_HERO,fps=60),dict(cues=cues))
    (work/'attacks.json').write_bytes((json.dumps(records,indent=1)+'\n').encode())
    for suffix in ['.webp','.mp4','.json']:
        name='attacks'+suffix
        (work/name).replace(DEST/name)
    (work/'ahri-attack.mp4').replace(DEST/'ahri-attack.mp4')


if __name__=='__main__':
    ap=argparse.ArgumentParser()
    ap.add_argument('--check',action='store_true')
    args=ap.parse_args()
    with TemporaryDirectory(prefix='attack-render-',dir=DEST)as tmp:
        work=Path(tmp)
        (work/'motion').mkdir()
        record(work,args.check)
