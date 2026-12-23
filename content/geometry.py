"""Import positions and geometry from the local map pack, never its game balance or code."""
from pathlib import Path
import json, sys, hashlib

dest=Path(__file__).resolve().parent
maps=dest.parent/'client/assets/maps'
def read(p):
    return json.loads(p.read_bytes())
layout=read(maps/'rift-layout.json')
meta=read(maps/'rift-nav.json')
assert meta['output']['sha256']==hashlib.sha256((maps/'rift-nav.bin').read_bytes()).hexdigest()
teams=('blue','red')
lanes=[next(l for l in layout['lanes'] if l['name']==name) for name in ('top','mid','bot')]
obj={'version':meta['referenceVersion'],'spawns':[layout['spawns'][t] for t in teams],
     'minion_spawns':[[lane['spawns'][t] for lane in lanes] for t in teams],
     'paths':[lane['points'] for lane in lanes],
     'forts':[],'camps':[]}
for v in layout['turrets']+layout['structures']:
    s=v['structure']
    obj['forts'].append({'role':s['role'],'team':v['team'].title(),'lane':{'top':0,'mid':1,'bot':2,None:None}[s['lane']],'pos':v['point']})
obj['camps']=read(maps/'rift-camps.json')
if len(obj['forts'])!=30 or len(obj['camps'])!=16 or len({c['id'] for c in obj['camps']})!=16:
    raise ValueError('Expected 30 structures and 16 distinct camps')
for camp in obj['camps']:
    if not camp['members'] or any(not m['kind'] or not all(-7425 <= m['pos'][axis] <= 7425 for axis in ('x','y')) for m in camp['members']):
        raise ValueError(f"Invalid camp {camp['id']}")
target=dest/'geometry.json'
payload=(json.dumps(obj,indent=2)+"\n").encode()
if '--check' in sys.argv:
    if not target.exists() or payload!=target.read_bytes():
        raise SystemExit('Map data changed. Run python content/geometry.py before building.')
elif not target.exists() or payload!=target.read_bytes():
    target.write_bytes(payload)
print(obj['version'],len(obj['forts']),'forts',len(obj['camps']),'camps')
