"""Find the first development replay containing the specified objective fight.

Only scene presence is used to select a workload. No throughput statistic,
winner or holdout recording is used. Probes are never performance results.
"""
from pathlib import Path
import json,hashlib,argparse
from phase_bench import profile,ENGINE
from multiplay import atomic_report

def main():
    opts=argparse.ArgumentParser()
    opts.add_argument('--dev',default='v3-dev')
    opt=opts.parse_args()
    if not opt.dev.replace('-','').isalnum():opts.error('invalid tape directory')
    folder=ENGINE/'reports'
    declaration=json.loads((folder/opt.dev/'declaration.json').read_bytes())
    assert declaration['seeds']==list(range(7001,7021))
    report=dict(rules=declaration['version']['rules'],set=opt.dev,accepted=None,probes=[])
    for seed in declaration['seeds']:
        source=folder/opt.dev/f'{seed}.rift'
        raw=source.read_bytes()
        tape=json.loads(raw)
        if opt.dev=='v1-dev' and seed==7001 and (folder/'v1-phase-probe.json').is_file():
            result=json.loads((folder/'v1-phase-probe.json').read_bytes())[0]
        else:
            result=profile(tape)
        assert result['seed']==seed and result['rules']==report['rules'] and result['hash']==tape['hash']
        ticks=(result['contested'] or {}).get('ticks',0)
        report['probes'].append(dict(seed=seed,objective_ticks=ticks,input=hashlib.sha256(raw).hexdigest(),state=result['hash']))
        if ticks:report['accepted']=seed
        atomic_report(folder/'phase-selection.json',report)
        print(seed,'objective ticks',ticks,flush=True)
        if ticks:break
    if not report['accepted']:raise SystemExit('The scene did not occur in development replays')
if __name__=='__main__':main()
