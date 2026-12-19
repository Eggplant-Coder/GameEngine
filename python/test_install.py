"""The game launchers should match the installed UI even after a local build."""
import unittest,json,tempfile
from pathlib import Path
from unittest.mock import patch
import launch
from rift import ROOT,Host,EngineError

class Installation(unittest.TestCase):
    def test_visible_player_uses_default_compositor(self):
        with patch.object(launch, 'browser_path', return_value=Path('chrome.exe')), \
             patch.object(launch.subprocess, 'run') as start:
            for mode in ('', '?live=play', '?live=watch'):
                with self.subTest(mode=mode):
                    target = launch.ENTRY.as_uri() + mode
                    launch.play(target if mode else None)
                    args = start.call_args.args[0]
                    self.assertIn('--app=' + target, args)
                    self.assertNotIn('--disable-direct-composition', args)
                    self.assertNotIn('--disable-gpu', args)

    def test_installed_pair(self):
        release=json.loads((ROOT/'play/version.json').read_bytes())
        with Host.published(2) as h:
            self.assertEqual(h.rules.hex(),release['rules'])
            self.assertEqual(h.info['workers'],2)
            self.assertEqual(h.info['hz'],60)
            self.assertEqual(h.info['sample_hz'],8)
            self.assertEqual(h.info['seats'],10)
    def test_stale_metadata_never_starts_a_different_build(self):
        path=ROOT/'play/version.json'
        doc=json.loads(path.read_bytes())
        with tempfile.TemporaryDirectory(prefix='rift-check-') as folder:
            tmp=Path(folder)/'version.json'
            for name in ('binary','schema','rules'):
                bad={**doc,name:'0'*64}
                tmp.write_text(json.dumps(bad),encoding='utf8')
                with self.assertRaises(EngineError):
                    with Host.published(1,manifest=tmp):self.fail('unexpected launch')

if __name__=='__main__':unittest.main(verbosity=2)
