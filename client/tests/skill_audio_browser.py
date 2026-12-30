"""Verify the real playback nodes. Optionally refresh the gallery event log."""
import argparse
import json
from pathlib import Path
from roster_browser import OUT, ready, launch, sync_playwright
from five_browser import DEST, ready as five_ready

HERE=Path(__file__).resolve().parent
SHARED={'ashe-p','ezreal-p','morgana-p','nasus-p','amumu-p','kassadin-p','veigar-p'}


def verify(scene,row):
    slug=scene['slug']
    assert slug==row['hero'].lower()+'-'+row['slot'].lower()
    played=[x[0] for x in row['played']]
    assert all(0<vol<1 for name,mid,vol in row['played']),(slug,row['played'])
    wanted=[c for ms,c in row['logs'] if c.get('slot')==row['slot']]
    clips=[c['event'] for c in wanted if c['op']=='play']
    links=[c['event'] for c in wanted if c['op']=='link']
    failed=set(clips)-set(played)
    assert not failed,(slug,failed,row['logs'])
    if slug in SHARED:
        assert links,(slug,links,clips)
        if slug=='ashe-p':
            assert clips==['AsheBasicAttack_OnHit'] and played.count(clips[0])==1
            assert not any(c.get('path','').startswith('attacks/ashe-impact-') for _,c in row['logs'])
        elif slug in ('nasus-p','amumu-p'):
            assert not clips and any(c.get('path','').startswith('attacks/'+slug[:-2]+'-impact-')
                                     for _,c in row['logs']),row
        else:assert not clips and set(links)<=set(played),(slug,links,played)
    else:assert clips,(slug,row['logs'])
    if slug=='ahri-q':
        assert clips==['AhriQ_OnCast','AhriQMissile_OnMissileLaunch','AhriQDamage_hit',
                       'AhriQReturnMissile_OnMissileLaunch','AhriQReturnDamage_hit',
                       'AhriQReturnMissile_buffdeactivate'],clips
    if slug=='ahri-r':assert clips.count('AhriR_OnCast')==3,clips
    if slug=='darius-r':
        assert clips.count('DariusExecute_OnHit')==2 and clips.count('DariusExecute_hit_kill')==1,clips
    if slug=='leona-w':assert 'LeonaSolarBarrier_hitwhiff' not in clips and 'LeonaSolarBarrier_hit' in clips
    if slug=='vi-r':assert 'ViRDunkTarget_land' in clips
    if slug=='lux-w':assert len([k for k in clips if 'Shield' in k])==4,clips
    if slug=='lux-e':assert clips.count('LuxLightStrikeKugel_hit')==1,clips
    if slug=='morgana-r':assert clips.count('MorganaR_detonate')==1,clips
    if slug=='nasus-q':assert clips.count('NasusQAttack_OnHit')==1,clips
    if slug=='amumu-w':assert clips==['AuraofDespair_OnBuffActivate','AuraofDespair_OnBuffDeactivate'],clips
    if slug=='kassadin-q':assert 'NullLance_OnBuffDeactivate' in clips,clips
    if slug=='blitzcrank-r':assert clips.count('StaticField_hit')==2,clips
    if slug=='veigar-q':assert clips.count('VeigarBalefulStrikeMis_OnHit')==2,clips


def run(browser,write,five):
    out=DEST if five else OUT
    p,errors=(five_ready if five else ready)(browser,2560,1440)
    p.add_script_tag(path=str(out/'motion-data.js'))
    motion=p.evaluate('motions')
    assert len(motion)==(25 if five else 50)
    code=(HERE/'skill_audio_probe.js').read_text('utf8')
    rows={}
    for cfg in motion:
        row=p.evaluate(code,dict(cfg,five=five))
        assert not errors,errors
        verify(cfg,row)
        print(cfg['slug'],len(row['played']),'WEM voices','linked' if cfg['slug'] in SHARED else 'dedicated',flush=True)
        rows[cfg['slug']]=dict(hero=row['hero'],logs=row['logs'])
    summary=p.evaluate("""()=>{
      const {latency,...r}=RiftSpellAudio.stats();
      return r
    }""")
    print(summary,flush=True)
    assert summary['loaded']==626 and summary['errors']==0 and not summary['worker']
    assert 0<summary['packedBytes']<13*1024*1024
    assert summary['peakBytes']<=summary['limit'] and not summary['voices']
    if write:
        output='globalThis.RiftSkillReview='+json.dumps(rows,separators=(',',':'))+';\n'
        (out/'audio-cues.js').write_bytes(output.encode('utf8'))
    p.close()


if __name__=='__main__':
    ap=argparse.ArgumentParser()
    ap.add_argument('--write',action='store_true',help='Update local video playback cues')
    ap.add_argument('--five',action='store_true',help='Only run the additional five champions')
    args=ap.parse_args()
    with sync_playwright()as pw:
        b=launch(pw)
        try:
            if not args.five:run(b,args.write,False)
            run(b,args.write,True)
        finally:b.close()
