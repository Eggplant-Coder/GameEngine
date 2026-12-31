"""Secondary B/C check when full-run medians are close.

Rotate which host goes first on each step. Hosts are synchronous, so
there is still only one simulation request in progress. No model or GPU.
"""
import argparse
from contextlib import ExitStack
import json
from pathlib import Path

import numpy as np

from trusted_bench import Arm, Reference, load_cases, NAMES


def run(args):
    cases=load_cases(args.cases,args.tapes,32,3200)
    ref=Reference(json.loads((args.old/'play/player-data.json').read_bytes()))
    report={}
    for name,n,seats in [('12top12',12,(1,6)), ('32blue12',32,tuple(range(5))),
                         ('32top12',32,(1,6)), ('32all12',32,tuple(range(10)))]:
        args.seats=seats
        rows=[]
        for cycle in range(3):
            with ExitStack() as stack:
                arms={k: Arm(args,k,stack,cases[:n],None,None,ref) for k in 'BC'}
                for i in range(1,801):
                    order='BC' if (i+cycle)%2 else 'CB'
                    samples={k:arms[k].step(i,None,600)[0] for k in order}
                    if i <= 600:
                        continue
                    for key in NAMES:
                        assert np.array_equal(getattr(samples['B'],key),getattr(samples['C'],key)),key
                    row=dict(cycle=cycle+1,step=i,order=order)
                    for k,arm in arms.items():
                        for phase in ('step_ms','ready_ms','cache_ms','observe_ms'):
                            row[k+'_'+phase]=arm.rows[-1][phase]
                    rows.append(row)
                hashes=[[arm.h.recording_digest(w) for w in arm.ws] for arm in arms.values()]
                assert hashes[0]==hashes[1]
        def delta(values):
            return np.array([row['B_ready_ms']-row['C_ready_ms'] for row in values])
        diff=delta(rows)
        paired=dict(B=float(np.median([r['B_ready_ms'] for r in rows])),
                    C=float(np.median([r['C_ready_ms'] for r in rows])),
                    delta=float(np.median(diff)),faster=float(np.mean(diff>0)),
                    per_cycle=[float(np.median(delta(rows[j:j+200]))) for j in (0,200,400)])
        report[name]=dict(stats=paired,rows=rows)
        print(name,paired,flush=True)
        args.out.write_text(json.dumps(report,separators=(',',':')),encoding='utf8')


if __name__=='__main__':
    p=argparse.ArgumentParser()
    for k in ('old','new','cases','tapes','out'):
        p.add_argument('--'+k,type=Path,required=True)
    p.set_defaults(threads=12)
    run(p.parse_args())
