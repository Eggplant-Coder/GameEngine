"""P3.4 package boundaries: one roster, two separate entry modes."""
import json
import sys
import unittest
from package import ENG, load, model_files, project_abilities, playable_keys

sys.path.insert(0, str(ENG))
from player_adapter import PlayerAdapter
from python.rift import Host


class RegisteredRoster(unittest.TestCase):
    def test_registered_seats_round_trip_in_the_published_host(self):
        picks = ['Ashe','Nasus','Amumu','Kassadin','Blitzcrank',
                 'Ezreal','Garen','Vi','Veigar','Morgana']
        seats = (1,2,3,4,8)
        with Host.published(threads=1) as host:
            world = host.create([7250], roster=picks)[0]
            adapter = PlayerAdapter(host, world)
            host.record(world)
            adapter.step({i: {'op':'Learn','slot':'Q'} for i in seats}, ticks=4)
            for i in seats:
                me = adapter.observe(seat=i)['me']
                self.assertEqual(me['champion'], picks[i])
                self.assertEqual(me['ranks'][0], 1)
            for clone in (host.restore(host.snapshot(world)), host.replay(host.tape(world))):
                self.assertEqual(host.digest(clone), host.digest(world))

    def test_live_manifest_keeps_seats_and_picks_distinct(self):
        wire = load(ENG / 'protocol/schema.json')
        self.assertEqual((wire['major'], wire['minor']), (3, 0))
        names = playable_keys(wire['champions'])
        self.assertEqual(names[10:15], ['nasus','amumu','kassadin','blitzcrank','veigar'])
        self.assertEqual(len(names),len(set(names)))
        self.assertIn(['roster','B',10],wire['sections']['config']['fields'])
        self.assertEqual([k['key'] for k in load(ENG/'content/abilities.json')],names)
        reserve = load(ENG/'content/reserve/manifest.json')
        self.assertFalse(set(names).intersection(reserve['labels']))

    def test_assets_stats_tooltips_and_all_five_slots_agree(self):
        assets = ENG / 'client/assets'
        names = playable_keys(load(ENG / 'protocol/schema.json')['champions'])
        display = load(assets/'models/champion-display.json')
        heights = load(ENG/'content/selection.json')['champion_heights']
        notes = load(ENG/'content/coverage.json')
        self.assertEqual(set(names),set(display))
        self.assertEqual(set(names),set(heights))
        self.assertEqual(set(names),set(notes))
        for hero in names:
            self.assertEqual(len(notes[hero]),5)
            self.assertIn(hero+'-base',list(model_files()))
        data = json.loads((assets/'ready-five/manifest.js').read_text('utf8').split('=',1)[1].strip().removesuffix(';'))
        for h in data:
            self.assertEqual(heights[h['key']],h['selection']['height'])
        veigar = next(k for k in load(ENG/'content/abilities.json') if k['key']=='veigar')
        ring = project_abilities([veigar])[0]['spells'][3]['stats']
        zone = veigar['spells'][3]['effects'][0]['basic_effects'][0]['CreateArea']
        self.assertEqual(ring['radius'],[zone['radius']])
        self.assertEqual(ring['inner'],[zone['shape']['Ring']['inner_radius']])

    def test_preview_uses_the_official_wasm_and_cannot_configure_live_games(self):
        entry = (ENG/'峽谷對戰.html').read_text('utf8')
        preview = (ENG/'client/ready-five/arena.html').read_text('utf8')
        for html in (entry,preview):
            for rel in ('./play/runtime.js','./client/ready-five/visuals.js','./client/ready-five/setup.js'):
                self.assertEqual(html.count(rel),1)
        self.assertNotIn('practice-data.js',entry)
        self.assertIn('practice-data.js',preview)
        self.assertNotIn('client/live.js',preview)
        self.assertNotIn('AGFzbQ', (ENG/'client/ready-five/practice-data.js').read_text('utf8'))

if __name__ == '__main__':
    unittest.main()
