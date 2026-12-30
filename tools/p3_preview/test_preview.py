"""Regression tests for the staging boundary. No compilation or live mutations."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from run import ROOT, prepare, register, compare_traces, verify_results


class PreviewTests(unittest.TestCase):
    def test_isolated_registration(self):
        paths = ('sim-core/src/roster.rs','content/abilities.json','content/reserve/abilities.json',
                 'protocol/schema.json', 'content/reserve/manifest.json')
        before = {p:(ROOT/p).read_bytes() for p in paths}
        (ROOT/'tmp').mkdir(exist_ok=True)
        with TemporaryDirectory(dir=ROOT/'tmp') as folder:
            dst = Path(folder)
            prepare(dst)
            for name in ['malphite','soraka']:
                register(dst,name)
            for name in ['malphite','soraka']:
                original = next(k for k in json.loads(before[paths[2]]) if k['key']==name)
                actual = [k for k in json.loads((dst/paths[1]).read_bytes()) if k['key']==name]
                self.assertEqual(actual,[original])
                self.assertNotIn(name,[k['key'] for k in json.loads((dst/paths[2]).read_bytes())])
                self.assertNotIn(name,json.loads((dst/paths[4]).read_bytes())['labels'])
            self.assertEqual(json.loads((dst/paths[3]).read_bytes())['champions'][-2:],['Malphite','Soraka'])
            with self.assertRaises(ValueError):
                register(dst,'malphite')
            with self.assertRaises(ValueError):
                register(dst,'karma')
        self.assertEqual(before,{p:(ROOT/p).read_bytes() for p in paths})

    def test_traces_must_be_present_and_identical(self):
        traces = {('nasus',0):'a',('nasus',5):'b'}
        compare_traces(['nasus'],traces,traces)
        for bad in [{}, {('nasus',0):'a'}, {**traces,('nasus',0):'c'}]:
            with self.assertRaises(ValueError):
                compare_traces(['nasus'],traces,bad)

    def test_cannot_count_one_side_or_omit_a_mixed_fixture(self):
        keys = ['nasus','amumu']
        results = [{'lineup':line,'seat':seat} for line in [['nasus'],['amumu'],keys] for seat in (1,6)]
        verify_results(keys, results)
        for missing in range(len(results)):
            with self.assertRaises(ValueError):
                verify_results(keys,results[:missing]+results[missing+1:])
        with self.assertRaises(ValueError):
            verify_results(keys,results+[results[-1]])


if __name__=='__main__':
    unittest.main()
