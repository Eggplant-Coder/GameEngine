"""Compatibility boundaries of the installed, local release."""
import hashlib
import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from .rift import ROOT, VERSION, Host, EngineError
from player_adapter import PlayerAdapter

PLAY = ROOT / "play"


class Release(unittest.TestCase):
    def test_manifest(self):
        m = json.loads((PLAY / 'version.json').read_bytes())
        self.assertEqual(m["wire"], [5, 0])
        self.assertEqual(m["wire"], list(VERSION))
        # An installed release can still use the previous, sealed table.
        with (PLAY/'rules.ldb').open('rb') as pack:
            self.assertEqual(pack.read(4), b'LDB\0')
            self.assertEqual(m["formats"]["ldb"], int.from_bytes(pack.read(4), 'little'))
        self.assertIn(m["formats"]["ldb"], (15, 16, 17))
        self.assertEqual(m["formats"]["snapshot"], "LS14")
        self.assertEqual(m["readable_snapshots"], ["LS14"])
        self.assertEqual(m["formats"]["replay_digest"], 2)
        self.assertEqual(m["formats"]["replay_binary"], "LRP3")
        self.assertRegex(m["rules_fingerprint"], r"^[a-f0-9]{64}$")
        self.assertEqual(hashlib.sha256((PLAY / "player-data.json").read_bytes()).hexdigest(), m["player_data_hash"])
        self.assertEqual(m["release"]["a"], PlayerAdapter.API_VERSION)
        with Host.published(1) as h:
            self.assertEqual(h.release_version, m['release'])
            h.release(h.create([183])[0])
            self.assertEqual(h.rules_fingerprint, m['rules_fingerprint'])

    def test_no_ui_and_pinned_once(self):
        read = Path.read_bytes
        seen = []
        def headless(path):
            self.assertNotEqual(path.suffix, ".js")
            if path.name == 'player-data.json':
                seen.append(path)
            return read(path)
        with patch.object(Path, 'read_bytes', headless), Host.published(1) as h:
            w = h.create([183])[0]
            for _ in range(2):
                self.assertEqual(PlayerAdapter(h,w).observe(seat=1)['tick'], 0)
            self.assertEqual(len(seen), 1)

    def test_manifest_mismatch(self):
        doc = json.loads((PLAY/'version.json').read_bytes())
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder)/'version.json'
            for key, value in [('wire',[2,0]),('schema','0'*64),('player_data_hash','0'*64),
                               ('rules_fingerprint','0'*64),('release',dict(r=1,a=99,b=1)),
                               ('release',{**doc['release'],'r':doc['release']['r']+1}),
                               ('wire_schema_hash','0'*64),('version','unrelated')]:
                with self.subTest(key=key), self.assertRaises(EngineError):
                    path.write_text(json.dumps({**doc,key:value}), encoding='utf-8')
                    with Host.published(1,manifest=path):
                        self.fail("accepted a mismatched package")

    def test_replay_and_snapshot(self):
        with Host.published(1) as h:
            w = h.create([183])[0]
            h.record(w)
            h.step_ticks([w], 8, [[w.command(0,'Move',point=(232.,43.))]])
            tape, snap = h.tape(w), h.snapshot(w)
            self.assertEqual(tape[:4], b'LRP3')
            self.assertEqual(h.recording_digest(w),tape[56:88].hex())
            self.assertEqual(snap[:4], b'LS14')
            self.assertEqual(h.digest(h.replay(tape)),h.digest(w))
            for bad in [b'LRP2'+tape[4:],tape[:-1],tape+b' ',tape[:8]+bytes(32)+tape[40:]]:
                with self.assertRaises(EngineError):
                    h.replay(bad)
            for bad in [b'LS11'+snap[4:],snap[:4]+bytes(4)+snap[8:],snap[:-1]]:
                with self.assertRaises(EngineError):
                    h.restore(bad)

    def test_pre_p2_baseline_rejected_before_replay(self):
        previous = ROOT/'releases/R001.A001.B0001'
        old = json.loads((previous/'baseline.json').read_bytes())
        with Host.published(1) as h:
            self.assertGreater(h.release_version['r'], old['release']['r'])
            self.assertGreater(h.release_version['b'], old['release']['b'])
            self.assertNotEqual(h.rules_fingerprint, old['rules_fingerprint'])
            self.assertGreater(h.release_version['a'], old['release']['a'])
            with self.assertRaises(EngineError):
                h.replay((previous/'sample.lrp').read_bytes())

    def test_recording_with_unlaunched_arrows(self):
        pending, done = json.loads(subprocess.check_output(
            ['node', 'reference/pending-volley.cjs'], cwd=ROOT))
        with Host.published(1) as h:
            w = h.create([pending['seed']], map_name='Fixture', roster=pending['roster'])[0]
            h.record(w)
            h.submit([w], [[w.command(0, 'Learn', slot='Q'),
                            w.command(0, 'AttackMove', point=(2800., -440.))]])
            cast = pending['commands'][-1]['tick']
            h.step_ticks([w], cast, mask=0)
            h.step_ticks([w], pending['until'] - cast, [[w.command(0, 'Cast', slot='Q')]], mask=0)
            self.assertEqual(h.recording_digest(w), pending['hash'])
            restored, replayed = h.restore(h.snapshot(w)), h.replay(h.tape(w))
            for _ in range(done['until'] - pending['until']):
                self.assertEqual(h.digest(w), h.digest(restored))
                self.assertEqual(h.digest(w), h.digest(replayed))
                h.step_ticks([w, restored, replayed], 1, mask=0)
            self.assertEqual(h.recording_digest(w), done['hash'])
            self.assertEqual(h.digest(w), h.digest(restored))
            self.assertEqual(h.digest(w), h.digest(replayed))
