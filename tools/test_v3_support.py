"""P0 evidence accounting. Exercise real bindings, not a shadow game model."""
import copy
import unittest

from v3_report import markdown
from v3_support import DOC, decorate, inventory, matrix, parse_run, read_reviews, run_probe, unresolved


class Support(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.probe, cls.passed = run_probe()
        cls.reviews = read_reviews()
        cls.report = decorate(matrix(cls.probe, cls.reviews, cls.passed))

    def test_checked_in_summary_matches_current_artifacts(self):
        self.assertFalse(self.report['obsolete'])
        self.assertFalse(unresolved(self.report), 'Review changed slots in tools/v3_evidence.json')
        self.assertTrue(DOC.is_file() and DOC.read_text(encoding='utf-8') == markdown(self.report),
                        'Refresh docs/V3_SUPPORT.md using ./run.ps1 support')

    def test_full_inventory_is_namespaced_and_exhaustive(self):
        r = self.report
        for family, names in self.probe['schema'].items():
            self.assertEqual(set(names), set(r['matrix'][family]))
        self.assertIn('UpdateCounter', r['matrix']['BasicEffect'])
        self.assertNotIn('Counter', r['matrix']['BasicEffect'])
        self.assertIn('Counter', r['matrix']['Condition'])
        self.assertNotEqual(r['matrix']['BasicEffect']['UpdateCounter']['uses'],
                            r['matrix']['Condition']['Counter']['uses'])
        self.assertEqual(set(inventory()), set(r['entries']))
        self.assertIn('item.2003', r['entries'])
        self.assertIn('companion', r['entries'])
        self.assertFalse(r['matrix']['BasicEffect']['BindCompanion']['spell_graph'])
        self.assertTrue(r['matrix']['BasicEffect']['BindCompanion']['item_contract'])
        self.assertEqual(r['matrix']['Condition']['HealthLost']['uses'], [])
        self.assertEqual(r['matrix']['Condition']['HealthLost']['runtime'], 'unverified')
        self.assertEqual(r['entries']['lux.E']['domain'], 'live')
        self.assertTrue(r['entries']['lux.E']['released'])
        self.assertFalse(any(e['released'] for e in r['entries'].values()
                             if e['domain'] == 'reserve'))

    def test_p1_operations_and_scoped_evidence(self):
        ops = self.report['matrix']['BasicEffect']
        self.assertEqual(len(ops), 39)
        self.assertTrue(all(row['ready'] for row in self.report['entries'].values()
                            if row['domain'] in ('live', 'item')))
        self.assertFalse(ops.keys() & {
            'Aura', 'QuerySequence', 'Ray', 'Counter', 'Toggle', 'Channel',
            'StackScaledManaCost', 'ApplyMaxStacks', 'UseLimit', 'Recharge',
        })
        for operation, name in [
            ('CooldownRefund', 'xinzhao.Q.other_cooldowns'),
            ('Dodge', 'jax.E.evasion'),
            ('PreventDamage', 'xinzhao.R.guard'),
            ('CopyEffect', 'soraka.W.transfer_rejuvenation'),
            ('IssueAttackOrder', 'jax.Q.attack_order'),
            ('UpdateCounter', 'item.1101.embers'),
        ]:
            self.assertIn(name, ops[operation]['world'])
        self.assertIn('amumu.W.field', ops['CreateArea']['world'])
        self.assertIn('nasus.R.aura', ops['CreateArea']['world'])
        self.assertIn('soraka.Q.rejuvenation_return', ops['SendProjectile']['world'])
        self.assertFalse(self.report['entries']['soraka.Q']['contract'])

    def test_ignored_tests_and_old_console_text_are_not_evidence(self):
        output = ('test spells_test::v3_support::support_inventory ... ok\n'
                  'test spells_test::v3_support::tether_slow_and_reveal_stop_after_exit ... ignored\n'
                  'V3_SUPPORT_JSON {}\n')
        self.assertEqual(parse_run(output)[1], {'spells_test::v3_support::support_inventory'})
        with self.assertRaises(ValueError):
            parse_run(output + output)

    def test_numeric_changes_invalidate_only_their_own_binding_reviews(self):
        from unittest.mock import patch
        rows = inventory()
        rows['veigar.W'][1]['cast'] += 0.1
        with patch('v3_support.inventory', return_value=rows):
            report = matrix(self.probe, self.reviews, self.passed)
        self.assertEqual(unresolved(report), ['veigar.W'])
        self.assertFalse(report['entries']['veigar.W']['world_tests'])
        self.assertTrue(report['entries']['veigar.Q']['world_tests'])

    def test_full_graph_is_not_full_execution(self):
        rows = self.report['entries']
        self.assertFalse(rows['veigar.R']['incomplete'])
        self.assertTrue(rows['veigar.R']['contract'])
        self.assertIn('spells_test::v3_scenarios::missing_flight_speed_fails_before_spending', rows['veigar.R']['checks'])
        self.assertIn('spells_test::p3_candidates::original_missing_vision_is_not_a_successful_ground_cast', rows['veigar.W']['checks'])
        self.assertTrue(rows['veigar.R']['world_tests'])
        self.assertFalse(rows['veigar.W']['incomplete'])
        for name in ('amumu.W', 'nasus.R'):
            self.assertFalse(rows[name]['incomplete'])
            self.assertTrue(rows[name]['released'])
            self.assertTrue(rows[name]['world_tests'])
        self.assertNotIn('burn_final', rows['nasus.E']['rules'])
        w = rows['xinzhao.W']
        self.assertFalse(w['released'])
        self.assertIn('plan', w['gate'])
        self.assertTrue(w['world_tests'])
        self.assertTrue(w['checks'])
        sequence = self.report['matrix']['BasicEffect']['QueryArea']
        self.assertIn('xinzhao.W.slash_sequence', sequence['world'])
        self.assertNotIn('xinzhao.W.slash_sequence', sequence['released'])
        self.assertIn('xinzhao.W.slash_sequence', sequence['uses'])

    def test_partial_case_cannot_certify_omitted_effect(self):
        w = self.report['entries']['soraka.Q']
        self.assertTrue(w['incomplete'])
        self.assertTrue(w['world_tests'])
        self.assertTrue(w['rules']['travel']['gaps'])
        self.assertNotIn('Vision', w['rules']['travel']['tested_ops'])
        self.assertFalse(w['released'])
        cap = self.report['matrix']['BasicEffect']
        self.assertIn('soraka.Q.travel', cap['QueryArea']['world'])
        self.assertNotIn('soraka.Q.travel', cap['Vision']['world'])

    def test_p3_composed_contracts_survive_kit_registration(self):
        rows = self.report['entries']
        for slot in 'PQWER':
            entry = rows['nasus.' + slot]
            self.assertTrue(entry['contract'])
            self.assertTrue(entry['released'])
            if slot in 'PW':
                self.assertTrue(any(f'::p3_{slot.lower()}::' in name for name in entry['world_tests']))
                self.assertIn('nasus.' + slot, entry['legacy_binding_error'])
                self.assertEqual(entry['execution']['operations'], ['LifeSteal'] if slot == 'P'
                                 else ['MovementSpeed', 'AttackSpeed'])
                self.assertEqual(entry['execution']['entry'], 'OnStats' if slot == 'P' else 'OnRelease')
            elif slot == 'E':
                self.assertEqual(entry['execution']['entry'], 'OnRelease')
                self.assertEqual(entry['execution']['time'], 'Release + AreaStart')
                self.assertIn('CreateArea.delay_ms', entry['legacy_binding_error'])
            elif slot == 'R':
                self.assertEqual(entry['execution']['cooldown_slot'], 'Q')
                self.assertEqual(entry['execution']['time'], 'SpellDuration')
                self.assertIn('duration', entry['legacy_binding_error'])
            else:
                self.assertEqual(entry['execution']['entry'], 'OnRelease')
                self.assertEqual(entry['execution']['windup'], 'BasicAttack')
                self.assertEqual(entry['cooldown_start'], 'OnEffectEnd')
                self.assertIn('EmpowerAttack.permissions', entry['legacy_binding_error'])

    def test_cooldown_owners_are_explicit_and_scoped(self):
        rows = self.report['entries']
        self.assertEqual({name for name, e in rows.items() if e.get('cooldown_start') == 'OnEffectEnd'},
                         {'nasus.Q', 'jax.W', 'jax.E', 'kassadin.W', 'blitzcrank.E',
                          'gragas.W', 'xinzhao.Q', 'chogath.E'})
        for name, entry in rows.items():
            if entry['domain'] == 'live':
                delayed = name in {'nasus.Q','kassadin.W','blitzcrank.E'}
                self.assertEqual(entry['cooldown_start'], 'OnEffectEnd' if delayed else 'OnCast')
            if entry.get('cooldown_start') == 'OnEffectEnd':
                self.assertTrue(any('::p3_cooldown::' in case for case in entry['world_tests']))

    def test_direct_contract_is_independent_from_the_isolated_world(self):
        rows = self.report['entries']
        self.assertTrue(rows['veigar.Q']['contract'])
        self.assertTrue(rows['veigar.Q']['released'])
        self.assertTrue(rows['kassadin.E']['world_tests'])
        for hero in ('nasus','amumu','kassadin','blitzcrank','veigar'):
            for slot in 'PQWER':
                entry = rows[hero+'.'+slot]
                self.assertTrue(entry['contract'])
                self.assertTrue(entry['released'])
                self.assertFalse(entry['blockers'])
                for rule in entry['rules'].values():
                    self.assertFalse(rule['gaps'])
                    self.assertEqual(set(rule['tested_ops']),{op for op,_ in rule['operations']})

    def test_binding_diagnostics_follow_the_original_definition(self):
        rows = self.report['entries']
        self.assertTrue(rows['amumu.Q']['world_tests'])
        self.assertTrue(rows['amumu.Q']['contract'])
        self.assertTrue(rows['amumu.Q']['released'])
        for key, entry in rows.items():
            if entry['domain'] == 'item':
                continue
            if entry['contract']:
                self.assertIsNone(entry['binding_error'])
            else:
                self.assertIn(key, entry['binding_error'])

    def test_new_or_changed_kit_does_not_inherit_a_verified_sibling(self):
        reviews = copy.deepcopy(self.reviews)
        del reviews['lux.E']
        reviews['ahri.W']['signature'] = 'stale'
        entries = matrix(self.probe, reviews, self.passed)['entries']
        for key in ('lux.E', 'ahri.W'):
            self.assertFalse(entries[key]['reviewed'])
            self.assertFalse(entries[key]['ready'])
            self.assertFalse(entries[key]['world_tests'])
        self.assertTrue(entries['lux.Q']['reviewed'])

    def test_broken_test_reference_or_missing_binding_fails_closed(self):
        reviews = copy.deepcopy(self.reviews)
        world = reviews['lux.E']['world']
        case = next(iter(world))
        with self.assertRaisesRegex(ValueError, 'lux.E'):
            matrix(self.probe, reviews, self.passed - {case})
        world[case].append('unresolved_key')
        with self.assertRaisesRegex(ValueError, 'lux.E'):
            matrix(self.probe, reviews, self.passed)

    def test_probe_and_json_cannot_silently_diverge(self):
        probe = copy.deepcopy(self.probe)
        del probe['entries']['jax.E']
        with self.assertRaisesRegex(ValueError, 'jax.E'):
            matrix(probe, self.reviews, self.passed)
        probe = copy.deepcopy(self.probe)
        probe['entries']['ahri.W']['rules']['flames']['operations'].clear()
        with self.assertRaisesRegex(ValueError, 'ahri.W'):
            matrix(probe, self.reviews, self.passed)


if __name__ == '__main__':
    unittest.main()
