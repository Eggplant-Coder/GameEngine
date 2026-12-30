"""P0 publish gate. The graph must describe exactly the compiled skill slots."""
import copy
import unittest
from package import ENG, load, project_abilities, validate_graphs


class SkillGraphs(unittest.TestCase):
    def test_cast_vision_uses_the_ground_listener_not_the_damage_radius(self):
        kit = next(k for k in load(ENG / 'content/abilities.json') if k['key']=='veigar')
        spell = kit['spells'][2]
        sight = next(r for r in spell['effects'] if r['key']=='telegraph_vision')
        self.assertEqual(sight['triggers'], ['OnCast'])
        self.assertEqual(sight['duration_ms'], 1221)
        self.assertEqual(sight['basic_effects'], [
            {'Vision': {'radius':240, 'detection':'Standard', 'occlusion':'RadiusOnly'}}])
        self.assertNotIn('sight', spell['stats'])
        self.assertEqual(project_abilities([kit])[0]['spells'][2]['stats']['sight'], [240])
        spell['stats']['radius'][0] += 1
        self.assertEqual(project_abilities([kit])[0]['spells'][2]['stats']['sight'], [240])

    def test_projection_derives_independent_attack_ranges_and_release_vision(self):
        kits = load(ENG / 'content/abilities.json')
        kit = next(row for row in kits if row['key'] == 'nasus')
        data = project_abilities([kit])[0]['spells']
        for slot, key, expected in ((1, 'range_bonus', 50), (3, 'sight', 200), (4, 'range_bonus', 50)):
            self.assertNotIn(key, kit['spells'][slot]['stats'])
            self.assertEqual(data[slot]['stats'][key], [expected])
        kit['spells'][1]['effects'][0]['basic_effects'][0]['EmpowerAttack']['permissions']['bonus_range'] += 1
        changed = project_abilities([kit])[0]['spells']
        self.assertEqual(changed[1]['stats']['range_bonus'], [51])
        self.assertEqual(changed[4]['stats']['range_bonus'], [50])
        self.assertNotIn('windup', kit['spells'][1]['stats'])
        self.assertEqual(data[1]['cooldown_start'], 'OnEffectEnd')
        self.assertEqual(project_abilities([kit])[0]['spells'][1]['stats']['range_bonus'], [51])
        kit['spells'][1]['stats']['range_bonus'] = [50]
        with self.assertRaises(ValueError):
            project_abilities([kit])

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
        self.assertEqual(len(reserve['kits']), 7)
        self.assertEqual({k['key'] for k in reserve['kits']}, set(reserve['labels']) - {'karma'})
        self.assertEqual(len(reserve['graphs']['spells']), 35)
        self.assertFalse({k['key'] for k in self.kits} & {k['key'] for k in reserve['kits']})
        self.assertEqual(set(reserve['pending']), {'karma'})
        self.assertNotIn('missfortune', reserve['labels'])
        self.assertEqual(len(reserve['labels']), 8)
        self.assertNotIn('veigar.R', reserve['notes'])
        self.assertEqual(len(self.kits), 15)
        self.assertEqual(len(self.graph['spells']), 75)
        self.assertIn('malphite.W', reserve['notes'])

    def test_cooldown_ownership_cannot_drift_back_to_a_removed_system(self):
        from package import load_reserve
        preview = load_reserve(self.file.parent, self.kits)
        for g, kits in [(self.graph, self.kits), (preview['graphs'], preview['kits'])]:
            nodes = [n for s in g['spells'] for n in s['rules']]
            self.assertFalse(any('CooldownSystem' in n['listeners'] for n in nodes))
            for n in nodes:
                for op in n['operations']:
                    self.assertNotEqual(op['system'], 'CooldownSystem')
                    if op['kind'] == 'CooldownRefund':
                        self.assertEqual(op['system'], 'SpellSystem')
            for key in ['listeners', 'operations']:
                with self.subTest(field=key):
                    stale = copy.deepcopy(g)
                    node = stale['spells'][0]['rules'][0]
                    if key == 'listeners':
                        node['listeners'][0] = 'CooldownSystem'
                    else:
                        node['operations'][0]['system'] = 'CooldownSystem'
                    with self.assertRaises(ValueError):
                        validate_graphs(kits, stale, g['rules_hash'])

    def test_all_skill_diagrams_expose_phase_fields_without_extra_nodes(self):
        import json
        import subprocess
        from package import load_reserve
        graph = dict(self.graph, kits=self.kits, reserve=load_reserve(self.file.parent, self.kits))
        script = r'''
          const assert = require('node:assert/strict');
          const data = JSON.parse(require('node:fs').readFileSync(0, 'utf8'));
          globalThis.RiftContent = {rules_hash: data.rules_hash};
          globalThis.RiftSkillGraphs = data;
          require('./client/skill-graph.js');
          for (const [draft, kits] of [[false,data.kits], [true,data.reserve.kits]]) {
            for (const kit of kits) for (const [i,spell] of kit.spells.entries()) {
              const slot = 'PQWER'[i];
              const id = kit.key + '.' + slot;
              const html = skillDiagram(kit.key, slot, spell, draft);
              for (const entry of spell.effects.flatMap(e => e.basic_effects)) {
                const area = entry.CreateArea;
                if (!area?.interval_ms) continue;
                const first = area.first_pulse_ms ?? area.interval_ms;
                assert.ok(html.includes('首跳 '+first+' ms'), id);
                if (area.max_pulses) assert.ok(html.includes('最多 '+area.max_pulses+' 跳'), id);
              }
              const ids = [...html.matchAll(/data-rule-id="([0-9]+)"/g)].map(m => +m[1]);
              assert.deepEqual(ids.sort((a,b) => a-b), spell.effects.map((_,n) => n), id);
              for (const k of ['channel','toggle','charge','duration_ms','cooldown_modifier',
                                'windup_multiplier','ramp','cooldown_scale','lethal_indicator']) {
                if (spell[k]) assert.ok(html.includes('<b>'+k+'</b>'), id+' '+k);
              }
              if (spell.cost && !Array.isArray(spell.cost)) assert.ok(html.includes('<b>cost</b>'),id);
            }
          }
        '''
        subprocess.run(['node', '-e', script], cwd=ENG, input=json.dumps(graph).encode(), check=True)

    def test_area_damage_has_one_clock_and_no_repeated_expiry_binding(self):
        from package import load_reserve
        reserve = load_reserve(self.file.parent, self.kits)
        periods = {}
        for kit in self.kits + reserve['kits']:
            for slot, spell in zip('PQWER', kit['spells'], strict=True):
                label = kit['key'] + '.' + slot
                for field in spell['effects']:
                    area = field['basic_effects'][0].get('CreateArea')
                    if not area or not area.get('interval_ms'):
                        continue
                    gap = area['interval_ms']
                    first = area.get('first_pulse_ms', gap)
                    duration = area.get('duration_ms', spell.get('duration_ms'))
                    count = None if duration is None else (duration - first) // gap + 1
                    if 'max_pulses' in area:
                        count = min(count, area['max_pulses'])
                    periods[label] = (first, gap, count)
                    children = [r for r in spell['effects'] if r.get('from') == field['key']]
                    damage = [(r, op['Damage']) for r in children for op in r['basic_effects'] if 'Damage' in op]
                    for pulse, amount in damage:
                        if 'OnAreaPulse' not in pulse['triggers']:
                            continue
                        self.assertEqual(pulse['timing'], 'Once', label)
                        for end, extra in damage:
                            if end is not pulse and 'OnAreaEnd' in end['triggers']:
                                self.assertNotEqual((end['target'], extra), (pulse['target'], amount), label)
        self.assertEqual(periods, {
            'morgana.W': (0, 500, 10), 'amumu.W': (0, 500, None),
            'nasus.E': (1000, 1000, 5), 'nasus.R': (500, 500, 30)
        })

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
