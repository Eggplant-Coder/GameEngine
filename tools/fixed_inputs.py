"""Generate complete input *tapes* before a match exists.

No observation or simulation is imported by this generator. The script uses
both teams' authored lane points, fixed opening purchases, skill requests,
ability casts and attack-move. Wins, health and timeouts are not inputs.
"""
import hashlib,json,random
from pathlib import Path
ENGINE=Path(__file__).resolve().parents[1]
MAP=json.loads((ENGINE/'content/geometry.json').read_bytes())
CAP=216000
# Bottom, top, jungle, mid, support. The opponent has the same three lane split.
LANES=(2,0,1,1,2)
# Existing in-game slots only, mirrored basic standing inputs per role.
SKILL=('W','E','E','Q','W','Q','Q','E','E','W')
PURCHASE=(1055,1055,1103,1056,1054,1055,1055,1103,1056,1056)
def build(seed):
    rng=random.Random(seed)
    orders=[]
    def emit(t,seat,kind):
        if 0<=t<CAP:
            orders.append(dict(submitted=t,tick=t,seat=seat,kind=kind))
    gather=60*rng.randrange(420,721)
    for i in range(10):
        red=i>=5
        lane=MAP['paths'][LANES[i%5]]
        path=list(reversed(lane)) if red else lane
        nexus=next(s['pos'] for s in MAP['forts'] if s['role']=='nexus' and s['team']==('Blue' if red else 'Red'))
        primary=SKILL[i]
        emit(0,i,{'Buy':PURCHASE[i]})
        emit(0,i,{'Learn':primary})
        phase=rng.randrange(1,90)
        emit(phase,i,{'Move':path[4]})
        # Fixed point, fixed clock. Commands that land during death or
        # recovery follow normal rejection rules; no state-aware retries.
        period=60*rng.randrange(10,16)
        for t in range(phase+60*16,CAP,period):
            destination=path[len(path)//2+2] if t<gather else nexus
            emit(t,i,{'AttackMove':destination})
            emit(t+245,i,{'Cast':{'slot':primary,'point':nexus,'target':None}})
        for t in range(phase+120*60,CAP,135*60):
            emit(t,i,{'Learn':primary})
        for minute,item in ((6,1001),(13,1037 if i%5 not in (3,4) else 1026),(23,1038 if i%5 not in (3,4) else 1058)):
            emit(3600*minute+phase,i,{'Buy':item})
    orders.sort(key=lambda c:(c['tick'],c['seat']))
    seq=[0]*10
    for c in orders:
        i=c['seat'];seq[i]+=1;c['seq']=seq[i]
    return dict(version=1,seed=seed,commands=orders,until=CAP)
def generate(folder,seeds):
    folder.mkdir(exist_ok=True,parents=True)
    names=[]
    for seed in seeds:
        tape=build(seed)
        p=folder/f'{seed}.rift'
        p.write_text(json.dumps(tape,separators=(',',':')),encoding='utf8');names.append(p)
    return names
