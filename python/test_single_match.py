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
            frame = self.host.step_decision([self.w], [[cmd]], mask=1, required=1)
            ticks.append(self.w.tick)
            x = frame.seats[0, 0]["x"]
            if i:
                self.assertGreater(x, previous)
            previous = x
        self.assertEqual(ticks, [8, 15, 23, 30, 38, 45, 53, 60])
        stopped = self.send("Stop")
        after = self.host.step_decision([self.w], mask=1).seats[0, 0]
        self.assertEqual(tuple(stopped[["x", "y"]]), tuple(after[["x", "y"]]))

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
                self.host.step_decision([self.w], [orders], mask=1)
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
        for lane, x, y, arrival in [(0, -6206, -1055, 2640), (1, -544, 476, 2700),
                                    (2, 920, 6207, 2640)]:
            with self.subTest(lane=lane):
                self.host.reset(self.w, 42)
                move = self.w.command(5, "Move", point=(x, y))
                b = self.host.step_ticks([self.w], arrival - 150, [[move]], mask=33)
                hero = b.seats[0, 5]
                self.assertEqual((hero["x"], hero["y"]), (x, y))
                wave = {(u["id"], u["generation"]) for u in b.entities(0, 0)
                        if u["team"] == 0 and u["lane"] == lane
                        and u["kind"] == SCHEMA["units"].index("Melee")}
                b = self.host.step_ticks([self.w], 300, mask=33)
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

        wave = minions(2301)
        self.assertEqual(len(wave), 18)
        self.assertFalse(wave["can_target"].any())
        wave = minions(1300)
        self.assertTrue((wave["hp"] < wave["max_hp"]).any())
        enemy = wave[wave["can_target"] != 0][0]
        self.assertEqual(enemy["team"], 1)
        self.send("Attack", target=(enemy["id"], enemy["generation"]))


if __name__ == "__main__":
    unittest.main()
