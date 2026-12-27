"""P0 publish gate. The graph must describe exactly the compiled skill slots."""
import copy
import unittest
from package import ENG, load, project_abilities, validate_graphs


class SkillGraphs(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.kits = load(ENG / 'content/abilities.json')
        paths = (ENG / 'target').rglob('skill_graphs.json')
        cls.file = max(paths, key=lambda p: p.stat().st_mtime_ns)
        cls.graph = load(cls.file)
        cls.digest = cls.file.with_name('rules.hash').read_bytes().hex()

    def test_pairing_and_negative_cases(self):
        validate_graphs(self.kits, self.graph, self.digest)
        for case in ('missing', 'duplicate', 'swap', 'stale', 'missing_skill', 'wrong_source', 'wrong_action'):
            with self.subTest(case=case):
                g = copy.deepcopy(self.graph)
                k = copy.deepcopy(self.kits)
                rows = g['spells']
                if case == 'missing':
                    rows.pop()
                elif case == 'duplicate':
                    rows.append(rows[0])
                elif case == 'swap':
                    rows[0]['rules'], rows[1]['rules'] = rows[1]['rules'], rows[0]['rules']
                elif case == 'stale':
                    g['rules_hash'] = ''
                elif case == 'missing_skill':
                    k[0]['spells'].pop()
                elif case == 'wrong_source':
                    rows[0]['rules'][0]['from'] = 0
                else:
                    rows[0]['rules'][0]['operations'][0]['kind'] = 'different'
                with self.assertRaises(ValueError):
                    validate_graphs(k, g, self.digest)

    def test_reserve_is_separate_versioned_and_cannot_shrink_the_goal(self):
        from package import load_reserve
        reserve = load_reserve(self.file.parent, self.kits)
        self.assertEqual(len(reserve['kits']), 12)
        self.assertEqual({k['key'] for k in reserve['kits']}, set(reserve['labels']) - {'karma'})
        self.assertEqual(len(reserve['graphs']['spells']), 60)
        self.assertFalse({k['key'] for k in self.kits} & {k['key'] for k in reserve['kits']})
        self.assertEqual(set(reserve['pending']), {'karma'})
        self.assertNotIn('missfortune', reserve['labels'])
        self.assertEqual(len(reserve['labels']), 13)
        self.assertIn('veigar.R', reserve['notes'])
        self.assertIn('malphite.W', reserve['notes'])

    def test_external_selection_shape_preserved(self):
        raw = copy.deepcopy(self.kits)
        projected = project_abilities(raw)
        self.assertEqual(raw, self.kits)
        for source, public in zip(raw, projected, strict=True):
            for s, p in zip(source['spells'], public['spells'], strict=True):
                self.assertEqual(p['effects'], s['effects'])
                self.assertIn('stats', p)
                if s['target_type'] == 'Unit':
                    self.assertEqual(p['target'], s['target_filter']['team'])
                    self.assertEqual(p['target_kinds'], s['target_filter']['kinds'])
                else:
                    self.assertEqual(p['target'], 'SelfCast' if s['target_type']=='Self' else s['target_type'])
        by_key = {k['key']: k['spells'] for k in projected}
        self.assertEqual(by_key['lux'][3]['stats']['range'], [1100])
        self.assertEqual(by_key['ahri'][4]['stats']['period'], [1])
        self.assertEqual(by_key['ahri'][2]['stats']['count'], [3])


if __name__ == '__main__':
    unittest.main()
