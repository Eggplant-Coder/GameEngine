"""Reproduce the 9,921 lane fixture and measure progress, not age alone."""
from pathlib import Path
import sys,json
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'python'))
from rift import Host,ROOT,SCHEMA
field=json.loads((ROOT/'content/geometry.json').read_bytes())
with Host(1) as h:
    w=h.create([9921])[0]
    paths=field['paths'];index=[2,0,0,1,2]
    tracking={};final={}
    trough=0;worst=None;gaps=0;oldest=0;ages=[]
    for second in range(1800):
        orders=[]
        if second%15==0:
            for seat in range(10):
                p=(5818.,-5810.) if seat<5 else tuple(paths[index[seat-5]][7].values())
                orders.append(w.command(seat,'AttackMove',point=p))
        b=h.step_ticks([w],h.ticks_for_ms((second+1)*1000)-w.tick,[orders],mask=33)
        gaps+=b.dropped
        final={}
        for actor in (0,5):
            side=actor//5
            for u in b.entities(0,actor):
                name=SCHEMA['units'][int(u['kind'])]
                if u['team']!=side or name not in ('Melee','Caster','Siege','Super') or u['hp']<=0:continue
                key=(side,int(u['id']))
                pos=[float(u['x']),float(u['y'])]
                m=tracking.setdefault(key,dict(id=list(key),unit=name,born_by=w.tick,progress=w.tick,attacks=0,hits=0,last_hit=None,distance=0.,pos=pos))
                m['hp']=float(u['hp']);m['age']=(w.tick-m['born_by'])*h.tick_ms/1000
                move=sum((v-t)**2 for v,t in zip(pos,m['pos']))**.5
                if move>=20:m['progress']=w.tick
                m['distance']+=move;m['pos']=pos
                final[key]=m
            for e in b.since(0,actor):
                m=tracking.get((side,int(e['source'])))
                if m is None:continue
                kind=SCHEMA['events'][e['kind']]
                if kind=='Basic':m['attacks']+=1
                if kind=='Hit' and e['value']>0:
                    m['progress']=max(m['progress'],int(e['tick']));m['hits']+=1
                    m['last_hit']=dict(tick=int(e['tick']),target=int(e['target']),loss=float(e['value']))
        for k,m in final.items():
            idle=(w.tick-m['progress'])*h.tick_ms/1000
            if idle>trough:trough=idle;worst={**m,'tick':w.tick}
            oldest=max(oldest,m['age'])
        if int(b.results[0]['winner'])!=2**32-1:break
    survivors=[{**m,'idle_s':(w.tick-m['progress'])*h.tick_ms/1000}for m in final.values() if m['age']>=179]
    d=dict(seed=9921,tick=w.tick,rules=h.rules.hex(),winner=int(b.results[0]['winner']),alive=len(final),
           minions_tracked=len(tracking),oldest_s=oldest,longest_inactive_s=trough,worst=worst,survivors=survivors,missing=gaps)
    print(d,flush=True)
    (ROOT/'reports'/'lane-activity.json').write_text(json.dumps(d,indent=2),encoding='utf8')
    assert not gaps and trough<180
