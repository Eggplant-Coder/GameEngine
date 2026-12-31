"""Compatibility gate between frozen native pairs. No trainer imports."""
import argparse
import json
from pathlib import Path
import subprocess

from trusted_bench import packages


def main(old,new,samples,out):
    left, _ = packages(old, 'old_engine')
    right, _ = packages(new, 'new_engine')
    assert (left.VERSION,right.VERSION)==((2,2),(3,0))
    report = {}
    for name,client,root in (('old_python_new_exe',left,new),('new_python_old_exe',right,old)):
        try:
            with client.Host(1,root/'play/sim-host.exe'):
                raise AssertionError('incompatible hello accepted')
        except client.EngineError as exc:
            report[name] = str(exc)
    assert '3.0' in report['new_python_old_exe'] and '2.2' in report['new_python_old_exe']
    recorded = (samples/'baseline.lrp').read_bytes()
    snapshot = (samples/'baseline.snapshot').read_bytes()
    for label,api in [('old',left),('new',right)]:
        with api.Host.published() as h:
            a = h.replay(recorded)
            b = h.restore(snapshot)
            assert h.digest(a)==h.digest(b)
            initial = h.digest(a)
            q = h.step_ticks([a,b],4)
            assert h.digest(a)==h.digest(b)
            report[label] = dict(state=initial,next_state=h.digest(a),
                                 rules=h.rules.hex(),fingerprint=h.rules_fingerprint,
                                 tick=a.tick,advanced=int(q.results[0]['advanced']))
    assert report['new']==report['old']
    for path in ['play/rules.ldb','play/player-data.json','play/runtime.js','play/controller.js']:
        assert (new/path).read_bytes()==(old/path).read_bytes(), path
    # Audit the same local .rift under both hosts, not just the JSON bridge.
    for name,path in [('old',old),('new',new)]:
        r=subprocess.run([path/'play/sim-host.exe','audit','1',samples/'player.rift'],
                         text=True,encoding='utf8',capture_output=True,check=True)
        report[name+'_json_audit']=r.stdout.strip()
    out.write_text(json.dumps(report,indent=2), encoding='utf8')
    print('old/new hello mismatch rejected, replay and snapshot matched at',report['new']['tick'])


if __name__=='__main__':
    p=argparse.ArgumentParser()
    for k in ('old','new','samples','out'):
        p.add_argument('--'+k,type=Path,required=True)
    main(**vars(p.parse_args()))
