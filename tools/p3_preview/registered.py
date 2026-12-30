"""Replay all P3.3 fixtures using the registered rules and the packaged WASM."""
from pathlib import Path
import json
import os
import shutil
import subprocess
from tempfile import TemporaryDirectory
from run import ROOT, HERE, verify_results


def main():
    keys = ['nasus', 'amumu', 'kassadin', 'blitzcrank', 'veigar']
    cases = json.loads((HERE/'cases.json').read_bytes())
    assert set(keys) <= set(cases)
    live = json.loads((ROOT/'play/version.json').read_bytes())
    assert set(keys) <= {name.lower() for name in live['champions']}
    env = dict(os.environ, CARGO_INCREMENTAL='0', CARGO_NET_OFFLINE='true', RUST_MIN_STACK='8388608')
    if (ROOT/'.cargo-cache').is_dir():
        env.setdefault('CARGO_HOME', str(ROOT/'.cargo-cache'))
    (ROOT/'tmp').mkdir(exist_ok=True)
    matches = []
    with TemporaryDirectory(dir=ROOT/'tmp', prefix='registered-') as folder:
        out = Path(folder)
        env['MATCH_OUTPUT'] = str(out)
        shutil.copyfile(ROOT/'content/abilities.json', out/'expected.json')
        for lineup in [[k] for k in keys] + [keys]:
            for seat in (1, 6):
                env.update(PREVIEW_KEYS=','.join(lineup), PREVIEW_SEAT=str(seat))
                print(lineup, seat, flush=True)
                subprocess.run(['cargo', 'test', '--locked', '--offline', '-p', 'sim-core',
                                '--test', 'registered', '--', '--ignored', '--nocapture'],
                               env=env, cwd=ROOT, check=True)
                tape, winner, checks = json.loads((out/'preview.json').read_bytes())
                assert bytes(tape['rules_fingerprint']).hex() == live['rules_fingerprint']
                subprocess.run(['node', str(HERE/'replay.cjs')], env=env, cwd=out, check=True)
                matches.append(dict(lineup=lineup, seat=seat, winner=winner, ticks=tape['until'],
                                    digest=bytes(tape['hash']).hex(), commands=len(tape['orders']),
                                    checkpoints=len(checks)))
    verify_results(keys, matches)
    (ROOT/'reports').mkdir(exist_ok=True)
    (ROOT/'reports'/'registered.json').write_text(json.dumps(dict(
        version=live['version'], fingerprint=live['rules_fingerprint'], matches=matches
    ), indent=2), encoding='utf8')
    print('All registered matches passed', len(matches))


if __name__ == '__main__':
    main()
