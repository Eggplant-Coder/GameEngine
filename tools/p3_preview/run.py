"""Run full match checks against an isolated registered kit. No writes to play/."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def isolated(dst):
    if (ROOT / 'tmp').resolve() not in dst.resolve().parents or dst.resolve() == ROOT:
        raise ValueError("preview must be isolated")


def prepare(dst):
    isolated(dst)
    for directory in ('sim-core', 'sim-host', 'sim-web', 'protocol', 'content'):
        shutil.copytree(ROOT / directory, dst / directory)
    for filename in ('Cargo.toml', 'Cargo.lock', 'version.json', 'client/assets/maps/rift-nav.bin',
                     'client/assets/maps/rift-nav.json', 'client/assets/maps/rift-layout.json'):
        (dst / filename).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / filename, dst / filename)
    shutil.copyfile(HERE / 'match.rs', dst / 'sim-core/tests/preview.rs')
    (dst/'expected.json').write_text(json.dumps(
        json.loads((ROOT/'content/reserve/abilities.json').read_bytes()) +
        json.loads((ROOT/'content/abilities.json').read_bytes())), encoding='utf8')


def register(dst, key):
    """Use the normal build script, registry and validation in the copy only."""
    isolated(dst)
    def read(path):
        return json.loads((dst/path).read_bytes())
    def write(path, data):
        (dst/path).write_text(json.dumps(data, ensure_ascii=False), encoding='utf8')
    roster = dst/'sim-core/src/roster.rs'
    text = roster.read_text(encoding='utf8')
    names = re.findall(r'#\[cfg\(test\)\]\s+(\w+),', text)
    name, = (n for n in names if n.lower() == key)
    text, count = re.subn(r'#\[cfg\(test\)\]\s+(?:'+name+r',|Self::'+name+r'\s*=>\s*"'+key+r'",)', '', text)
    if count != 2 or text.count('champions! {') != 1:
        raise ValueError('review roster layout')
    head, tail = text.split('champions! {')
    reserve = read('content/reserve/abilities.json')
    kit, = (k for k in reserve if k['key']==key)
    roster.write_text(head+'champions! {'+tail.replace('}', f'    {name} => "{key}",\n}}', 1), encoding='utf8')
    schema = read('protocol/schema.json')
    schema['champions'].append(name)
    write('protocol/schema.json', schema)
    reserve.remove(kit)
    manifest = read('content/reserve/manifest.json')
    manifest['labels'].pop(key)
    manifest['notes'] = {k:v for k,v in manifest['notes'].items() if not k.startswith(key+'.')}
    write('content/reserve/manifest.json',manifest)
    write('content/reserve/abilities.json', reserve)
    write('content/abilities.json', read('content/abilities.json')+[kit])


def compare_traces(keys, candidate, registered):
    expected = {(k, side) for k in keys for side in (0,5)}
    if set(candidate) != expected or candidate != registered:
        raise ValueError(f"Candidate/registered divergence: {candidate} vs {registered}")


def verify_results(keys, results):
    """Both sides of each isolated match and both sides of the combined pack."""
    lineups = [(key,) for key in keys]
    if len(keys) > 1:
        lineups.append(tuple(keys))
    expected = Counter((lineup, seat) for lineup in lineups for seat in (1, 6))
    observed = Counter((tuple(row['lineup']), row['seat']) for row in results)
    if expected != observed:
        raise ValueError(f"Missing {expected - observed}, unexpected {observed - expected}")


def run(dst, keys):
    isolated(dst)
    env = dict(os.environ, CARGO_TARGET_DIR=str(dst/'target'),
               RUST_MIN_STACK='8388608', CARGO_INCREMENTAL='0', CARGO_PROFILE_TEST_OPT_LEVEL='1',
               CARGO_PROFILE_DEV_OPT_LEVEL='1')
    if (ROOT/'.cargo-cache').exists():
        env.setdefault('CARGO_HOME', str(ROOT/'.cargo-cache'))
    def execute(*args):
        result = subprocess.run(args, cwd=dst, env=env, stdout=subprocess.PIPE, encoding='utf8')
        print(result.stdout, flush=True)
        result.check_returncode()
        return result.stdout

    cases = json.loads((HERE/'cases.json').read_bytes())
    selected = [case for name in keys for case in cases[name]]
    test = ['cargo', 'test', '--locked', '--offline', '-p', 'sim-core']
    def scenarios():
        log = execute(*test, '--lib', '--', '--exact', '--test-threads=1','--show-output', *selected)
        if set(re.findall(r'^test (\S+) \.\.\. ok$',log,re.M)) != set(selected):
            raise RuntimeError("A required scenario did not execute")
        return {(key,int(side)):digest for key,side,digest in
                re.findall(r'^P33_TRACE (\w+) (\d+) ([0-9a-f]{64})$',log,re.M)}
    before = scenarios()
    for key in keys:
        if not any(k['key']==key for k in json.loads((dst/'content/abilities.json').read_bytes())):
            register(dst,key)
    compare_traces(keys, before, scenarios())
    execute('cargo', 'build', '--offline', '--locked', '-p', 'sim-web', '--target', 'wasm32-unknown-unknown')
    lineups = [[key] for key in keys]
    if len(keys)>1:
        lineups.append(keys)
    results = []
    for lineup in lineups:
        for seat in (1,6):
            env.update(PREVIEW_KEYS=','.join(lineup),PREVIEW_SEAT=str(seat))
            print("Fixture", lineup, seat, flush=True)
            execute(*test, '--test', 'preview', '--', '--ignored', '--nocapture')
            try:
                execute('node', str(HERE/'replay.cjs'))
            except subprocess.CalledProcessError:
                failure = ROOT / 'reports' / ('preview-failure-'+'-'.join(lineup)+f'-{seat}.json')
                failure.parent.mkdir(exist_ok=True)
                shutil.copyfile(dst/'preview.json', failure)
                print("Failed replay saved to", failure)
                raise
            tape, winner, checkpoints = json.loads((dst/'preview.json').read_bytes())
            results.append(dict(lineup=lineup, seat=seat, seed=tape['config']['seed'],
                                roster=tape['config']['roster'], ticks=tape['until'],
                                winner=winner, commands=len(tape['orders']), checkpoints=len(checkpoints),
                                digest=bytes(tape['hash']).hex(),
                                fingerprint=bytes(tape['rules_fingerprint']).hex()))
    verify_results(keys, results)
    if len({r['fingerprint'] for r in results}) != 1:
        raise ValueError("Mixed rule packs in a single preview")
    out = ROOT/'reports'/('preview-'+'-'.join(keys)+'.json')
    out.parent.mkdir(exist_ok=True)
    report = dict(keys=keys, inputs=selected, traces={f'{k}.{side}':v for (k,side),v in before.items()},
                  matches=results)
    out.write_text(json.dumps(report,indent=2)+'\n',encoding='utf8',newline='\n')
    print("Verified",len(selected),"scenarios twice and",len(results),"full matches.",out)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('keys', nargs='*', default=['nasus'])
    args = parser.parse_args()
    supported = json.loads((HERE / 'cases.json').read_bytes())
    if not 1 <= len(set(args.keys)) == len(args.keys) <= 10 or not set(args.keys).issubset(supported):
        parser.error("choose 1 to 10 distinct candidates with reviewed scenarios: "+', '.join(supported))
    (ROOT/'tmp').mkdir(exist_ok=True)
    with TemporaryDirectory(dir=ROOT/'tmp',prefix='p33-') as work:
        dst = Path(work)
        prepare(dst)
        run(dst, args.keys)
