"""Run with unittest from the repository root. One published World, no model or training."""
import json
import unittest
from contextlib import ExitStack

from . import NONE, PlayerAdapter, _pick, _rift

Host, SCHEMA = _rift.Host, _rift.SCHEMA


COMBAT_ROSTER = ['Ashe','Garen','MasterYi','Ahri','Leona','Ezreal','Darius','Vi','Lux','Morgana']


class PlayerTests(unittest.TestCase):
    def assert_public(self, obs):
        def check_keys(obj):
            for name in obj:
                self.assertNotIn(name, {"id", "owner", "target", "seat", "epoch", "actions",
                                        "order_target", "locked_target", "in_range", "can_target"})
                self.assertFalse(name.endswith(("_id", "generation")), name)
            return obj
        json.loads(json.dumps(obs, allow_nan=False), object_hook=check_keys)

    @classmethod
    def setUpClass(cls):
        stack = ExitStack()
        cls.addClassCleanup(stack.close)
        cls.host = stack.enter_context(Host.published(threads=1))
        cls.w = cls.host.create([42])[0]
        stack.callback(cls.host.release, cls.w)

    def setUp(self):
        self.host.reset(self.w, 42, roster=COMBAT_ROSTER)
        self.player = PlayerAdapter(self.host, self.w)

    def test_visible_cast_then_projectiles_and_active_zones(self):
        h, w = self.host, self.w
        for caster, skill in [(0, "W"), (8, "Q"), (8, "W"), (8, "E")]:
            with self.subTest(caster=caster, skill=skill):
                h.reset(w, 42, roster=COMBAT_ROSTER)
                h.step_ticks([w], self.host.ticks_for_ms(18750), [[w.command(0, "Move", point=(-350, 250)),
                                         w.command(8, "Move", point=(350, -250)),
                                         w.command(caster, "Learn", slot=skill)]])
                match = PlayerAdapter(h, w)
                match.observe(seat=0)
                match.observe(seat=5)
                action = {"op": skill, "point": [350, -250] if caster == 0 else [-350, 250]}
                for step in range(8):
                    match.step({caster: action} if step == 0 else {})
                    blue, red = match.observe(seat=0), match.observe(seat=5)
                    view = red if caster == 0 else blue
                    self.assert_public(view)
                    for unit in view["units"]:
                        self.assertFalse({"windup", "attack_buff", "casting",
                                          "release", "direction", "progress"} & unit.keys())
                    enemy = next(u for u in view["units"] if u["team"] == "enemy" and u["champion"])
                    self.assertEqual(enemy["cast_pose"],
                                     {"slot": skill, "indicator": None} if step < 2 else None)
                    shots = [p for p in view["projectiles"] if p["team"] == "enemy"]
                    if step < 2:
                        self.assertFalse(shots)
                    if step == 2:
                        self.assertEqual(len(shots), 7 if caster == 0 else 1)
                        for shot in shots:
                            self.assertEqual(set(shot), {"kind", "team", "x", "y", "dx", "dy", "speed"})
                            self.assertEqual(shot["kind"], "Volley" if caster == 0 else "Spell")
                            self.assertGreater(shot["speed"], 0)
                        if caster == 0:
                            self.assertEqual(len({(p["dx"], p["dy"]) for p in shots}), 7)
                if skill == "E":
                    self.assertFalse(shots)
                    self.assertTrue(any(a["team"] == "enemy" and a["radius"] == 310
                                        for a in view["areas"]))

    def test_mobile_q_shows_ring_without_a_timer_or_cast_lock(self):
        h, w = self.host, self.w
        h.step_ticks([w], self.host.ticks_for_ms(18750), [[w.command(0, "Move", point=(-160, 100)),
                                 w.command(6, "Move", point=(160, -100)),
                                 w.command(6, "Learn", slot="Q")]])
        match = PlayerAdapter(h, w)
        match.observe(seat=0)
        match.observe(seat=5)
        previous = None
        for step in range(7):
            action = {"op": "Q", "point": [0, 0]} if step == 0 else {"op": "Move", "point": [450, -240]}
            match.step({6: action})
            blue, red = match.observe(seat=0), match.observe(seat=5)
            unit = next(u for u in blue["units"] if u["champion"] == "Darius")
            ally = next(u for u in red["units"] if u["champion"] == "Darius")
            self.assertEqual(unit["cast_pose"], ally["cast_pose"])
            if step == 0:
                previous = unit["x"]
                raw = next(u for u in h.render(w, 0)["units"] if u["seat"] == 6)
                self.assertIsNone(raw["casting"])
                self.assertEqual(raw["cast_pose"]["slot"], "Q")
            if step == 1:
                self.assertNotEqual(previous, unit["x"])
            if step < 6:
                self.assertEqual(unit["cast_pose"], {"slot": "Q", "indicator": {
                    "shape": "ring", "radius": 460, "inner_radius": 240}})
            else:
                self.assertIsNone(unit["cast_pose"])

    def test_visible_cone_and_beam_match_gui_and_vanish_in_fog(self):
        h, w = self.host, self.w
        h.step_ticks([w], self.host.ticks_for_ms(18750), [[w.command(0, "Move", point=(-530, 400)),
                                 w.command(6, "Move", point=(450, -440)),
                                 w.command(6, "Learn", slot="E")]])
        h.step_ticks([w], 2, [[w.command(6, "Cast", slot="E", point=(50, -140))]])
        enemy = next(u for u in self.player.observe(seat=0)["units"] if u["champion"] == "Darius")
        cue = enemy["cast_pose"]
        self.assertEqual(set(cue), {"slot", "indicator"})
        shape = cue["indicator"]
        self.assertEqual((cue["slot"], shape["shape"], shape["radius"], shape["angle_deg"]),
                         ("E", "cone", 535, 50))
        self.assertAlmostEqual(shape["direction"][0], -.8)
        self.assertAlmostEqual(shape["direction"][1], .6)
        masked = h.step_ticks([w], 1, [[w.command(0, "Flash", point=(-1400, 1200))]], mask=65)
        self.assertEqual(masked.teams[0, 0]["cast_slot"][6], 0)
        self.assertEqual(masked.teams[0, 0]["cast_facing"][12:14].tolist(), [0., 0.])
        self.assertEqual(masked.teams[0, 1]["cast_slot"][6], 3)
        hidden = self.player.observe(seat=0)
        self.assertFalse(any(u["champion"] == "Darius" for u in hidden["units"]))
        self.assertTrue(hidden["last_seen"])
        self.assertNotIn("cast_pose", hidden["last_seen"][0])
        h.reset(w, 42, map_name="Teamfight")
        h.step_ticks([w], self.host.ticks_for_ms(1083))
        lux = next(u for u in self.player.observe(seat=0)["units"] if u["champion"] == "Lux")
        beam = lux["cast_pose"]["indicator"]
        self.assertEqual((beam["shape"], beam["length"], beam["width"]), ("line", 3400, 200))
        raw = next(u for u in h.render(w, 0)["units"] if u["seat"] == 7)
        for value, axis in zip(beam["direction"], ("x", "y")):
            self.assertAlmostEqual(value, raw["cast_pose"]["facing"][axis])

    def test_tab_inventories_follow_team_vision_and_reset(self):
        h, w = self.host, self.w
        team = PlayerAdapter(h, w)
        solo = self.player
        for obs in (solo.observe(seat=0), team.observe(seat=0), team.observe(seat=5)):
            board = obs["scoreboard"]
            self.assertEqual([len(board[k]) for k in ("ally", "enemy")], [5, 5])
            self.assertTrue(all(r["current"] and r["items"] == [0] * 6 for r in board["ally"].values()))
            self.assertTrue(all(not r["current"] and r["items"] == [0] * 6 for r in board["enemy"].values()))
            self.assert_public(obs)
        team.step({5: {"op": "Buy", "item": 1055}})
        self.assertEqual(team.observe(seat=0)["scoreboard"]["enemy"]["top"]["items"], [0] * 6)
        self.assertEqual(team.observe(seat=5)["scoreboard"]["ally"]["top"]["items"][0], 1055)
        h.step_ticks([w], self.host.ticks_for_ms(16000), [[w.command(0, "Move", point=(-300, 300)),
                                w.command(5, "Move", point=(300, -300))]])
        for obs in (solo.observe(seat=0), team.observe(seat=0)):
            bot = obs["scoreboard"]["enemy"]["top"]
            self.assertTrue(bot["current"])
            self.assertEqual(bot["champion"], "Ezreal")
            self.assertEqual(bot["items"], [1055, 0, 0, 0, 0, 0])
            unit = next(u for u in obs["units"] if u["champion"] == "Ezreal")
            self.assertEqual(unit["items"], bot["items"])
            bot["items"][0] = 999
            unit["items"][0] = 998
        h.step_ticks([w], self.host.ticks_for_ms(10000), [[w.command(5, "Recall")]])
        h.step_ticks([w], 1, [[w.command(5, "Sell", slot=0)]])
        self.assertEqual(team.observe(seat=5)["scoreboard"]["ally"]["top"]["items"], [0] * 6)
        # New readers have no client history. They must see the same TAB from Rust.
        fresh = PlayerAdapter(h, w)
        self.assertEqual(fresh.observe(seat=5)["scoreboard"]["ally"]["top"]["items"], [0] * 6)
        for obs in (solo.observe(seat=0), team.observe(seat=0), fresh.observe(seat=0),
                    PlayerAdapter(h, w).observe(seat=4)):
            cached = obs["scoreboard"]["enemy"]["top"]
            self.assertEqual(cached["champion"], "Ezreal")
            self.assertFalse(cached["current"])
            self.assertEqual(cached["items"][0], 1055)
            self.assertNotIn("Ezreal", [u["champion"] for u in obs["units"]])
        h.step_ticks([w], self.host.ticks_for_ms(22667), [[w.command(5, "Move", point=(300, -300))]])
        refreshed = team.observe(seat=0)["scoreboard"]["enemy"]["top"]
        self.assertTrue(refreshed["current"])
        self.assertEqual(refreshed["items"], [0] * 6)
        h.reset(w, 42, roster=COMBAT_ROSTER)
        for obs in (solo.observe(seat=0), team.observe(seat=0)):
            self.assertEqual(obs["scoreboard"]["enemy"]["top"]["items"], [0] * 6)


    def test_separate_reads_reuse_one_batch_and_require_fresh_views(self):
        match = self.player
        red = match.observe(seat=5)
        sent = self.host.bytes_sent
        blue = match.observe(seat=0)
        self.assertEqual((blue["tick"], red["tick"], self.w.tick), (0, 0, 0))
        self.assertEqual(self.host.bytes_sent, sent)
        red["units"].clear()
        self.assertTrue(match.observe(seat=5)["units"])
        self.assertEqual(match.step({})["tick"], 4)
        sent = self.host.bytes_sent
        for seat in (0, 5, 1, 6):
            self.assertEqual(match.observe(seat=seat)["tick"], 4)
        self.assertEqual(self.host.bytes_sent, sent)
        self.host.reset(self.w, 43)
        self.assertEqual(match.observe(seat=5)["tick"], 0)
        self.assertEqual(match.step({}, observe=NONE)["tick"], 4)
        with self.assertRaises(RuntimeError):
            match.step({5: {"op": "RightClick", "point": [100, 0]}})

    def test_two_teams_share_one_clock_and_isolate_views(self):
        lineup = ["Ashe", "Garen", "Master_Yi", "Ahri", "Leona"]
        self.host.reset(self.w, 42, roster=lineup * 2)
        match = PlayerAdapter(self.host, self.w)
        blue, red = match.observe(seat=0), match.observe(seat=5)
        for side in (blue, red):
            self.assert_public(side)
            self.assertEqual([p["champion"] for p in side["scoreboard"]["ally"].values()], lineup)
            self.assertTrue(all(u["team"] != "enemy" for u in side["units"]))
        with self.assertRaises(ValueError):
            match.step({0: {"op": "Stop"}, 5: {"op": "Attack", "target": [5, 1]}})
        self.assertEqual(self.w.seq, [0] * 10)
        action = {"op": "Move", "point": [-1000, 500]}
        for expected in range(4, 33, 4):
            self.assertEqual(match.step({0: action, 5: action})["tick"], expected)
            blue, red = match.observe(seat=0), match.observe(seat=5)
            self.assertEqual((blue["tick"], red["tick"], self.w.tick), (expected,) * 3)
        self.assertEqual(self.w.seq, [8, 0, 0, 0, 0] * 2)
        raw = self.host.observe([self.w]).seats[0]
        for i in (0, 5):
            self.assertEqual((raw[i]["order_x"], raw[i]["order_y"]), (-1000, 500))
        self.host.transfer(self.w, 9)
        with self.assertRaises(RuntimeError):
            match.step({5: {"op": "RightClick", "point": [0, 0]}})
        self.assertEqual(self.w.tick, 32)

    def test_duel_uses_original_positions_and_directions(self):
        self.host.reset(self.w, 42, roster=SCHEMA["champions"][:5] * 2)
        match = PlayerAdapter(self.host, self.w)
        commands = [self.w.command(0, "Move", point=[-150, 120]),
                    self.w.command(5, "Move", point=[120, -150])]
        self.host.step_ticks([self.w], self.host.ticks_for_ms(17000), [commands])
        blue, red = match.observe(seat=0), match.observe(seat=5)
        self.assertEqual((blue["me"]["x"], blue["me"]["y"]), (-150, 120))
        self.assertEqual((red["me"]["x"], red["me"]["y"]), (120, -150))
        # Both players click 120 units away from their opponent, on the selection edge.
        match.step({0: {"op": "RightClick", "point": [240, -150]},
                    5: {"op": "RightClick", "point": [-270, 120]}})
        for side, x, y in [(match.observe(seat=0), 120, -150), (match.observe(seat=5), -150, 120)]:
            self.assert_public(side)
            target = side["me"]["attack_target"]
            self.assertEqual((target["source"], target["x"], target["y"]), ("windup", x, y))
        self.assertEqual(self.w.seq, [2, 0, 0, 0, 0] * 2)
        for _ in range(5):
            match.step({0: {"op": "Hold"}, 5: {"op": "Hold"}})
            blue, red = match.observe(seat=0), match.observe(seat=5)
            if red["projectiles"]:
                break
        shot = next(p for p in red["projectiles"] if p["team"] == "ally")
        raw = next(p for p in self.host.observe([self.w], mask=32).projectiles(0, 5)
                   if p["team"] == 1)
        self.assertEqual((shot["x"], shot["y"], shot["dx"], shot["dy"]),
                         (raw["x"], raw["y"], raw["dx"], raw["dy"]))


    def test_jungle_keep_world_coordinates(self):
        self.host.reset(self.w, 42)
        match = self.player
        blue, red = match.observe(seat=1), match.observe(seat=6)
        self.assertEqual((blue["me"]["champion"], red["me"]["champion"]), ("Master_Yi", "Vi"))
        self.assertGreater(red["me"]["x"], 0)
        match.step({1: {"op": "Hold"} , 6: {"op": "Move", "point": [800, -400]}})
        raw = self.host.observe([self.w], mask=64).seats[0, 6]
        self.assertEqual((raw["order_x"], raw["order_y"]), (800, -400))
        self.assertEqual(self.w.seq, [0] * 6 + [1, 0, 0, 0])

    def test_observation_and_clock(self):
        p = self.player
        obs = p.observe(seat=0)
        self.assertEqual(obs["me"]["champion"], "Ashe")
        self.assertFalse(any(u["team"] == "enemy" for u in obs["units"]))
        self.assertEqual([p.step({0: {"op": "Hold"}})["tick"] for _ in range(8)],
                         list(range(4, 33, 4)))
        self.host.step_ticks([self.w], self.host.ticks_for_ms(60000) - self.w.tick, mask=1)
        obs = p.observe(seat=0)
        self.assertTrue(any(u["team"] == "enemy" for u in obs["units"]))
        self.assertTrue(obs["projectiles"])
        self.assert_public(obs)
        self.assertEqual(obs["units"], p.observe(seat=0)["units"])

    def test_solo_hud_experience_and_timers(self):
        p = PlayerAdapter(self.host, self.w)
        obs = p.observe(seat=0)
        self.assertNotIn("players", obs)
        me = obs["me"]
        self.assertEqual((me["ad"], me["ap"], me["attack_range"]), (59, 0, 600))
        self.assertAlmostEqual(me["attack_speed"], .658, places=4)
        self.assertGreater(me["ms"], 0)
        self.assertEqual([me[k] for k in ("kills", "deaths", "assists", "cs")], [0] * 4)
        self.assertNotIn("next_level_xp", me)
        self.assertEqual(me["xp_percent"], 0)
        p.step({0: {"op": "Recall"}})
        recall = p.observe(seat=0)["me"]["recall_seconds"]
        self.assertGreater(recall, 0)
        p.step({})
        self.assertAlmostEqual(p.observe(seat=0)["me"]["recall_seconds"], recall - 4 * .033)
        p.step({0: {"op": "Stop"}})
        self.assertEqual(p.observe(seat=0)["me"]["recall_seconds"], 0)
        self.host.reset(self.w, 42, roster=COMBAT_ROSTER)
        move = self.w.command(0, "Move", point=[-450, 450])
        self.host.step_ticks([self.w], self.host.ticks_for_ms(60000), [[move]])
        raw = self.host.step_ticks([self.w], self.host.ticks_for_ms(1000)).seats[0, 0]
        self.assertGreater(raw["xp"], 0)
        self.assertAlmostEqual(p.observe(seat=0)["me"]["xp_percent"],
                               100 * float(raw["xp"]) / float(raw["next_level_xp"]))
        self.host.reset(self.w, 42, roster=COMBAT_ROSTER)
        move = self.w.command(0, "Move", point=[7000, -7000])
        self.host.step_ticks([self.w], self.host.ticks_for_ms(25000), [[move]])
        dead = p.observe(seat=0)["me"]
        self.assertEqual(dead["deaths"], 1)
        self.assertGreater(dead["respawn_seconds"], 0)
        self.assertIsNone(dead["attack_target"])
        self.host.step_ticks([self.w], self.host.ticks_for_ms(15000))
        self.assertEqual(p.observe(seat=0)["me"]["respawn_seconds"], 0)

    def test_ultimate_ready_is_the_only_shared_cooldown_signal(self):
        p = self.player
        self.assertFalse(p.observe(seat=1)["scoreboard"]["ally"]["top"]["ultimate_ready"])
        self.host.reset(self.w, 42, map_name="Teamfight")
        before = p.observe(seat=1)
        self.assertTrue(before["scoreboard"]["ally"]["bot"]["ultimate_ready"])
        # This scene casts Ashe R at tick 31. Only her own HUD gets the timer.
        self.host.step_ticks([self.w], self.host.ticks_for_ms(1000) + 1)
        own = self.player.observe(seat=3)["me"]
        self.assertAlmostEqual(own["cooldowns"][3], (self.host.ticks_for_ms(60000) - 1) * .033)
        after = p.observe(seat=1)
        self.assertIs(after["scoreboard"]["ally"]["bot"]["ultimate_ready"], False)
        for unit in after["units"]:
            self.assertNotIn("cooldowns", unit)
        raw = self.host.observe([self.w], mask=2)
        self.assertEqual(raw.seats[0, 0].tobytes(), bytes(raw.seats.dtype.itemsize))
        self.assertEqual(int(raw.teams[0, 0]["ally_ultimate_ready"]) >> 5, 0)


    def test_team_cooldowns_are_scoped_to_each_viewer(self):
        match = self.player
        match.observe(seat=0)
        sent = self.host.bytes_sent
        private = {"cooldowns", "item_cooldowns", "ward_cooldown", "summoners",
                   "wards", "ranks", "skill_points"}
        for viewer in range(10):
            obs = match.observe(seat=viewer)
            self.assertNotIn("players", obs)
            self.assertTrue(private.issubset(obs["me"]))
            for i, player in enumerate(obs["scoreboard"]["ally"].values()):
                self.assertFalse(private.intersection(player))
                if i != viewer % 5:
                    self.assertIs(player["ultimate_ready"], False)
                else:
                    self.assertNotIn("ultimate_ready", player)
            for enemy in obs["scoreboard"]["enemy"].values():
                self.assertNotIn("ultimate_ready", enemy)
                self.assertFalse(private.intersection(enemy))
        self.assertEqual(self.host.bytes_sent, sent)
        with self.assertRaises(TypeError):
            match.observe(role="enemy")
        with self.assertRaises(TypeError):
            match.observe()
        with self.assertRaises(TypeError):
            match.observe(1)
        for bad in [True, -1, 10, [0, 1], 1.5, None]:
            with self.assertRaises(ValueError):
                match.observe(seat=bad)

    def test_partial_team_one_step_and_no_foreign_inputs(self):
        for base in (0, 5):
            self.host.reset(self.w, 42, roster=COMBAT_ROSTER)
            p = self.player
            obs = p.observe(seat=base)
            self.assertEqual(list(obs["scoreboard"]["ally"]), ["top", "jungle", "mid", "bot", "support"])
            self.assertEqual(obs["me"]["champion"], "Ashe" if base == 0 else "Ezreal")
            self.assertEqual(sum(u["is_self"] for u in obs["units"]), 1)
            self.assertEqual(p.observe(seat=base+1)["me"]["summoners"]["D"]["name"], "Smite")
            for invalid in ({"enemy": {"op": "Hold"}}, {10: {"op": "Stop"}},
                            {base: {"op": "Stop"}, base+4: {"op": "Attack", "target": [5, 1]}},
                            {base: [{"op": "Learn", "slot": "Q"}, {"op": "Q", "point": [0, 0]}]}):
                with self.assertRaises(ValueError):
                    p.step(invalid)
                self.assertEqual(self.w.seq, [0] * 10)
            row = p.step({base: {"op": "Learn", "slot": "W"},
                          base+1: {"op": "F", "point": [0, 0]},
                          base+4: {"op": "Recall"}})
            self.assertEqual(row["tick"], 4)
            self.assertEqual(self.w.seq, [int(i in (base, base+1, base+4)) for i in range(10)])
            self.assertEqual(p.observe(seat=base)["me"]["ranks"][1], 1)
            jungle = p.observe(seat=base+1)["me"]
            self.assertGreater(jungle["summoners"]["F"]["cooldown"], 0)
            self.assertGreater(p.observe(seat=base+4)["me"]["recall_seconds"], 0)
            self.assertEqual(p.step({})["tick"], 8)
            self.host.transfer(self.w, base+1)
            with self.assertRaises(RuntimeError):
                p.step({base: {"op": "RightClick", "point": [0, 0]}})
            self.assertEqual(p.step({})["tick"], 12)

    def test_last_seen_freezes_and_is_not_a_target(self):
        p = self.player
        self.assertEqual(p.observe(seat=0)["last_seen"], [])
        commands = [self.w.command(0, "Move", point=[-300, 300]),
                    self.w.command(5, "Move", point=[300, -300])]
        self.host.step_ticks([self.w], self.host.ticks_for_ms(16000), [commands])
        self.assertEqual(p.observe(seat=0)["last_seen"], [])
        p.step({0: {"op": "RightClick", "point": [300, -300]}})
        target = p.observe(seat=0)["me"]["attack_target"]
        self.assertEqual((target["source"], target["champion"]), ("order", "Ezreal"))
        commands = [self.w.command(0, "Stop"), self.w.command(5, "Move", point=[7000, -7000])]
        self.host.step_ticks([self.w], self.host.ticks_for_ms(2000), [commands])
        obs = p.observe(seat=0)
        sight = obs["last_seen"][0]
        self.assert_public(obs)
        self.assertEqual(sight["champion"], "Ezreal")
        self.assertNotIn("Ezreal", [u["champion"] for u in obs["units"]])
        self.assertFalse({"seat", "id", "generation"} & sight.keys())
        self.host.step_ticks([self.w], self.host.ticks_for_ms(1000))
        old = p.observe(seat=0)["last_seen"][0]
        self.assertAlmostEqual(old["age_seconds"], sight["age_seconds"] + 31 * .033)
        self.assertEqual((old["x"], old["y"]), (sight["x"], sight["y"]))
        p.step({0: {"op": "RightClick", "point": [old["x"], old["y"]]}})
        click = p.observe(seat=0)
        self.assertIsNone(click["me"]["attack_target"])
        self.assertEqual(self.host.observe([self.w], mask=1).seats[0, 0]["order"], 2)
        self.host.reset(self.w, 42, roster=COMBAT_ROSTER)
        self.assertEqual(p.observe(seat=0)["last_seen"], [])

    def test_attack_move_reports_visible_windup_without_handles(self):
        commands = [self.w.command(0, "Move", point=[-120, 120]),
                    self.w.command(5, "Move", point=[120, -120])]
        self.host.step_ticks([self.w], self.host.ticks_for_ms(17000), [commands])
        p = self.player
        p.observe(seat=0)
        p.step({0: {"op": "AttackMove", "point": [120, -120]}})
        obs = p.observe(seat=0)
        self.assert_public(obs)
        target = obs["me"]["attack_target"]
        self.assertEqual((target["source"], target["champion"]), ("windup", "Ezreal"))
        self.assertFalse({"seat", "id", "generation", "owner"} & target.keys())
        self.assertIsNone(p.observe(seat=4)["me"]["attack_target"])

    def test_hidden_spawns_do_not_change_player_rows(self):
        self.host.step_ticks([self.w], self.host.ticks_for_ms(36000), mask=1)
        baseline = self.player.observe(seat=0)
        self.host.reset(self.w, 42, roster=COMBAT_ROSTER)
        red = self.host.observe([self.w], mask=32).seats[0, 5]
        ward = self.w.command(5, "Ward", point=(red["x"], red["y"]))
        b = self.host.step_ticks([self.w], self.host.ticks_for_ms(36000), [[ward]])
        self.assertIn(SCHEMA["units"].index("Ward"), b.entities(0, 5)["kind"])
        self.assertEqual(baseline, self.player.observe(seat=0))

    def test_right_click_attack_miss_and_attack_move(self):
        p = self.player
        b = self.host.step_ticks([self.w], self.host.ticks_for_ms(60000), mask=1)
        unit = next(u for u in b.entities(0, 0) if u["can_target"])
        point = [float(unit["x"]), float(unit["y"])]
        obs = p.observe(seat=0)
        # Mutating the model's dict must not affect the trusted target lookup.
        obs["units"].clear()
        p.step({0: {"op": "RightClick", "point": point}})
        me = self.host.observe([self.w], mask=1).seats[0, 0]
        self.assertEqual((me["order"], me["order_target"], me["order_generation"]),
                         (4, unit["id"], unit["generation"]))
        p.step({0: {"op": "RightClick", "point": [0, 6000]}})
        me = self.host.observe([self.w], mask=1).seats[0, 0]
        self.assertEqual((me["order"], me["order_x"], me["order_y"]), (2, 0, 6000))
        p.step({0: {"op": "AttackMove", "point": point}})
        self.assertEqual(self.host.observe([self.w], mask=1).seats[0, 0]["order"], 3)

    def test_live_minion_selection_margin_and_ground_miss(self):
        p = self.player
        cmd = self.w.command(0, "Move", point=(-460, 410))
        self.host.step_ticks([self.w], self.host.ticks_for_ms(51500), [[cmd]], mask=1)
        obs = p.observe(seat=0)
        v = max((u for u in obs["units"] if u["kind"] == "Melee" and u["team"] == "enemy"),
                key=lambda u: u["y"])
        point = [v["x"], v["y"] + 90]
        self.assertEqual(p._resolve(p._cache[0][0], 0, {"op": "RightClick", "point": [v["x"], v["y"] + 116]})["op"], "Move")
        self.assertEqual(p._resolve(p._cache[0][0], 0, {"op": "AttackMove", "point": point}),
                         {"op": "AttackMove", "point": tuple(point)})
        p.step({0: {"op": "RightClick", "point": point}})
        target = p.observe(seat=0)["me"]["attack_target"]
        self.assertIsNotNone(target)
        self.assertEqual(target["kind"], "Melee")
        self.assert_public(target)

    def test_targeted_skill_and_smite_use_minion_selection(self):
        for op in ("Q", "Smite", "D"):
            with self.subTest(op=op):
                self.host.reset(self.w, 42)
                p = self.player
                cmds = [self.w.command(1, "Move", point=(-310, 310)),
                        self.w.command(1, "Learn", slot="Q")]
                self.host.step_ticks([self.w], self.host.ticks_for_ms(51500), [cmds], mask=2)
                obs = p.observe(seat=1)
                v = max((u for u in obs["units"] if u["kind"] == "Melee" and u["team"] == "enemy"),
                        key=lambda u: u["y"])
                miss = {"op": op, "point": [v["x"], v["y"] + 116]}
                self.assertEqual(p._resolve(p._cache[0][0], 1, miss), {"op": "Hold"})
                p.step({1: {"op": op, "point": [v["x"], v["y"] + 90]}})
                result = p.observe(seat=1)
                if op == "Q":
                    self.assertGreater(result["me"]["cooldowns"][0], 0)
                else:
                    self.assertEqual(obs["me"]["summoners"]["D"]["charges"], 1)
                    self.assertEqual(result["me"]["summoners"]["D"]["charges"], 0)

    def test_selection_boundaries_are_world_units(self):
        selection = self.player._selection
        for kind, champion, radius in [
                ("Melee", None, 115), ("Caster", None, 115), ("Siege", None, 140),
                ("Super", None, 145), ("Turret", None, 130), ("Hero", "Darius", 120),
                ("Hero", "Lux", 100), ("Hero", "Master_Yi", 125), ("Monster", None, 48)]:
            with self.subTest(kind=kind, champion=champion):
                u = dict(id=41, generation=7, team=1, hp=100, can_target=1,
                         x=1000, y=-1000, radius=48, kind=SCHEMA["units"].index(kind))
                if champion:
                    u["champion"] = SCHEMA["champions"].index(champion)
                edge = [1000 + radius, -1000]
                self.assertEqual(_pick([u], 0, edge, selection), (41, 7))
                self.assertIsNone(_pick([u], 0, [edge[0] + 0.01, edge[1]], selection))
                self.assertIsNone(_pick([u], 0, [edge[0], edge[1] + 1], selection))

    def test_overlap_generation_and_group(self):
        def unit(name, x, slot):
            return dict(id=slot, generation=7, team=1, hp=100, can_target=1,
                        champion=SCHEMA["champions"].index("Lux"), x=x, y=0,
                        radius=48, kind=SCHEMA["units"].index(name))
        siege, hero = unit("Siege", 0, 41), unit("Hero", 150, 50)
        selection = self.player._selection
        for rows in ([siege, hero], [hero, siege]):
            self.assertEqual(_pick(rows, 0, [70, 0], selection), (41, 7))
            self.assertEqual(_pick(rows, 0, [80, 0], selection), (50, 7))
            self.assertEqual(_pick(rows, 0, [70, 0], selection, "Enemy", ["Hero"]), (50, 7))
            self.assertEqual(_pick(rows, 0, [80, 0], selection, "Enemy", ["Minion"]), (41, 7))
        siege["can_target"] = 0
        self.assertIsNone(_pick([siege], 0, [0, 0], selection))
        hero["hp"] = 0
        self.assertIsNone(_pick([hero], 0, [150, 0], selection))

    def test_targeted_spells_and_shop(self):
        p = self.player
        obs = p.observe(seat=9)
        ally = next(u for u in obs["units"] if u["champion"] == "Ezreal")
        p.step({9: {"op": "Learn", "slot": "E"}})
        # The other side of this circle overlaps Darius at spawn.
        p.step({9: {"op": "E", "point": [ally["x"] - 100, ally["y"]]}})
        rows = self.host.observe([self.w], mask=512).entities(0, 9)
        self.assertGreater(next(u for u in rows if u["seat"] == 5)["magic_shield"], 0)
        p.step({9: {"op": "Buy", "item": 2003}})
        self.assertIn(2003, p.observe(seat=9)["me"]["items"])
        yi = self.player
        yi.observe(seat=2)
        yi.step({2: {"op": "Learn", "slot": "Q"}})
        before = yi.observe(seat=2)
        yi.step({2: {"op": "Q", "point": [0, 0]}})
        after = yi.observe(seat=2)
        self.assertEqual(after["me"]["mana"], before["me"]["mana"])
        self.assertEqual(after["me"]["cooldowns"][0], 0)

    def test_cannot_inject_handles_or_stale_frames(self):
        p = self.player
        p.observe(seat=0)
        for action in ({"op": "Attack", "target": [5, 1]}, {"op": "Attack", "point": [0, 0]},
                       {"op": "RightClick", "point": [0, 0], "id": 7},
                       {"op": "Q", "point": [0, 0], "target": [5, 1]},
                       {"op": "Move", "point": [float("nan"), 2]},
                       {"op": "Hold", "seat": 5}, {"op": "Learn", "slot": "QW"}):
            with self.assertRaises(ValueError):
                p.step({0: action})
        self.assertEqual(self.w.tick, 0)
        self.host.reset(self.w, 42, roster=COMBAT_ROSTER)
        with self.assertRaises(RuntimeError):
            p.step({0: {"op": "RightClick", "point": [0, 0]}})
        p.observe(seat=0)
        self.host.transfer(self.w, 0)
        with self.assertRaises(RuntimeError):
            p.step({0: {"op": "RightClick", "point": [0, 0]}})
