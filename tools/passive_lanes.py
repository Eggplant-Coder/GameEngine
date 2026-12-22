"""Measure lane pressure without player orders on the supplied geometry.

Pair the original and team-swapped rosters. No seat logic runs. Geometry
and object IDs are intentionally those of the normal Rift rather than mirrored.
"""
from pathlib import Path
import sys,json
ENG=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ENG/'python'))
from multiplay import atomic_report
from rift import Host,SCHEMA
def inspect(frame,index,layout):
    rows=[]
    for side in (0,1):
        # Own units are observable including disabled buildings.
        units=frame.entities(index,5*side)
        owned=[u for u in units if int(u['team'])==side]
        towers=[];creeps=[0,0,0]
        for u in owned:
            kind=SCHEMA['units'][int(u['kind'])]
            if kind=='Turret':
                f=layout[int(u['site'])]
                if f['role']=='outer-turret':
                    towers.append((f['lane'],round(float(u['hp']),2)))
            elif kind in ('Melee','Caster','Siege','Super') and u['hp']>0:creeps[u['lane']]+=1
        rows.append(dict(outer_hp=[v[1]for v in sorted(towers)],lane_creeps=creeps))
    return rows
def main():
    with Host(4) as h:
        seeds=list(range(9901,9905))
        worlds=h.create(seeds)+h.create(seeds,roster=list(range(5,10))+list(range(5)))
        geometry=json.loads((ENG/'content/geometry.json').read_bytes())
        recorded=[];cursor=[0,0];slow=[];regular=0
        for seconds in range(2,601,2):
            until=h.ticks_for_ms(seconds*1000)
            batch=h.step_ticks(worlds,until-worlds[0].tick,mask=33)
            assert all(w.tick==until for w in worlds) and not batch.dropped,(seconds,batch.dropped,[w.tick for w in worlds])
            regular+=batch.dropped
            if seconds%30:continue
            # An intentionally very late frame read uses its own consumer
            # cursor without disturbing either team or the regular reader.
            for k in (0,1):
                f=h.render(worlds[0],5*k,cursor[k])
                end=f['next_event']-1
                gap=max(0,f['first_event']-1-cursor[k])
                assert end-cursor[k]==gap+len(f['events'])
                slow.append(dict(second=seconds,side=k,available=len(f['events']),gap=gap))
                cursor[k]=end
            entries=[inspect(batch,i,geometry['forts'])for i in range(8)]
            recorded.append(dict(sec=seconds,worlds=entries))
        report=dict(seeds=seeds,rules=h.rules.hex(),pid=h.pid,samples=recorded,orders=0)
        report.update(regular_read_seconds=2,regular_gaps=regular,delayed_read_seconds=30,
            delayed_gaps=sum(s['gap'] for s in slow),delayed_frames=slow)
        report['roster_pairs_equal']=all(sample['worlds'][:4]==sample['worlds'][4:]for sample in recorded)
        print('event gaps at 2s and 30s',regular,report['delayed_gaps'])
        print('swapping the idle seats did not change pressure:',report['roster_pairs_equal'])
        for row in recorded[::4]+recorded[-1:]:print(row['sec'],row['worlds'][0],flush=True)
        atomic_report(ENG/'reports/passive-lanes.json',report)
if __name__=='__main__':main()
