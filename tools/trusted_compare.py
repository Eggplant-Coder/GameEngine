"""Byte/semantic oracle for paired native packages. Run in one process per version.

--cases is a JSON replay manifest with a 'replays' list of relative path and hash.
All input material stays read-only. Nothing here imports a trainer or controller.
"""
import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import struct
import sys
import zlib

import numpy as np


def load_root(root):
    sys.path.insert(0, str(root.resolve()))
    from python import rift
    import player_adapter
    return rift, player_adapter


def load_cases(manifest, tapes, n, ticks):
    records = json.loads(manifest.read_bytes())
    cases = []
    for item in records['replays'][:n]:
        data = (tapes / item['path']).read_bytes()
        if 'sha' in item:
            assert hashlib.sha256(data).hexdigest() == item['sha']
        tape = json.loads(data)
        assert item['hash'] == tape['hash'] and tape['until'] >= ticks
        schedule = defaultdict(list)
        for c in tape['commands']:
            if c['submitted'] < ticks:
                assert c['submitted'] % 4 == 0
                schedule[c['submitted']].append(c)
        cases.append((tape, schedule))
    assert len(cases) == n
    return cases


def create(h, cases):
    ws = []
    for t, _ in cases:
        assert h.rules_fingerprint == bytes(t['rules_fingerprint']).hex()
        w = h.create(t['seed'], roster=t['roster'], limit_ms=t['limit']*h.tick_ms)[0]
        h.record(w)
        ws.append(w)
    return ws


def order(w, c):
    v = c['kind']
    op, arg = (v, None) if isinstance(v, str) else next(iter(v.items()))
    args = {}
    if op in ('Move', 'AttackMove', 'Flash', 'Heal', 'Ward'):
        args['point'] = (arg['x'], arg['y'])
    elif op in ('Attack', 'Smite'):
        args['target'] = (arg['slot'], arg['generation'])
    elif op == 'Buy':
        args['item'] = arg
    elif op in ('Learn', 'Sell'):
        args['slot'] = arg
    elif op in ('Cast', 'UseItem'):
        args.update(slot=arg['slot'], point=(arg['point']['x'], arg['point']['y']))
        if arg.get('target'):
            args['target'] = (arg['target']['slot'], arg['target']['generation'])
    else:
        assert op in ('Hold', 'Stop', 'Recall')
    seat = c['seat']
    assert w.seq[seat] < c['seq']
    w.seq[seat] = c['seq']-1
    return w.command(seat, op, tick=c['tick'], **args)


def actions(ws, cases):
    return [[order(w, c) for c in schedule.get(w.tick, ())] for w, (_, schedule) in zip(ws, cases)]


def feed(adapter, frame, ws):
    # Recorded administrative orders can have zero delay or multiple orders per seat.
    # Cache the single Host result just like a PlayerAdapter step, without reissuing it.
    if hasattr(adapter, '_store_step'):
        adapter._store_step(frame, list(range(len(ws))))
    else:
        for i in range(len(ws)):
            adapter._store(frame, i, i)


def check_matrix(raw, b, seats, pa, counts, tick_ms):
    h = raw.heroes
    assert not h[..., [28, 32]].any()
    assert not (h[..., 29]*h[..., 30]).any()
    for i, side in np.ndindex(len(b.results), 2):
        e = b.entities(i, side*5)
        for j in range(10):
            hero = h[i, side, j]
            seat = (j+side*5) % 10
            old = e[e['seat']==seat]
            assert (len(old) == 1) == bool(j < 5 or hero[29])
            assert hero[9] == 1 + (j>=5)
            assert hero[12] == (int(b.teams[i, side]['tab_champions'][seat])+1) % 2**32
            assert np.array_equal(hero[13:19], b.teams[i, side]['tab_items'][seat*6:seat*6+6])
            if j < 5:
                assert bool(raw.ally_r_ready[i, side, j]) == bool(int(b.teams[i,side]['ally_ultimate_ready']) & (1<<seat))
            if len(old) and old['hp'][0] > 0:
                assert hero[29] and not hero[30]
                assert raw.meta.heroes[i,side,j]['id'] == old['id'][0]
                assert hero[2] == old['hp'][0]
                assert hero[8] == old['level'][0]
            else:
                assert not hero[29]
                assert not hero[3:8].any()
                assert not hero[19:28].any()
                counts['dead_allies'] += int(j<5)
            if not len(old):
                assert not raw.meta.heroes[i,side,j]['present']
            if hero[30]:
                ghost = b.last_seen(i, side*5)
                g = ghost[ghost['seat']==seat][0]
                assert np.array_equal(hero[:3], [g['x'],g['y'],g['hp']])
                assert np.isclose(hero[31], (int(raw.tick[i])-int(g['tick']))*tick_ms/1000)
            counts['heroes'] += 1
        for k, rows in [('units', e[(e['seat']==2**32-1) & (e['hp']>0)]),
                        ('projectiles', b.projectiles(i, side*5)), ('areas', b.zones(i, side*5))]:
            start, count = (getattr(raw, k+s)[i, side] for s in ('_start','_count'))
            assert count == len(rows)
            x = getattr(raw, k)[start:start+count]
            assert np.array_equal(x[:,0], rows['x'])
            assert np.array_equal(x[:,1], rows['y'])
            if k == 'units':
                assert np.array_equal(raw.meta.units['id'][start:start+count], rows['id'])
                assert np.array_equal(x[:,2], rows['hp'])
                assert np.array_equal(x[:,10], rows['kind']+1)
    codes = pa.CATEGORY_NAMES
    for seat, obs in enumerate(seats):
        for i, o in enumerate(obs):
            m = o['me']
            st = raw.self_state[i,seat]
            for name in pa.SelfF:
                v = m[name.name.lower()]
                if name == pa.SelfF.CHAMPION:
                    v = codes['champions'].index(v)
                assert abs(st[name].item()-v) <= 1e-4 + abs(v)*2e-7, name
            assert np.array_equal(raw.inventory[i,seat,:,0], m['items'])
            assert np.allclose(raw.inventory[i,seat,:,1], m['item_cooldowns'], atol=1e-5)
            assert np.array_equal(raw.skills[i,seat,:,0], m['ranks'])
            assert np.allclose(raw.skills[i,seat,:,1], m['cooldowns'], atol=1e-5)
            for j, spell in enumerate(m['summoners'].values()):
                assert np.allclose(raw.summoners[i,seat,j], [
                    codes['summoners'].index(spell['name']),spell['cooldown'],
                    spell.get('charges',0), int('charges' in spell)])
            t = m['attack_target']
            assert bool(t) == raw.attack_target_mask[i,seat]
            if t:
                assert np.array_equal(raw.attack_target[i,seat], [t[k] for k in ('x','y','hp','max_hp')] +
                    [1 if t['source']=='windup' else 2] +
                    [codes['units' if k=='kind' else k+'s'].index(t[k]) for k in ('kind','champion','monster')])
            counts['targets'] += int(bool(t))


def run(args):
    api, pa = load_root(args.root)
    cases = load_cases(args.cases, args.tapes, args.worlds, args.steps*4)
    tables = {key: hashlib.sha256() for key in ('results','seats','teams','units','missiles','areas',
                                                'events','receipts','ghosts','dictionary','selection')}
    counts = Counter()
    with api.Host.published(args.threads) as h:
        if api.VERSION[0] >= 3:
            from trusted_numpy_reference import Reference, NAMES
            project = Reference(h.player_data())
        ws = create(h, cases)
        if args.capture:
            capture = []
            class Source:
                def __init__(self, pipe):
                    self.pipe = pipe
                def read(self, size):
                    data = self.pipe.read(size)
                    if size == api.HEADER.size:
                        self.header = data
                    else:
                        self.body = data
                    return data
                def __getattr__(self, name):
                    return getattr(self.pipe, name)
            source = Source(h._proc.stdout)
            h._proc.stdout = source
        a = pa.PlayerAdapter(h, ws)
        for step in range(1, args.steps+1):
            b = h.step_ticks(ws, 4, actions(ws,cases))
            assert not b.dropped
            if args.capture and (step==1 or (600<step<=800 and step%10==0)):
                payload = source.header+source.body
                capture.append(struct.pack('<II',step,len(payload))+payload)
            if api.VERSION[0] >= 3:
                expected = project(b)
                for k in NAMES:
                    actual, v = getattr(b.raw,k), getattr(expected,k)
                    if not np.array_equal(actual,v):
                        np.testing.assert_array_equal(actual,v,err_msg=f'{k} step {step}')
                counts['matrix_pairs'] += len(NAMES)
            for k, digest in tables.items():
                if k in ('dictionary', 'selection'):
                    continue
                rows = getattr(b,k)
                counts[k] += rows.size
                if k == 'results':
                    rows = rows.copy()
                    rows['step_ns'] = rows['encode_ns'] = 0
                digest.update(rows.tobytes())
            if step % args.every and step != 1:
                continue
            feed(a,b,ws)
            seats = [a.observe(seat=j) for j in range(10)]
            if api.VERSION[0] >= 3:
                check_matrix(a.observe_raw(),b,seats,pa,counts,h.tick_ms)
            for j, x in enumerate(seats):
                counts['views'] += len(x)
                tables['dictionary'].update(json.dumps(x,sort_keys=True,separators=(',',':')).encode())
                for i, d in enumerate(x):
                    candidates = [u for u in d['units'] if u['team']=='enemy']
                    pt = [candidates[0][k] for k in ('x','y')] if candidates else [0,0]
                    orders = a._orders(i, {j:dict(op='RightClick',point=pt)})
                    tables['selection'].update(repr(orders).encode())
        report = dict(threads=h.info['workers'],version=api.VERSION,sha={k:d.hexdigest() for k,d in tables.items()},
                      counts=dict(counts), replay=[h.recording_digest(w) for w in ws],
                      state=[h.digest(w) for w in ws],fingerprint=h.rules_fingerprint)
        if args.save:
            args.save.mkdir(parents=True, exist_ok=True)
            (args.save/'baseline.snapshot').write_bytes(h.snapshot(ws[0]))
            (args.save/'baseline.lrp').write_bytes(h.tape(ws[0]))
        args.out.write_text(json.dumps(report,indent=2),encoding='utf8')
        if args.capture:
            args.capture.write_bytes(zlib.compress(b''.join(capture),level=1))
        if args.against:
            old = json.loads(args.against.read_bytes())
            for key in ('fingerprint','state','replay'):
                assert old[key]==report[key], key
            errors = [key for key in tables if old['sha'][key]!=report['sha'][key]]
            assert not errors, errors
        print(api.VERSION, 'all checks passed', counts)


if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('--capture',type=Path)
    for k in ('root','cases','tapes','out','against','save'):
        p.add_argument('--'+k,type=Path,required=k not in ('against','save'))
    for k,d in [('worlds',32),('threads',12),('steps',800),('every',80)]:
        p.add_argument('--'+k,type=int,default=d)
    run(p.parse_args())
