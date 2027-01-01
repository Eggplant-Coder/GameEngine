"""Native LSB 3 tests. No trainer, bot, rendering, or external data required."""
import inspect
import subprocess
import unittest
from unittest.mock import patch

import numpy as np

from . import rift as api
import player_adapter as pa


def validate(tc, obs, n):
    tc.assertEqual(obs.layout, 'trusted_v2')
    for k, shape in dict(heroes=(n, 2, 10, 36), ally_r_ready=(n, 2, 5),
                         self_state=(n, 10, 28), skills=(n, 10, 4, 2),
                         inventory=(n, 10, 6, 2), summoners=(n, 10, 2, 4),
                         attack_target=(n, 10, 8), attack_target_mask=(n, 10)).items():
        array = getattr(obs, k)
        tc.assertEqual(array.shape, shape)
        tc.assertTrue(array.flags.c_contiguous)
        tc.assertFalse(array.flags.writeable)
        tc.assertEqual(array.dtype, np.bool_ if k in ('ally_r_ready', 'attack_target_mask') else np.float32)
    for k, width in (('units', 12), ('projectiles', 7), ('areas', 4)):
        data = getattr(obs, k)
        start, count = (getattr(obs, k+s) for s in ('_start', '_count'))
        tc.assertEqual(data.shape, (len(data), width))
        tc.assertEqual(len(data), len(getattr(obs.meta, k)))
        tc.assertEqual(data.dtype, np.float32)
        tc.assertTrue(data.flags.c_contiguous)
        tc.assertFalse(data.flags.writeable)
        tc.assertEqual(start.dtype, np.int64)
        tc.assertEqual(count.dtype, np.int64)
        tc.assertEqual(start.shape, (n, 2))
        tc.assertEqual(len(data), count.sum())
        np.testing.assert_array_equal(start.ravel(), np.cumsum(count)-count.ravel())
        for v in (start, count, getattr(obs.meta, k)):
            tc.assertFalse(v.flags.writeable)
    tc.assertFalse((obs.heroes[..., 34] * obs.heroes[..., 32]).any())
    np.testing.assert_array_equal(obs.heroes[..., 32], obs.heroes[..., 33] > 0)
    tc.assertEqual(obs.team_kills.shape, (n,2))
    tc.assertTrue((obs.kill_feed_count<=10).all())
    tc.assertFalse(obs.attack_target[~obs.attack_target_mask].any())
    tc.assertFalse((obs.units[:, 10] == 1).any())
    for k, shape in dict(world=(n,), teams=(n, 2), seats=(n, 10), heroes=(n, 2, 10)).items():
        v = getattr(obs.meta, k)
        tc.assertEqual(v.shape, shape)
        tc.assertFalse(v.flags.writeable)
    for a in (obs.valid, obs.status, obs.done, obs.tick):
        tc.assertEqual(a.shape, (n,))
        tc.assertFalse(a.flags.writeable)


class Trusted(unittest.TestCase):
    def setUp(self):
        self.host = self.enterContext(api.Host.published())

    def make(self, n=3):
        ws = self.host.create(list(range(400, 400+n)))
        return ws, pa.PlayerAdapter(self.host, ws)

    def test_new_pipe_and_defaults(self):
        self.assertEqual(api.VERSION, (4, 0))
        self.assertIn('observe_raw_trusted_v2', pa.PlayerAdapter.CAPABILITIES)
        for f in (api.Host, api.Host.published):
            self.assertEqual(inspect.signature(f).parameters['threads'].default, 12)
        self.assertEqual(self.host.info['workers'], 12)
        with api.Host() as h:
            self.assertEqual(h.info['workers'], 12)
        for threads in (1, 4, 6, 12):
            with api.Host(threads) as h:
                self.assertEqual(h.info['workers'], threads)
        # No explicit worker count on the Rust command line.
        start = subprocess.Popen
        def direct(args, **kwargs):
            return start(args[:2], **kwargs)
        with patch.object(subprocess, 'Popen', direct), api.Host() as h:
            self.assertEqual(h.info['workers'], 12)

    def test_none_does_not_transfer_placeholder_matrices(self):
        h = self.host
        ws,a = self.make(32)
        before = h.bytes_received
        b = h.step_ticks(ws,4,mask=0)
        self.assertLess(h.bytes_received-before, 4096)
        self.assertFalse(b.seats.tobytes().strip(b'\0'))
        self.assertEqual(b.raw.self_state.shape, (32,10,28))
        self.assertFalse(b.raw.valid.any())
        self.assertFalse(b.overflow)
        self.assertEqual(a.observe_raw().tick.tolist(),[4]*32)

    def test_nonheroes_do_not_repeat_empty_hero_records(self):
        ws,_=self.make(2)
        b=self.host.observe(ws)
        keys = set(b.raw.meta.units.dtype.names)
        self.assertFalse(keys & {'kills','deaths','assists','cs','items','champion','seat'})
        self.assertIn('site',keys)
        self.assertIn('locked_generation',keys)
        nonheroes=b.units[b.units['kind']!=0]
        self.assertTrue((nonheroes['seat']==api.NA).all())
        self.assertTrue((nonheroes['champion']==api.NA).all())
        self.assertFalse(nonheroes['items'].any())

    def test_hot_read_does_not_materialize_legacy_or_duplicate_ipc(self):
        for n in (1, 12, 32):
            ws, a = self.make(n)
            before = self.host._id
            with patch.object(a, '_read', side_effect=AssertionError), \
                 patch.object(api.Batch, 'entities', side_effect=AssertionError):
                obs = a.observe_raw()
                validate(self, obs, n)
                old = obs.heroes.tobytes()
                self.assertIs(obs, a.observe_raw())
                self.assertEqual(self.host._id, before+1)
                actions = [{} for _ in ws]
                actions[-1] = {1: dict(op='Move', point=[100, 200])}
                a.step(actions)
                after = a.observe_raw()
                self.assertEqual(self.host._id, before+2)
                self.assertIsNot(obs, after)
                self.assertEqual(old, obs.heroes.tobytes())
                self.assertEqual(len(after.meta.receipts), 1)
                validate(self, after, n)
                self.assertTrue(np.shares_memory(after.self_state, after.self_state[:, 1::5]))
                self.assertEqual(after.self_state[:, 1::5, pa.SelfF.HP].shape, (n, 2))
            self.assertEqual([r['tick'] for r in a.observe(seat=6)], [4]*n)
            self.assertEqual(self.host._id, before+2)
            for w in ws:
                self.host.release(w)

    def test_partial_step_cold_fill_once_and_gap(self):
        ws, a = self.make()
        for mask in (pa.NONE, pa.BLUE, pa.RED, pa.ALL):
            a.step([{0: dict(op='Stop')}, {}, {}], observe=mask)
            before = self.host._id
            raw = a.observe_raw()
            self.assertEqual(self.host._id, before+int(mask != pa.ALL))
            validate(self, raw, len(ws))
            self.assertEqual(len(raw.meta.receipts), 1)
            self.assertTrue(np.all(raw.meta.world['advanced'] == 4))
            self.assertTrue(np.all(raw.tick == ws[0].tick))
            self.assertTrue(np.all(raw.valid))
            self.assertIs(raw, a.observe_raw())
            self.assertEqual(raw.meta.world['mask'].tolist(), [pa.ALL]*3)
            if mask != pa.ALL:
                self.assertFalse(raw.event_valid.all())
                for i in (0, 1):
                    if not mask & (31 << (5*i)):
                        self.assertFalse(raw.meta.teams[:, i]['event_count'].any())
        self.assertTrue(raw.event_valid.all())

    def test_terminal_fixed_slots_rebase_no_duplicate_events(self):
        ws, a = self.make()
        for w, ticks in zip(ws, [11, 2, 10]):
            self.host.reset(w, 99, limit_ms=ticks*33)
        a.step([{}, {0: dict(op='Stop')}, {}])
        prev = a.observe_raw()
        self.assertEqual(prev.tick.tolist(), [4, 2, 4])
        self.assertEqual(len(prev.meta.receipts), 1)
        for ticks in ([8, 2, 8], [11, 2, 10], [11, 2, 10]):
            results = a.step([{}, {}, {}])
            before = self.host._id
            raw = a.observe_raw()
            validate(self, raw, 3)
            self.assertEqual(raw.active_world_indices.tolist(), [i for i, r in enumerate(results) if not r['skipped']])
            self.assertEqual(self.host._id, before)
            self.assertEqual(raw.tick.tolist(), ticks)
            self.assertEqual(raw.meta.teams[1]['event_count'].sum(), 0)
            self.assertEqual(len(raw.meta.receipts), 0)
            self.assertEqual(int(raw.meta.world[1]['advanced']), 0)
            np.testing.assert_array_equal(raw.heroes[1], prev.heroes[1])
        self.assertTrue(raw.done.all())
        self.assertTrue(raw.valid.all())
        self.assertFalse(raw.event_valid.any())
        self.host.reset(ws[1], 818)
        self.assertEqual(a.observe_raw().tick.tolist(), [11, 0, 10])

    def test_failed_neighbor_cannot_be_replayed(self):
        ws, a = self.make()
        a.observe_raw()
        self.host.pause(ws[1])
        results = a.step([{0: dict(op='Stop')}, {}, {}])
        self.assertTrue(results[1]['status'])
        before = self.host._id
        raw = a.observe_raw()
        self.assertEqual(raw.tick.tolist(), [4, 0, 4])
        self.assertEqual(raw.valid.tolist(), [True, False, True])
        self.assertEqual(raw.status.tolist(), [0, results[1]['status'], 0])
        self.assertFalse(raw.heroes[1].any())
        self.assertEqual(len(raw.meta.receipts), 1)
        self.assertEqual(self.host._id, before)
        self.host.pause(ws[1], False)
        a.step([{}, {}, {}])
        self.assertEqual(a.observe_raw().tick.tolist(), [8, 4, 8])

    def test_cache_invalidation_on_external_writes_and_release(self):
        w = self.host.create(73)[0]
        a = pa.PlayerAdapter(self.host, w)
        x = a.observe_raw()
        self.host.submit([w], [[w.command(0, 'Stop', tick=1)]])
        y = a.observe_raw()
        self.assertEqual(int(y.meta.seats[0,0]['last_seq']), 1)
        self.assertEqual(int(x.meta.seats[0,0]['last_seq']), 0)
        self.host.transfer(w, 0)
        self.assertNotEqual(a.observe_raw().meta.seats[0,0]['epoch'], y.meta.seats[0,0]['epoch'])
        self.host.reset(w, 401)
        self.assertNotEqual(a.observe_raw().meta.world[0]['generation'], y.meta.world[0]['generation'])
        self.host.release(w)
        for f in [a.observe_raw, lambda: a.observe(seat=0), lambda: a.step({})]:
            with self.assertRaises((ValueError, api.EngineError)):
                f()
        self.assertEqual(x.tick.tolist(), [0])

    def test_close_invalidates_hot_reads(self):
        _, a = self.make(1)
        a.observe(seat=0)
        self.host.close()
        with self.assertRaises((ValueError, api.EngineError)):
            a.observe(seat=0)

    def test_legacy_projection_keeps_public_types_order_and_isolated_values(self):
        w=self.host.create(7201)[0]
        a=pa.PlayerAdapter(self.host,w)
        self.host.step_ticks([w], self.host.ticks_for_ms(65_000))
        raw=a.observe_raw()
        before=raw.units.tobytes()
        old=a.observe(seat=1)
        self.assertGreater(len(old['units']),10)
        for unit in old['units']:
            self.assertIs(type(unit['level']),int)
            self.assertIs(type(unit['is_self']),bool)
            self.assertFalse({'id','generation','seat','ordinal','order_target'} & unit.keys())
            self.assertEqual(list(unit)[:8],
                             ['x','y','hp','max_hp','mana','max_mana','shield','magic_shield'])
            self.assertIs(type(unit['x']),float)
        keys=[tuple('' if v is None else str(v) if isinstance(v,dict) else v for v in u.values())
              for u in old['units']]
        self.assertEqual(keys,sorted(keys))
        old['units'][0].clear()
        old['scoreboard']['ally']['top']['items'][0] = -1
        old['me']['items'][0] = -1
        for seat in (0,1):
            another=a.observe(seat=seat)
            self.assertIn('x',another['units'][0])
            self.assertNotIn(-1,another['scoreboard']['ally']['top']['items'])
            self.assertNotIn(-1,another['me']['items'])
        self.assertIs(a.observe_raw(),raw)
        self.assertEqual(raw.units.tobytes(),before)

    def test_projection_and_protocol(self):
        ws, a = self.make()
        for mask in (0, 1, 31, 32, 513, 992, 1023):
            b = self.host.observe(ws, mask)
            validate(self, b.raw, 3)
            for seat in range(10):
                side = seat // 5
                if not (mask & (1 << seat)):
                    self.assertFalse(b.raw.self_state[:, seat].any())
                    self.assertFalse(b.seats[:, seat].tobytes().strip(b'\0'))
                    with self.assertRaises(PermissionError):
                        b.entities(0, seat)
                    continue
                units = b.entities(0, seat)
                u = units[(units['seat']==api.NA) & (units['hp']>0)]
                start = b.raw.units_start[0, side]
                sl = slice(start, start + b.raw.units_count[0, side])
                np.testing.assert_array_equal(u['id'], b.raw.meta.units[sl]['id'])
                np.testing.assert_array_equal(u['hp'], b.raw.units[sl, pa.UnitF.HP])
                self.assertEqual(b.raw.self_state[0,seat,pa.SelfF.HP], b.seats[0,seat]['hp'])
                np.testing.assert_array_equal(b.raw.heroes[0,side,:5,pa.HeroF.TEAM], 1)
            self.assertFalse(b.seats.flags.writeable)
            self.assertFalse(b.units.flags.writeable)
        self.assertEqual(pa.HeroF.DEAD, 32)
        self.assertEqual(pa.HeroF.RESPAWN_SECONDS, 33)
        self.assertNotIn('CURRENT', pa.HeroF.__members__)
        self.assertFalse({'seats', 'teams', 'units', 'missiles', 'areas'} & api.SCHEMA['sections'].keys())


    def test_hidden_death_and_respawn_leave_last_seen_unchanged(self):
        # Meet mid. Retreat to opposite sides. The red marksman then aggros
        # Gromp outside blue vision, dies and respawns, in a real Rift World.
        h = self.host
        w = h.create(42)[0]
        a = pa.PlayerAdapter(h,w)
        h.step_ticks([w],h.ticks_for_ms(16_000),[[
            w.command(0,'Move',point=(-300,300)), w.command(5,'Move',point=(300,-300))]])
        self.assertTrue(a.observe_raw().heroes[0,0,5,pa.HeroF.VISIBLE])
        h.step_ticks([w],h.ticks_for_ms(80_000),[[
            w.command(0,'Move',point=(-7031,6964)), w.command(5,'Move',point=(5400,762))]])
        before = a.observe_raw()
        last = before.heroes[0,0,5]
        self.assertGreater(last[pa.HeroF.AGE_SECONDS],0)
        self.assertFalse(before.meta.heroes[0,0,5]['present'])
        old_tick = int(before.meta.ghosts[before.meta.ghosts['seat']==5][0]['tick'])
        start = before.units_start[0,1]
        sl = slice(start,start+before.units_count[0,1])
        gromp = next(u for u in before.units[sl]
                     if u[pa.UnitF.MONSTER]==pa.CATEGORY_NAMES['monsters'].index('Gromp'))
        a.step({5:dict(op='RightClick',point=gromp[:2].tolist())},ticks=45)
        dead = revived = False
        for i in range(18):
            a.step({5:dict(op='Stop')} if not i else {},ticks=90)
            seen = a.observe_raw()
            current = seen.heroes[0,0,5]
            np.testing.assert_array_equal(last[:35],current[:35])
            self.assertAlmostEqual(float(current[35]),(w.tick-old_tick)*.033,places=4)
            self.assertFalse(current[32])
            self.assertFalse(seen.meta.heroes[0,0,5]['present'])
            if seen.self_state[0,5,pa.SelfF.HP] <= 0:
                dead = True
                self.assertTrue(seen.self_state[0,5,pa.SelfF.RESPAWN_SECONDS]>0)
                self.assertFalse(seen.heroes[0,1,0,pa.HeroF.VISIBLE])
                self.assertTrue(a.observe(seat=6)['scoreboard']['ally']['bot']['current'])
                self.assertFalse(a.observe(seat=0)['scoreboard']['enemy']['bot']['current'])
            elif dead:
                revived = True
                break
        self.assertTrue(dead and revived)
        a.step({0:dict(op='RightClick',point=last[:2].tolist())})
        self.assertEqual(a.observe_raw().meta.seats[0,0]['order'],2)

    def test_hidden_spawn_and_same_champion_are_view_local(self):
        h = self.host
        w = h.create(42, roster=[0]*10)[0]
        a = pa.PlayerAdapter(h,w)
        state = a.observe_raw()
        self.assertEqual(state.heroes[0,0,:5,12].tolist(),[1]*5)
        self.assertEqual(len(np.unique(state.meta.heroes['id'][0,0,:5])),5)
        h.step_ticks([w],h.ticks_for_ms(36000))
        before = a.observe_raw()
        h.reset(w,42,roster=[0]*10)
        pos = a.observe_raw().self_state[0,5,:2].tolist()
        h.step_ticks([w],h.ticks_for_ms(36000),[[w.command(5,'Ward',point=pos)]])
        after = a.observe_raw()
        self.assertGreater(after.units_count[0,1], before.units_count[0,1])
        np.testing.assert_array_equal(before.heroes[0,0],after.heroes[0,0])
        np.testing.assert_array_equal(before.self_state[0,:5],after.self_state[0,:5])
        np.testing.assert_array_equal(before.units[:before.units_count[0,0]],after.units[:after.units_count[0,0]])

    def test_old_frame_survives_control_change_and_detach(self):
        h=self.host
        w=h.create(713)[0]
        a=pa.PlayerAdapter(h,w)
        cold=a.observe_raw()
        stream=h.foreground(w)
        try:
            with self.assertRaises(api.EngineError):
                a.observe_raw()
            stream.send(dict(op='start',seat=0,mask=1022,period=18))
            stream.read()
        finally:
            h.detach(w,stream)
        self.assertIsNot(cold, a.observe_raw())
        self.assertEqual(cold.tick.tolist(),[0])
        self.assertEqual(a.observe_raw().tick.tolist(),[w.tick])
        self.assertEqual(a.observe_raw().meta.seats[0]['epoch'].tolist(),w.epoch)

    def test_invalid_sections_do_not_expose_stale_or_misaligned_rows(self):
        ws,_ = self.make()
        b=self.host.observe(ws)
        for key in ('meta_units','meta_heroes','heroes','meta_seats','self_state','results','merge'):
            broken = dict(b._sections)
            broken[key] = broken[key][:-1]
            with self.assertRaises(api.EngineError,msg=key):
                api.Batch(len(ws),broken)
        for name in ('unit_start','live_start','shot_count','area_start','event_count','ghost_start'):
            broken=dict(b._sections)
            broken['meta_teams']=b._sections['meta_teams'].copy()
            broken['meta_teams'][name][0]=api.NA
            with self.assertRaises(api.EngineError,msg=name):
                api.Batch(len(ws),broken)
        for name in ('unit_values','meta_units','meta_heroes','heroes','self_state','merge'):
            self.assertFalse(b._sections[name].flags.writeable)
        broken = dict(b._sections)
        broken['meta_units']=b._sections['meta_units'].copy()
        broken['meta_units']['ordinal'][0] = broken['meta_units']['ordinal'][1]
        with self.assertRaises(api.EngineError):
            api.Batch(len(ws),broken).units

    def test_overflow_commits_once_and_only_subdivides_observe(self):
        ws,a=self.make(2)
        h=self.host
        exchange=h._request
        counts=[]
        def cap(op,n,**sections):
            counts.append((op,n))
            ordinary=exchange(op,n,**sections)
            if n<=1:
                return ordinary
            # Simulate the bounded reply after a real step. The Rust test
            # asserts this same layout with a reduced limit.
            out={k:ordinary[k].copy() for k in ('results','receipts','merge') if k in ordinary}
            out['merge']['overflow']=1
            out['results']['mask']=0
            return out
        with patch.object(h,'_request',side_effect=cap):
            result=a.step([{0:dict(op='Stop')},{}])
            self.assertEqual([r['tick'] for r in result],[4,4])
            obs=a.observe_raw()
            self.assertIs(a.observe_raw(),obs)
        self.assertEqual(counts,[('step',2),('observe',2),('observe',1),('observe',1)])
        self.assertTrue(obs.overflow)
        self.assertTrue(obs.valid.all())
        self.assertFalse(obs.event_valid.any())
        self.assertEqual(len(obs.meta.receipts),1)
        self.assertEqual(len(obs.meta.events),0)
        self.assertEqual(obs.meta.world['advanced'].tolist(),[4,4])
        a.step([{},{}])
        self.assertEqual(a.observe_raw().tick.tolist(),[8,8])

    def test_lagging_event_cursor_reports_gap_once(self):
        w = self.host.create(108)[0]
        a = pa.PlayerAdapter(self.host, w, action_delay_ticks=0)
        for _ in range(220):
            r = a.step({s: dict(op='Stop') for s in range(10)}, ticks=1, observe=pa.NONE)
            self.assertEqual(r['status'], 0)
        # The read-only fill cannot advance the consumer's event cursors.
        snap = a.observe_raw()
        self.assertFalse(snap.event_valid.any())
        self.assertEqual(len(snap.meta.events), 0)
        self.assertEqual(w.after, [0, 0])
        a.step({}, ticks=1)
        raw = a.observe_raw()
        self.assertGreater(raw.dropped, 0)
        self.assertEqual(raw.dropped, sum(int(t['first_event'])-1 for t in raw.meta.teams[0]))
        for t in raw.meta.teams[0]:
            begin, count = int(t['event_start']), int(t['event_count'])
            np.testing.assert_array_equal(raw.meta.events['id'][begin:begin+count],
                                          np.arange(int(t['first_event']), int(t['next_event'])))
        self.assertIs(raw, a.observe_raw())
        a.step({}, ticks=1)
        following = a.observe_raw()
        self.assertEqual(following.dropped, 0)
        self.assertEqual(len(following.meta.events), 0)
        self.assertGreater(len(raw.meta.events), 0)


if __name__ == '__main__':
    unittest.main()
