"""Single-world checks against the published pipe. No client or controller."""
import unittest

from rift import BatchError, Host, SCHEMA, reason


class SingleMatch(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.host = Host.published(threads=1)
        cls.addClassCleanup(cls.host.close)
        cls.w = cls.host.create([42])[0]
        cls.addClassCleanup(cls.host.release, cls.w)

    def setUp(self):
        self.host.reset(self.w, 42)

    def send(self, op, expected="Applied", **kwargs):
        cmd = self.w.command(0, op, **kwargs)
        frame = self.host.step_ticks([self.w], 1, [[cmd]], mask=1)
        results = []
        for e in frame.events:
            if e["seq"] == self.w.seq[0] and e["flags"] & 1:
                kind = SCHEMA["events"][e["kind"]]
                results.append(reason(e["detail"]) if kind == "Rejected" else kind)
        self.assertEqual(results, [expected], op)
        return frame.seats[0, 0]

    def test_clock_hold_stop(self):
        ticks = []
        for i in range(8):
            cmd = self.w.command(0, "Hold" if i else "Move", point=(0, 0))
            frame = self.host.step_ticks([self.w],4, [[cmd]], mask=1)
            ticks.append(self.w.tick)
            x = frame.seats[0, 0]["x"]
            if i:
                self.assertGreater(x, previous)
            previous = x
        self.assertEqual(ticks, list(range(4,33,4)))
        stopped = self.send("Stop")
        after = self.host.step_ticks([self.w],4, mask=1).seats[0, 0]
        self.assertEqual(tuple(stopped[["x", "y"]]), tuple(after[["x", "y"]]))

    def test_income_wave_and_recall_boundaries(self):
        h, w = self.host, self.w
        self.assertEqual(h.tick_ms, 33)
        for n in range(1, 3):
            boundary = h.ticks_for_ms(30000*n)
            h.step_ticks([w], boundary-w.tick, mask=0)
            self.assertEqual(h.inspect(w)["waves"], n-1)
            h.step_ticks([w], 1, mask=0)
            self.assertEqual(h.inspect(w)["waves"], n)

        for n in range(12):
            boundary = h.ticks_for_ms(65000 + 500*n)
            before = h.step_ticks([w], boundary-w.tick, mask=1)
            after = h.step_ticks([w], 1, mask=1)
            self.assertAlmostEqual(float(before.seats[0, 0]["gold"]), 500 + 1.02*n, places=4)
            self.assertAlmostEqual(float(after.seats[0, 0]["gold"]), 500 + 1.02*(n+1), places=4)

        h.reset(w, 42)
        def xy(frame):
            me = frame.seats[0, 0]
            return (me["x"], me["y"])
        home = xy(h.observe([w], mask=1))
        away = xy(h.step_ticks([w], 60, [[w.command(0, "Move", point=(0, 0))]], mask=1))
        self.assertNotEqual(away, home)
        start = w.tick
        me = self.send("Recall")
        self.assertEqual(int(me["recall"]), start+258)
        before = h.step_ticks([w], 257, mask=1)
        self.assertEqual(xy(before), away)
        self.assertEqual(w.tick, start+258)
        after = h.step_ticks([w], 1, mask=1)
        self.assertEqual(xy(after), home)
        self.assertEqual(int(after.seats[0, 0]["recall"]), 0)

    def test_admission_atomicity(self):
        enemy = self.host.observe([self.w], mask=1 << 5).seats[0, 5]
        hidden = (int(enemy["id"]), int(enemy["generation"]))
        before = self.host.digest(self.w)
        for op, args, code in [
            ("Attack", dict(target=hidden), "InvalidTarget"),
            ("Smite", dict(target=hidden), "InvalidTarget"),
            ("Cast", dict(slot="Q", target=hidden), "InvalidTarget"),
            ("Move", dict(point=(9999, 0)), "InvalidPoint"),
            ("Move", dict(point=(float("nan"), 0)), "InvalidPoint"),
            ("Learn", dict(slot=4), "InvalidCommand"),
        ]:
            orders = [self.w.command(0, "Move"), self.w.command(0, op, **args)]
            with self.assertRaises(BatchError) as ex:
                self.host.step_ticks([self.w],4, [orders], mask=1)
            self.assertEqual(ex.exception.codes, [code])
            self.assertEqual(ex.exception.batch.results[0]["rejected_index"], 1)
            self.assertEqual(self.w.tick, 0)
            self.assertEqual(self.host.digest(self.w), before)

    def test_execution_events(self):
        self.send("Cast", "Unlearned", slot="W", point=(0, 0))
        self.send("Learn", slot="W")
        self.send("Learn", "NoSkillPoint", slot="Q")
        self.send("Buy", "UnknownItem", item=65535)
        self.send("Buy", item=2003)
        self.send("UseItem", slot=0)
        self.send("Buy", item=2003)
        self.send("Sell", slot=0)
        self.send("Heal", point=(0, 0))
        self.send("Heal", "Cooldown", point=(0, 0))
        self.send("Recall")
        self.send("AttackMove", point=(0, 0))
        self.send("Stop")
        me = self.send("Flash", point=(0, 0))
        self.send("Ward", "OutOfRange", point=(0, 0))
        self.send("Ward", point=(me["x"], me["y"]))

    def test_opening_wave_hits_a_stationary_enemy_on_each_lane(self):
        # Isolated positions on the actual first-wave paths before the armies meet.
        for lane, x, y, arrival_ms in [(0, -6206, -1055, 44000), (1, -544, 476, 45000),
                                    (2, 920, 6207, 44000)]:
            with self.subTest(lane=lane):
                self.host.reset(self.w, 42)
                move = self.w.command(5, "Move", point=(x, y))
                b = self.host.step_ticks([self.w], self.host.ticks_for_ms(arrival_ms - 2500), [[move]], mask=33)
                hero = b.seats[0, 5]
                self.assertEqual((hero["x"], hero["y"]), (x, y))
                wave = {(u["id"], u["generation"]) for u in b.entities(0, 0)
                        if u["team"] == 0 and u["lane"] == lane
                        and u["kind"] == SCHEMA["units"].index("Melee")}
                b = self.host.step_ticks([self.w], self.host.ticks_for_ms(5000), mask=33)
                self.assertTrue(any(
                    e["kind"] == SCHEMA["events"].index("Hit")
                    and (e["source"], e["source_generation"]) in wave
                    and (e["target"], e["target_generation"]) == (hero["id"], hero["generation"])
                    and e["value"] > 0 for e in b.since(0, 5)
                ))
                self.assertLess(b.seats[0, 5]["hp"], hero["hp"])

    def test_first_wave_and_visible_enemy(self):
        def minions(n):
            units = self.host.step_ticks([self.w], n, mask=1).entities(0, 0)
            return units[(units["kind"] >= 1) & (units["kind"] <= 4)]

        wave = minions(self.host.ticks_for_ms(38350))
        self.assertEqual(len(wave), 18)
        self.assertFalse(wave["can_target"].any())
        wave = minions(self.host.ticks_for_ms(60000) - self.w.tick)
        self.assertTrue((wave["hp"] < wave["max_hp"]).any())
        enemy = wave[wave["can_target"] != 0][0]
        self.assertEqual(enemy["team"], 1)
        self.send("Attack", target=(enemy["id"], enemy["generation"]))


if __name__ == "__main__":
    unittest.main()
