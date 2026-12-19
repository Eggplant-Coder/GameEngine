"""Import positions and geometry from the local map pack, never its game balance or code."""
from pathlib import Path
import json, re, hashlib

dest=Path(__file__).resolve().parent
source=dest.parents[1]/'practice'/'web-lol-main'
maps=source/'public/assets/maps'
def read(p):
    return json.loads(p.read_bytes())
layout=read(maps/'rift-layout.json')
meta=read(maps/'rift-nav.json')
assert meta['output']['sha256']==hashlib.sha256((maps/'rift-nav.bin').read_bytes()).hexdigest()
obj={'version':meta['referenceVersion'],'spawns':[layout['spawns'][t] for t in ('blue','red')],
     'paths':[[p for p in next(l for l in layout['lanes'] if l['name']==lane)['points']] for lane in ('top','mid','bot')],
     'forts':[],'camps':[]}
for v in layout['turrets']+layout['structures']:
    s=v['structure']
    obj['forts'].append({'role':s['role'],'team':v['team'].title(),'lane':{'top':0,'mid':1,'bot':2,None:None}[s['lane']],'pos':v['point']})
content=source/'src/content'
for file,role in [('rift-gromp-camps','gromp'),('blue-sentinel','blue'),('red-brambleback','red'),
                  ('krug-camps','krug'),('wolf-camps','wolf'),('raptor-camps','raptor'),('scuttler','scuttle')]:
    for c in read(content/(file+'.json'))['camps']:
        members=[{'pos':m['point'],'kind':m['species']}for m in c['members']] if 'members'in c else [{'pos':c['point'],'kind':role}]
        obj['camps'].append({'id':c['id'],'members':members})
for kind,filename,pattern in [('dragon','epic-objectives.ts',r'DRAGON_PIT_POINT = '),
                              ('baron','baron.ts',r'RIFT_BARON = [\s\S]*?point: ')]:
    m=re.search(pattern+r'\{ x: (-?[\d.]+), y: (-?[\d.]+)',(content/filename).read_text(encoding='utf8'))
    obj['camps'].append({'id':kind,'members':[{'pos':{'x':float(m[1]),'y':float(m[2])},'kind':kind}]})
assert len(obj['forts'])==30 and len(obj['camps'])==16
(dest/"geometry.json").write_bytes((json.dumps(obj,indent=2)+"\n").encode())
print(obj['version'],len(obj['forts']),len(obj['camps']))
