"""V7 cross-layer contracts. These run against the installed native package."""
import json
import unittest

import numpy as np

from . import rift as api
import player_adapter as pa


class PublicObservations(unittest.TestCase):
    def setUp(self):
        self.h = self.enterContext(api.Host.published(2))

    def test_seat_owns_role_and_summoners_even_with_ten_identical_picks(self):
        world = self.h.create(7001, roster=['Veigar'] * 10)[0]
        player = pa.PlayerAdapter(self.h, world)
        raw = player.observe_raw()
        roles = ('top', 'jungle', 'mid', 'bot', 'support')
        for seat in range(10):
            obs = player.observe(seat=seat)
            self.assertEqual(tuple(obs['scoreboard']['ally']), roles)
            self.assertEqual(obs['me']['champion'], 'Veigar')
            expected = ('Smite', 'Flash') if seat in (1, 6) else ('Flash', 'Heal')
            self.assertEqual(tuple(v['name'] for v in obs['me']['summoners'].values()), expected)
            self.assertEqual(tuple(pa.CATEGORY_NAMES['summoners'][int(v)]
                                   for v in raw.summoners[0, seat, :, pa.SummonerF.NAME]), expected)
        player.step({seat: {'op': 'Buy', 'item': 1101} for seat in range(10)})
        for seat in range(10):
            self.assertEqual(1101 in player.observe(seat=seat)['me']['items'], seat in (1, 6))

    def tower(self, n=1):
        ws = self.h.create(range(42,42+n), roster=['Ashe','Garen','MasterYi','Ahri','Leona','Ezreal','Darius','Vi','Lux','Morgana'])
        for w in ws:
            self.h.record(w)
        b = self.h.step_ticks(ws,485,[[w.command(0,"Move",point=(-300,300)),
                                      w.command(5,"Move",point=(300,-300))] for w in ws])
        self.h.step_ticks(ws,33,[[w.command(0,"Attack",target=(int(row["id"]),int(row["generation"])))]
                                  for w,row in zip(ws,b.seats[:,5])])
        self.h.step_ticks(ws,226,[[w.command(0,"Stop"),w.command(5,"Move",point=(-1400,930))]
                                   for w in ws])
        return ws

    def test_contract_and_r006_recording(self):
        h = self.h
        self.assertEqual((api.VERSION,pa.PlayerAdapter.API_VERSION), ((5,0),3))
        self.assertIn("observe_raw_trusted_v2",pa.PlayerAdapter.CAPABILITIES)
        self.assertNotIn("observe_raw_trusted_v1",pa.PlayerAdapter.CAPABILITIES)
        self.assertEqual(h.info['layout'],'trusted_v2')
        self.assertEqual([f.name for f in pa.HeroF][28:],
            "KILLS DEATHS ASSISTS CS DEAD RESPAWN_SECONDS VISIBLE AGE_SECONDS".split())
        src = api.ROOT/'releases/R006.A001.B0007'
        with self.assertRaises(api.EngineError):
            h.replay((src/'sample.lrp').read_bytes())
        world = h.create(42)[0]
        snap = h.snapshot(world)
        self.assertEqual(snap[:4],b'LS14')
        for magic in [b'LS12',b'LS13']:
            with self.assertRaises(api.EngineError):
                h.restore(magic+snap[4:])

    def test_tower_source_and_two_views_share_one_notice(self):
        h = self.h
        ws = self.tower(3)
        a = pa.PlayerAdapter(h,ws)
        a.step([{}]*3)
        ipc=h._id
        r = a.observe_raw()
        self.assertEqual(r.kill_feed.shape,(3,10))
        self.assertEqual(r.kill_feed.dtype.itemsize,8)
        self.assertEqual(r.kill_feed.dtype.names,('killer_seat','victim_seat','assist_mask','age_seconds'))
        self.assertFalse(r.kill_feed.flags.writeable)
        self.assertFalse(r.team_kills.flags.writeable)
        self.assertEqual(r.team_kills.tolist(),[[1,0]]*3)
        self.assertEqual(r.kill_feed_count.tolist(),[1]*3)
        self.assertEqual(r.winner.tolist(),[api.NA]*3)
        self.assertEqual(r.heroes.shape,(3,2,10,36))
        for i in range(3):
            k=r.kill_feed[i,0]
            self.assertEqual(k.tolist()[:3],(0,5,0))
            self.assertAlmostEqual(float(k['age_seconds']),.066,places=6)
            for side in range(2):
                team = r.meta.teams[i,side]
                self.assertEqual(team['death_count'],1)
                detail=r.meta.deaths[team['death_start']]
                e = r.meta.events[detail['event_row']]
                self.assertEqual(e['kind'],api.SCHEMA['events'].index('Death'))
                self.assertGreaterEqual(int(e['source']),10)
                self.assertEqual(detail['killer_seat'],0)
                self.assertEqual(detail['assist_mask'],0)
                self.assertEqual(r.heroes[i,side,5*side,28],1)
                self.assertEqual(r.heroes[i,side,5-5*side,29],1)
                self.assertEqual(r.heroes[i,side,5-5*side,32:35].tolist(),[1,10,0])
        blue,red=a.observe(seat=1)[0],a.observe(seat=6)[0]
        self.assertEqual(blue['team_kills'],[1,0])
        self.assertEqual(red['team_kills'],[0,1])
        for o,who,dead in [(blue,0,5),(red,5,0)]:
            k=o['kill_feed'][0]
            self.assertEqual((k['killer_row'],k['victim_row'],k['assist_rows']),(who,dead,[]))
            self.assertNotIn('death_id',json.dumps(o))
        self.assertTrue(blue['scoreboard']['enemy']['top']['dead'])
        self.assertEqual(blue['scoreboard']['enemy']['top']['respawn_seconds'],10)
        self.assertEqual(h._id,ipc)
        restored=h.restore(h.snapshot(ws[0]))
        replayed=h.replay(h.tape(ws[0]))
        for other in (restored,replayed):
            copy=pa.PlayerAdapter(h,other).observe_raw()
            np.testing.assert_array_equal(copy.heroes[0],r.heroes[0])
            np.testing.assert_array_equal(copy.kill_feed[0],r.kill_feed[0])
        a.step([{}]*3,ticks=150,observe=pa.NONE)
        expired=a.observe_raw()
        self.assertFalse(expired.kill_feed_count.any())
        self.assertTrue(expired.heroes[0,0,5,32])
        self.assertFalse(expired.event_valid.any())
        self.assertEqual(len(expired.meta.deaths),0)
        a.step([{}]*3,ticks=160)
        returned=a.observe_raw()
        self.assertFalse(returned.heroes[0,0,5,32:35].any())
        self.assertEqual(returned.heroes[0,0,5,29],1)
        self.assertEqual(int(r.kill_feed_count[0]),1)

    def test_partial_fill_and_terminal_rebase(self):
        for mask in (pa.NONE,pa.BLUE,pa.RED,pa.ALL):
            h=self.h
            ws=self.tower(2)
            end=h.create(77,limit_ms=33)[0]
            a=pa.PlayerAdapter(h,[ws[0],end,ws[1]])
            a.step([{}]*3,observe=mask)
            first=a.observe_raw()
            self.assertEqual(first.kill_feed_count.tolist(),[1,0,1])
            self.assertEqual(len(first.meta.deaths),2*int(bool(mask&pa.BLUE))+2*int(bool(mask&pa.RED)))
            for detail in first.meta.deaths:
                self.assertEqual(first.meta.events[detail['event_row']]['kind'],5)
            a.step([{}]*3,observe=mask)
            r=a.observe_raw()
            self.assertEqual(r.active_world_indices.tolist(),[0,2])
            self.assertEqual(r.team_kills.tolist(),[[1,0],[0,0],[1,0]])
            self.assertEqual(r.kill_feed_count.tolist(),[1,0,1])
            self.assertEqual(len(r.meta.deaths),0)
            self.assertEqual(len(r.meta.events[r.meta.events['kind']==5]),0)

    def test_partial_mask_permutation_malformed_and_zero_views(self):
        w=self.tower()[0]
        self.h.step_ticks([w],4,mask=0)
        b=self.h.observe([w],mask=1)
        self.assertEqual(b.raw.team_kills.tolist(),[[1,0]])
        self.assertEqual(b.raw.kill_feed_count.tolist(),[1])
        self.assertFalse(b.raw.heroes[:,1].any())
        self.assertFalse(b.teams['kills'][0,1].any())
        self.assertEqual(b.teams['kills'][0,0].tolist(),[1,0])
        for k,field,bad in [('kill_feed','killer_seat',10),('kill_feed','assist_mask',1),
                            ('kill_feed','assist_mask',32),('kill_feed','assist_mask',1024),
                            ('kill_feed','age_seconds',float('nan')),('kill_feed_count','value',11),
                            ('meta_deaths','event_row',api.NA),('meta_teams','death_count',api.NA)]:
            with self.subTest(field=field,bad=bad), self.assertRaises(api.EngineError):
                malformed=dict(b._sections)
                malformed[k]=malformed[k].copy()
                malformed[k][field][0]=bad
                api.Batch(1,malformed)
        empty=self.h.observe([w],mask=0).raw
        self.assertFalse(empty.team_kills.any())
        self.assertFalse(empty.kill_feed_count.any())

    def test_mask_projection_all_160_sets_and_both_viewpoints(self):
        # Use an actual typed feed record, varying only its valid seat codes.
        raw = self.h.step_ticks(self.tower(),4).raw
        self.assertEqual(raw.kill_feed_count.tolist(),[1])
        import dataclasses
        for k in range(10):
            v=(k+5)%10
            others=[i for i in range(10) if i!=k and i//5==k//5]
            for bits in range(16):
                seats=[s for i,s in enumerate(others) if bits & (1<<i)]
                mask=sum(1 << s for s in seats)
                self.assertTrue(api._credit_valid(k,v,mask))
                self.assertFalse(api._credit_valid(k,v,mask | (1<<k)))
                self.assertFalse(api._credit_valid(k,v,mask | (1<<v)))
                feed=raw.kill_feed.copy()
                feed[0,0]=(k,v,mask,.132)
                changed=dataclasses.replace(raw,kill_feed=feed)
                for side in (0,1):
                    notice=pa.PlayerAdapter._notices(changed,0,side)[0]
                    self.assertEqual(sorted((s+5*side)%10 for s in notice['assist_rows']),seats)
                    self.assertEqual((notice['killer_row']+5*side)%10,k)
                    self.assertEqual((notice['victim_row']+5*side)%10,v)

    def test_cast_is_remembered_but_cannot_reappear_as_live_or_clickable(self):
        h=self.h
        w=h.create(42, roster=['Ashe','Garen','MasterYi','Ahri','Leona','Ezreal','Darius','Vi','Lux','Morgana'])[0]
        a=pa.PlayerAdapter(h,w)
        h.step_ticks([w],h.ticks_for_ms(18750),[[
            w.command(0,'Move',point=(-530,400)),w.command(6,'Move',point=(450,-440)),
            w.command(6,'Learn',slot='E')]])
        # Do not prefetch an observation while the caster is visible.
        h.step_ticks([w],2,[[w.command(6,'Cast',slot='E',point=(50,-140))]],mask=0)
        h.step_ticks([w],1,[[w.command(0,'Flash',point=(-1400,1200))]],mask=0)
        obs=a.observe_raw()
        old=obs.heroes[0,0,6]
        self.assertEqual(old[pa.HeroF.VISIBLE],0)
        self.assertEqual(old[pa.HeroF.CAST_SLOT],3)
        self.assertEqual(old[pa.HeroF.RADIUS],535)
        self.assertAlmostEqual(float(old[pa.HeroF.AGE_SECONDS]),.033,places=6)
        self.assertFalse(obs.meta.heroes[0,0,6]['present'])
        public=a.observe(seat=0)
        ghost=next(g for g in public['last_seen'] if g['champion']=='Darius')
        self.assertEqual(ghost['last_cast_pose']['indicator'],'cone')
        self.assertNotIn('cast_pose',ghost)
        self.assertFalse(any(u['champion']=='Darius' for u in public['units']))
        a.step({0:dict(op='RightClick',point=old[:2].tolist())},ticks=25)
        self.assertEqual(a.observe_raw().meta.seats[0,0]['order'],2)
        np.testing.assert_array_equal(old[:28],a.observe_raw().heroes[0,0,6,:28])

    def test_opening_lineup_is_public_without_creating_vision(self):
        picks = [
            'Nasus', 'Amumu', 'Veigar', 'Ahri', 'Lux',
            'Ezreal', 'Garen', 'Vi', 'Kassadin', 'Blitzcrank']
        world = self.h.create(42, roster=picks)[0]
        adapter = pa.PlayerAdapter(self.h, world)
        raw = adapter.observe_raw()
        self.assertEqual(raw.heroes.shape, (1, 2, 10, 36))
        for viewer, side in ((1, 0), (6, 1)):
            obs = adapter.observe(seat=viewer)
            self.assertEqual(obs['tick'], 0)
            self.assertEqual(obs['last_seen'], [])
            for j, row in enumerate(raw.heroes[0, side]):
                expected = picks[(j + 5 * side) % 10]
                team = 'ally' if j < 5 else 'enemy'
                board = obs['scoreboard'][team][pa.ROLES[j % 5]]
                self.assertEqual(pa.CATEGORY_NAMES['champions'][int(row[pa.HeroF.CHAMPION])], expected)
                self.assertEqual(board['champion'], expected)
                self.assertEqual(row[pa.HeroF.TEAM], 1 if j < 5 else 2)
                if j >= 5:
                    self.assertFalse(raw.meta.heroes[0, side, j]['present'])
                    hidden = np.zeros(36, dtype=row.dtype)
                    hidden[pa.HeroF.CHAMPION] = row[pa.HeroF.CHAMPION]
                    hidden[pa.HeroF.TEAM] = 2
                    hidden[pa.HeroF.AGE_SECONDS] = -1
                    np.testing.assert_array_equal(row, hidden)
                    self.assertFalse(board['visible'] or board['current'])
                    self.assertEqual(board['items'], [0] * 6)
                    self.assertFalse(any(u['champion'] == expected for u in obs['units']))
        # Only the opposing player's view supplies these coordinates.
        enemy = adapter.observe(seat=6)['me']
        adapter.step({1: {'op': 'RightClick', 'point': [enemy['x'], enemy['y']]}})
        self.assertIsNone(adapter.observe(seat=1)['me']['attack_target'])
        self.assertEqual(self.h.observe([world], mask=1 << 1).seats[0, 1]['order'], 2)

    def test_unseen_and_full_last_visible_row(self):
        h=self.h
        w=h.create(42, roster=['Ashe','Garen','MasterYi','Ahri','Leona','Ezreal','Darius','Vi','Lux','Morgana'])[0]
        a=pa.PlayerAdapter(h,w)
        self.assertEqual(a.observe_raw().heroes[0,0,5,35],-1)
        h.step_ticks([w],485,[[w.command(0,'Move',point=(-300,300)),w.command(5,'Move',point=(300,-300))]])
        before=a.observe_raw()
        self.assertEqual(before.heroes[0,0,5,34],1)
        h.step_ticks([w],110,[[w.command(0,'Move',point=(-7031,6964)),w.command(5,'Move',point=(5400,762))]])
        frozen=a.observe_raw().heroes[0,0,5]
        self.assertEqual(frozen[34],0)
        self.assertGreater(frozen[35],0)
        self.assertGreater(frozen[3],0)
        self.assertGreater(frozen[4],0)
        self.assertEqual(frozen[10],1)
        h.step_ticks([w],11)
        after=a.observe_raw().heroes[0,0,5]
        np.testing.assert_array_equal(frozen[:32],after[:32])
        self.assertAlmostEqual(float(after[35]-frozen[35]),.363,places=5)
        board=a.observe(seat=1)['scoreboard']['enemy']['top']
        self.assertFalse(board['visible'])
        self.assertFalse(board['current'])
        self.assertEqual(board['cs'],int(after[31]))

if __name__=='__main__':
    unittest.main()
