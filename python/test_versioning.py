"""Compatibility boundaries of the installed, local release."""
import hashlib
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from .rift import ROOT, Host, EngineError
from player_adapter import PlayerAdapter

PLAY = ROOT / "play"


class Release(unittest.TestCase):
    def test_manifest(self):
        m = json.loads((PLAY / 'version.json').read_bytes())
        self.assertEqual(m["wire"], [2, 1])
        self.assertEqual(m["formats"]["ldb"], 15)
        self.assertEqual(m["formats"]["snapshot"], "LS11")
        self.assertEqual(m["formats"]["replay_digest"], 1)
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
            self.assertEqual(snap[:4], b'LS11')
            self.assertEqual(h.digest(h.replay(tape)),h.digest(w))
            for bad in [b'LRP2'+tape[4:],tape[:-1],tape+b' ',tape[:8]+bytes(32)+tape[40:]]:
                with self.assertRaises(EngineError):
                    h.replay(bad)
            for bad in [b'LS10'+snap[4:],snap[:4]+bytes(4)+snap[8:],snap[:-1]]:
                with self.assertRaises(EngineError):
                    h.restore(bad)
