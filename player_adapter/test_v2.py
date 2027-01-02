"""Protocol V2 acceptance against the published core. No model or training."""
from unittest import TestCase
from unittest.mock import patch

from . import ALL, BLUE, RED, NONE, PlayerAdapter, _rift

Host, SCHEMA, reason = _rift.Host, _rift.SCHEMA, _rift.reason


class BoundaryTests(TestCase):
    def setUp(self):
        self.host = Host.published(threads=1)
        self.addCleanup(self.host.close)

    def test_host_clock_and_sparse_steps(self):
        h = self.host
        w = h.create([7])[0]
        p = PlayerAdapter(h, w)
        self.assertEqual(h.tick_ms, 33)
        with self.assertRaises(AttributeError):
            h.tick_ms = 1
        with self.assertRaises(AttributeError):
            w.tick = 10
        with self.assertRaises(AttributeError):
            p.action_delay_ticks = 3
        self.assertEqual(p.action_delay_ticks, 1)
        for bad in (1.5, -1, True, h.info["max_future_ticks"] + 1):
            with self.assertRaises(ValueError):
                PlayerAdapter(h, w, action_delay_ticks=bad)
        for arg in ({"ticks": 0}, {"ticks": True}, {"ticks": 3601}, {"observe": 1}):
            with self.assertRaises(ValueError):
                p.step({}, **arg)
        for arg in ("required", "action_delay_ticks"):
            with self.assertRaises(TypeError):
                p.step({}, **{arg: 1})
        with self.assertRaises(TypeError):
            h.step_ticks([w], 1, required=ALL)
        with self.assertRaises(TypeError):
            PlayerAdapter(h, w, mode="team")
        self.assertFalse(hasattr(p, "reset"))
        for i in range(4):
            row = p.step({} if i % 2 else {0: {"op": "Hold"}}, ticks=1, observe=NONE)
            self.assertEqual(row, dict(tick=i+1, advanced_ticks=1, status=0, winner=None,
                                       skipped=False, terminated=False, truncated=False))
        self.assertEqual(w.tick * h.tick_ms, 132)
        self.assertEqual(w.seq, [0]*10)
        self.assertEqual(p.step({}, ticks=996)["tick"] * h.tick_ms, 33000)

    def test_delayed_single_vs_four_with_pending_snapshot_and_replay(self):
        h = self.host
        a, b = h.create([17, 17])
        p, q = PlayerAdapter(h, a), PlayerAdapter(h, b)
        h.record(a)
        h.step_ticks([a, b], 100)
        learn = {1: {"op": "Learn", "slot": "Q"}}
        self.assertEqual(p.step(learn, ticks=1)["tick"], 101)
        self.assertEqual(p.observe(seat=1)["me"]["ranks"][0], 0)
        copy = h.restore(h.snapshot(a))
        recorded = h.replay(h.tape(a))
        for child in (copy, recorded):
            self.assertEqual(h.digest(a), h.digest(child))
        p.step({}, ticks=1)
        self.assertEqual(p.observe(seat=1)["me"]["ranks"][0], 1)
        for _ in range(2):
            p.step({}, ticks=1)
        self.assertEqual(q.step(learn)["tick"], 104)
        h.step_ticks([copy, recorded], 3)
        self.assertEqual(len({h.digest(w) for w in (a, b, copy, recorded)}), 1)
        self.assertEqual(a.seq, [0, 1] + [0]*8)
        self.assertEqual(h.digest(h.replay(h.tape(a))), h.digest(a))

    def test_consecutive_submission_and_explicit_zero_delay(self):
        h = self.host
        w = h.create([7001])[0]
        p = PlayerAdapter(h, w)
        h.step_ticks([w], 100)
        p.step({5: {"op": "Learn", "slot": "Q"}}, ticks=1)
        self.assertEqual(p.observe(seat=5)["me"]["ranks"][0], 0)
        p.step({5: {"op": "Q", "point": [0, 0]}}, ticks=1)
        me = p.observe(seat=5)["me"]
        self.assertEqual((me["ranks"][0], me["cooldowns"][0]), (1, 0))
        p.step({}, ticks=1)
        self.assertGreater(p.observe(seat=5)["me"]["cooldowns"][0], 0)
        self.assertEqual(w.seq, [0]*5+[2]+[0]*4)
        instant = PlayerAdapter(h, h.create([17])[0], action_delay_ticks=0)
        instant.step({1: {"op": "Learn", "slot": "W"}}, ticks=1)
        self.assertEqual(instant.observe(seat=1)["me"]["ranks"][1], 1)

    def test_only_one_step_ipc_and_one_view_per_world(self):
        h = self.host
        worlds = h.create(range(32))
        p = PlayerAdapter(h, worlds)
        with patch.object(h, "_request", wraps=h._request) as request, \
                patch.object(p, "_read", wraps=p._read) as read:
            initial = p.observe(seat=1)
            self.assertEqual(len(initial), 32)
            self.assertEqual(request.call_count, 1)
            p.observe(seat=6)
            self.assertEqual(request.call_count, 1)
            read.reset_mock()
            batch = [{} for _ in worlds]
            batch[0] = {1: {"op": "Stop"}, 6: {"op": "Stop"}}
            rows = p.step(batch)
            self.assertEqual(request.call_count, 2)
            self.assertEqual([r["tick"] for r in rows], [4]*32)
            self.assertEqual(read.call_count, 0)
            self.assertEqual([v["tick"] for v in p.observe(seat=0)], [4]*32)
            self.assertEqual(read.call_count, 32)
            self.assertEqual([v["tick"] for v in p.observe(seat=5)], [4]*32)
            self.assertEqual(read.call_count, 64)
            self.assertEqual(request.call_count, 2)
            self.assertEqual(sum(worlds[0].seq), 2)
            self.assertTrue(all(sum(w.seq) == 0 for w in worlds[1:]))
            for mask, first, other in ((BLUE, 1, 6), (RED, 6, 1), (NONE, 6, 1)):
                request.reset_mock()
                tick = p.step(batch, observe=mask)[0]["tick"]
                self.assertEqual(request.call_count, 1)
                self.assertEqual(p.observe(seat=first)[0]["tick"], tick)
                self.assertEqual(request.call_count, 1 + (mask == NONE))
                self.assertEqual(p.observe(seat=other)[0]["tick"], tick)
                self.assertEqual(request.call_count, 2)
                self.assertEqual(p.observe(seat=first)[0]["tick"], tick)
                self.assertEqual(request.call_count, 2)

    def test_fixed_index_and_terminal_boundaries(self):
        h = self.host
        worlds = h.create(range(32), limit_ms=330)
        h.reset(worlds[2], 2, limit_ms=165)
        p = PlayerAdapter(h, worlds)
        with self.assertRaises(ValueError):
            p.step([{}]*31)
        self.assertEqual([w.tick for w in worlds], [0]*32)
        batch = [{} for _ in worlds]
        p.step(batch)
        batch[2] = {5: {"op": "Learn", "slot": "Q"}}
        row = p.step(batch, observe=NONE)[2]
        self.assertEqual(row, dict(tick=5, advanced_ticks=1, status=0, winner=None,
                                   skipped=False, terminated=False, truncated=True))
        terminal = p.observe(seat=5)[2]
        self.assertEqual((terminal["tick"], terminal["me"]["ranks"][0]), (5, 0))
        batch[3] = {5: {"op": "Learn", "slot": "Q"}}
        seq = worlds[2].seq.copy()
        results = p.step(batch)
        self.assertEqual(len(results), 32)
        self.assertEqual(results[2], {**row, "skipped": True, "advanced_ticks": 0})
        self.assertEqual(worlds[2].seq, seq)
        next_view = p.observe(seat=5)
        self.assertEqual(len(next_view), 32)
        self.assertEqual(next_view[2], terminal)
        self.assertEqual(next_view[3]["me"]["ranks"][0], 1)
        self.assertEqual([i for i,r in enumerate(results) if not r["skipped"]],
                         [i for i in range(32) if i != 2])
        self.assertEqual(results[3]["advanced_ticks"], 2)
        sent = h.bytes_sent
        self.assertTrue(all(r["skipped"] for r in p.step(batch)))
        self.assertEqual(p.observe(seat=5)[2], terminal)
        self.assertEqual(sent, h.bytes_sent)

    def test_real_winner_then_skip(self):
        h = self.host
        w = h.create([42])[0]
        p = PlayerAdapter(h, [w])
        for _ in range(31):
            row, = p.step([{}], ticks=3600, observe=NONE)
            if row["truncated"] or row["terminated"]:
                break
        self.assertTrue(row["terminated"])
        self.assertIn(row["winner"], ("Blue", "Red"))
        self.assertFalse(row["truncated"] or row["skipped"])
        self.assertGreater(row["advanced_ticks"], 0)
        blue, = p.observe(seat=0)
        red, = p.observe(seat=5)
        self.assertEqual((blue["tick"], red["tick"]), (row["tick"], row["tick"]))
        self.assertEqual({blue["winner"], red["winner"]}, {"ally", "enemy"})
        self.assertEqual(row["winner"], "Blue" if blue["winner"] == "ally" else "Red")
        sent = h.bytes_sent
        self.assertEqual(p.step([{0: {"op": "Stop"}}]),
                         [{**row, "skipped": True, "advanced_ticks": 0}])
        self.assertEqual(sent, h.bytes_sent)

    def test_partial_failure_never_resends_successful_world(self):
        h = self.host
        a, b = h.create([9, 9])
        h.pause(a)
        p = PlayerAdapter(h, [a, b])
        rows = p.step([{}, {0: {"op": "Learn", "slot": "Q"}}])
        self.assertEqual(reason(rows[0]["status"]), "Paused")
        self.assertEqual((rows[0]["advanced_ticks"], rows[1]["tick"]), (0, 4))
        self.assertEqual((a.tick, b.tick), (0, 4))
        self.assertEqual([v["me"]["ranks"][0] for v in p.observe(seat=0)], [0, 1])
        h.pause(a, False)
        p.step([{}, {}])
        self.assertEqual((a.tick, b.tick), (4, 8))

    def test_list_shape_and_team_cache_invalidation(self):
        h = self.host
        a, b, c = h.create([7, 7, 7])
        for invalid in ([], [a, a]):
            with self.assertRaises(ValueError):
                PlayerAdapter(h, invalid)
        single = PlayerAdapter(h, a, action_delay_ticks=3)
        batch = PlayerAdapter(h, [b, c], action_delay_ticks=3)
        one = PlayerAdapter(h, [c])
        self.assertIsInstance(one.observe(seat=1), list)
        with self.assertRaises(ValueError):
            one.step({})
        with self.assertRaises(ValueError):
            single.step([{}])
        action = {1: {"op": "Learn", "slot": "Q"}}
        for x, n in [(action, 1), ({}, 2), ({}, 1)]:
            row = single.step(x, ticks=n)
            self.assertEqual(batch.step([x, x], ticks=n), [row, row])
            self.assertEqual(batch.observe(seat=1), [single.observe(seat=1)]*2)
        self.assertEqual(single.observe(seat=1)["me"]["ranks"][0], 1)
        self.assertEqual(len({h.digest(w) for w in (a, b, c)}), 1)
        b_view = batch.observe(seat=1)[0]
        h.reset(b, 8)
        self.assertEqual([v["tick"] for v in batch.observe(seat=1)], [0, 4])
        self.assertNotEqual(b_view, batch.observe(seat=1)[0])

    def test_same_seat_multiple_commands_retained_by_rust(self):
        h = self.host
        w = h.create([1])[0]
        h.record(w)
        commands = [w.command(0, "Learn", slot="W", tick=1),
                    w.command(0, "Cast", slot="W", point=(0, 0), tick=1)]
        first = h.step_ticks([w], 1, [commands])
        self.assertEqual(len(first.receipts), 2)
        self.assertEqual(first.seats[0, 0]["rank"].tolist(), [0]*4)
        view = h.step_ticks([w], 1)
        results = [(int(e["tick"]), int(e["seq"]), SCHEMA["events"][e["kind"]])
                   for e in view.since(0, 0) if e["flags"] & 1]
        self.assertEqual(results, [(1, 1, "Applied"), (1, 2, "Applied")])
        self.assertEqual(h.digest(w), h.digest(h.replay(h.tape(w))))

    def test_click_resolves_at_t_not_when_other_players_flash(self):
        h = self.host
        for x in (0, 550):
            with self.subTest(x=x):
                w = h.create([33], map_name="Fixture", roster=["Ashe","Garen","MasterYi","Ahri","Leona","Ezreal","Darius","Vi","Lux","Morgana"])[0]
                positions = [(0, [-500, 0]), (5, [x, 0]), (6, [x, 400])]
                h.step_ticks([w], 300, [[w.command(i, "Move", point=pos) for i, pos in positions]])
                p = PlayerAdapter(h, w)
                before = p.observe(seat=0)
                self.assertEqual(next(u["x"] for u in before["units"] if u["champion"] == "Ezreal"), x)
                # Commands from another controller execute in tick T. Our click
                # still sees the positions at the start of T and executes at T+1.
                h.submit([w], [[w.command(5, "Flash", point=[x+400, 0]),
                                w.command(6, "Flash", point=[x, 0])]])
                p.step({0: {"op": "RightClick", "point": [x, 0]}}, ticks=1, observe=NONE)
                after = p.observe(seat=0)
                on_point = next(u for u in after["units"] if u["x"] == x and u["y"] == 0)
                self.assertEqual(on_point["champion"], "Darius")
                self.assertIsNone(after["me"]["attack_target"])
                self.assertEqual(p.step({}, ticks=1)["status"], 0)
                target = p.observe(seat=0)["me"]["attack_target"]
                if x == 0:
                    self.assertEqual((target["champion"], target["x"]), ("Ezreal", 400))
                else:
                    self.assertNotIn("Ezreal", [u["champion"] for u in after["units"]])
                    self.assertIsNone(target)
                    self.assertNotEqual(h.observe([w]).seats[0, 0]["order"], 4)

    def test_transfer_cancels_pending_and_missed_target_is_silent(self):
        h = self.host
        w = h.create([77])[0]
        p = PlayerAdapter(h, w)
        p.observe(seat=1)
        p.step({1: {"op": "D", "point": [0, 0]}}, ticks=1)
        self.assertEqual(w.seq, [0]*10)
        p.step({1: {"op": "Learn", "slot": "Q"}}, ticks=1)
        h.transfer(w, 1)
        p.step({})
        self.assertEqual(p.observe(seat=1)["me"]["ranks"][0], 0)
        self.assertEqual(w.seq, [0]*10)
