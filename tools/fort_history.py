"""Diagnose structural pressure and stalled bodies in a recorded match only."""
import sys,json,hashlib
from pathlib import Path
from phase_bench import Host,order,ENGINE,SCHEMA,ALL,start_recorded,finish_recorded
from multiplay import atomic_report
from collections import Counter

def measure(file,exe=None,mechanics_check=True):
    raw=file.read_bytes()
    tape=json.loads(raw)
    actions=tape['commands']
    fort_data=json.loads((ENGINE/'content/geometry.json').read_bytes())['forts']
    with Host(1,exe) as h:
        w=start_recorded(h,tape)
        q=0
        expected={r['tick']:r['hash']for r in tape.get('checks',[])}
        recent={}; trackers={}
        prev={}
        updates=[]
        idle={'creep':0,'hero':0}
        stopped={}
        all_hits=Counter()
        extra=[]
        while w.tick<tape['until']:
            orders=[]
            while q<len(actions) and actions[q]['submitted']==w.tick:
                orders.append(order(w,actions[q]));q+=1
            second=w.tick*h.tick_ms//1000+1
            boundary=h.ticks_for_ms(second*1000)
            end=min(boundary,tape['until'])
            if q<len(actions):end=min(end,actions[q]['submitted'])
            selected=33 if end==boundary else 0
            b=h.step_ticks([w],end-w.tick,[orders],mask=selected)
            if w.tick in expected and mechanics_check:assert h.recording_digest(w)==expected[w.tick],w.tick
            if not selected:continue
            assert not b.dropped
            now={}
            for side,seat in enumerate((0,5)):
                units=b.entities(0,seat)
                all_forts={}
                for u in units:
                    if int(u['team'])!=side:continue
                    kind=SCHEMA['units'][int(u['kind'])]
                    if kind in ('Turret','Nexus','Inhibitor'):
                        site=int(u['site'])
                        now[site]=(float(u['hp']),bool(u['can_target']))
                        all_forts[int(u['id'])]=site
                        continue
                    if kind not in ('Hero','Melee','Caster','Siege','Super'):continue
                    key=(side,int(u['id']),int(u['generation']))
                    if u['hp']<=0:
                        trackers.pop(key,None)
                        continue
                    x,y=float(u['x']),float(u['y'])
                    prev_x,prev_y,at=trackers.get(key,(x,y,w.tick))
                    if (x-prev_x)**2+(y-prev_y)**2>20**2:
                        trackers[key]=(x,y,w.tick)
                    else:trackers.setdefault(key,(x,y,at))
                    recent[key]=dict(kind=kind,at=[round(x),round(y)],tick=w.tick,id=key)
                for e in b.since(0,seat):
                    tag=SCHEMA['events'][e['kind']]
                    if tag=='Hit' and e['value']>0:
                        source=(side,int(e['source']),int(e['source_generation']))
                        if source in trackers:trackers[source]=(*trackers[source][:2],int(e['tick']))
                        site=all_forts.get(int(e['target']))
                        if site is not None:all_hits[site]+=1
            for id,v in recent.items():
                if v['tick']!=w.tick or id not in trackers:continue
                n='hero' if v['kind']=='Hero' else 'creep'
                dt=(w.tick-trackers[id][2])*h.tick_ms/1000
                if dt>idle[n]:
                    idle[n]=dt
                    stopped[n]=v.copy()
            if len(now)!=30:raise RuntimeError((w.tick,len(now)))
            for i,(hp,exposed)in now.items():
                prior=prev.get(i,(hp,exposed))[0]
                if (hp<=0)!=(prior<=0):
                    updates.append(dict(tick=w.tick,site=i,kind=fort_data[i]['role'],team=fort_data[i]['team'],
                                        direction='destroyed' if hp<=0 else 'respawn',hp=hp))
            if second%30==0:
                extra.append(dict(tick=w.tick,hp=[round(now[i][0],2)for i in range(30)]))
            prev=now
        return dict(seed=tape['seed'],rules=h.rules_fingerprint,input=hashlib.sha256(raw).hexdigest(),tick=w.tick,
          hash=finish_recorded(h,w,tape,q),receipts=len(actions),forts=updates,hits=dict(all_hits),idle_s=idle,longest=stopped,samples=extra,usage=h.inspect(w))

if __name__=='__main__':
    source=Path(sys.argv[1])
    res=measure(source)
    print(res['seed'],res['idle_s'],res['longest'],len(res['forts']),res['samples'][-1],flush=True)
    atomic_report(source.parent/(source.stem+'-structures.json'),res)
