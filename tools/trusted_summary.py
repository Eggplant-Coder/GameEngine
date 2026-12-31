"""Aggregate completed A/B/C sweeps only. Preserve individual rows and run medians."""
import csv
import json
from pathlib import Path
import sys
import numpy as np
from trusted_sweep import CASES

ARM = {'A':'2.2 dictionary', 'B':'2.2 NumPy', 'C':'3.0 Matrix'}
STATS = {'mean':np.mean,'p50':np.median,'p95':lambda a:np.percentile(a,95)}
REPORT = ('ready_ms','input_ms','total_ms')
TIMES = {'ready_ms':'觀測可用','input_ms':'模型輸入','total_ms':'含計分和 GPU'}


def save(path,rows):
    with path.open('w',encoding='utf8',newline='') as f:
        w=csv.DictWriter(f,fieldnames=list(dict.fromkeys(k for row in rows for k in row)))
        w.writeheader()
        w.writerows(rows)


def summarize(dest):
    details, timings, reports, ratios, merge = [], [], [], [], []
    for scenario,(n,threads,seats) in CASES.items():
        reference=None
        path=lambda cycle,arm:dest/f'{scenario}-{cycle}-{arm}.json'
        if not all(path(i,arm).exists() for arm in 'ABC' for i in (1,2,3)):
            continue
        metrics={}
        for arm in 'ABC':
            samples=[]
            runs=[]
            for cycle in range(1,4):
                record=json.loads(path(cycle,arm).read_bytes())
                m=record['meta']
                assert (m['threads'],m['worlds'],m['seats'])==(threads,n,list(map(int,seats.split(','))))
                for k in ('fingerprint','counts','score','checkpoint','replay','actions','steps','warm'):
                    assert reference is None or m.get(k)==reference.get(k), (scenario,arm,k)
                reference=m
                base=dict(scenario=scenario,arm=arm,round=cycle,worlds=n,seats=seats,workers=threads)
                values=record['rows']
                assert len(values)==m['steps'] and all(row['ipc']==1 for row in values)
                samples.extend(values)
                details.extend(dict(**base,**r) for r in values)
                runs.append(dict(**base,**m['memory'],gpu_peak=m.get('gpu_peak'),
                                 **dict(zip(('encoding_p50','encoding_p95','encoding_p99'),
                                            record['encode_quantiles_ms'],strict=True))))
                if arm=='C':
                    merge.append(dict(**base, warm_growth=record['warmup_growth'],
                        measured_growth=sum(bool(r['capacity']>r['previous']) for r in values),
                        peak_capacity=max(r['capacity'] for r in values),
                        **{k+'_'+q:float(func([r[k] for r in values]))
                           for q,func in STATS.items()
                           for k in ('offset_ms','prepare_ms','write_ms','merge_ms','workers_ms','rx')}))
                for k in REPORT:
                    if k in values[0]:
                        runs[-1][k+'_p50']=float(np.median([r[k] for r in values]))
            timings.extend(runs)
            fields=[k for k in samples[0] if k.endswith('_ms') or k in ('tx','rx','ipc','units','shots','areas','events')]
            metrics[arm]={key:{q:float(func([r[key] for r in samples])) for q,func in STATS.items()} for key in fields}
            for key,stats in metrics[arm].items():
                summary=dict(scenario=scenario,arm=arm,worlds=n,seats=seats,threads=threads,metric=key,**stats)
                if key in REPORT:
                    summary['round_p50']='/'.join(f"{run[key+'_p50']:.4f}" for run in runs)
                    summary['world_ticks_s']=4000*n/stats['mean']
                    summary['views_s']=1000*samples[0]['views']/stats['mean']
                reports.append(summary)
        for key in REPORT:
            if key not in metrics['A']:
                continue
            for q in STATS:
                a,b,c=[metrics[arm][key][q] for arm in 'ABC']
                ratios.append(dict(scenario=scenario,worlds=n,seats=seats,workers=threads,metric=key,
                           statistic=q,A=a,B=b,C=c,saved_ms=a-c,relative=(a-c)/a,speedup=a/c,over_numpy=b/c))
    if not details:
        return
    for name,data in [('runs',timings),('all_steps',details),('summary',reports),('ratios',ratios),('merge',merge)]:
        save(dest/(name+'.csv'),data)
    rows=['| 場景 | 計時終點 | A | B | C | A − C | 減少 | A ÷ C | B ÷ C |',
          '| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |']
    for v in ratios:
        if v['statistic']!='p50':
            continue
        rows.append('| {scenario} | {label} | {A:.3f} | {B:.3f} | {C:.3f} | {saved_ms:.3f} | '
                    '{relative:.1%} | {speedup:.2f}× | {over_numpy:.2f}× |'.format(**v,label=TIMES[v['metric']]))
    (dest/'medians.md').write_text('\n'.join(rows)+'\n', encoding='utf8')
    print(len(ratios),'comparisons from',len(timings),'runs and',len(details),'timed steps')


if __name__=='__main__':
    summarize(Path(sys.argv[1]))
