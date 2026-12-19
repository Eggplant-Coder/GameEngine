"""Compare two complete, declared runs without changing any recording."""
import sys
import json
import hashlib
from pathlib import Path

def read(p):return json.loads(p.read_bytes())
def fingerprint(payload):
    raw=json.dumps(payload,separators=(',',':'),sort_keys=True,allow_nan=False).encode('utf8')
    return hashlib.sha256(raw).hexdigest()
def compare(a,b):
    previous=read(a/'declaration.json')
    current=read(b/'declaration.json')
    if previous['seeds']!=current['seeds'] or previous['input']!=current['input']:
        raise ValueError('Mismatch in predeclared samples')
    for tag in ('adapter','decisions','offline clock','test'):
        if previous['version']['files'][tag]!=current['version']['files'][tag]:
            raise ValueError('Different command producer '+tag)
    report=dict(previous=previous['version']['rules'],current=current['version']['rules'],
                samples=len(previous['seeds']),results=[])
    first={v['seed']:v for v in read(a/'native.json')['results']}
    second={v['seed']:v for v in read(b/'native.json')['results']}
    for seed in current['seeds']:
        one,two=read(a/f'{seed}.rift'),read(b/f'{seed}.rift')
        x,y=first[seed],second[seed]
        commands=fingerprint(one['commands'])
        acts_equal=commands==fingerprint(two['commands'])
        fields=('tick','winner','nexus_event','truncated','hits','contact_sha256','summary','commands')
        different=[k for k in fields if k not in x or x[k]!=y.get(k)]
        row=dict(seed=seed,commands_sha256=commands,inputs_equal=acts_equal,different_fields=different)
        if not acts_equal:
            n=next((k for k,(p,q) in enumerate(zip(one['commands'],two['commands']))if p!=q),min(len(one['commands']),len(two['commands'])))
            row.update(index=n,first=one['commands'][n:n+1],second=two['commands'][n:n+1])
        report['results'].append(row)
    report['equal']=sum(1 for r in report['results']if r['inputs_equal'] and not r['different_fields'])
    return report
if __name__=='__main__':
    prior,after=map(Path,sys.argv[1:3])
    out=compare(prior,after)
    (after/'comparison.json').write_text(json.dumps(out,indent=2)+'\n',encoding='utf8')
    print(out['previous'][:12],out['current'][:12],out['equal'],'identical inputs, hits, winners and end states of',out['samples'])
    if out['equal']!=out['samples']:raise SystemExit(1)
