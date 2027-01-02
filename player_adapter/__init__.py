"""Trusted 2-D player input adapter for the local, synchronous Rift host."""
from __future__ import annotations

import math
from dataclasses import dataclass
from numbers import Real

# Import the same Host module as the caller so BatchError has one identity.
# Support both a standalone checkout and an engine nested in a workspace.
if "." in __package__:
    from ..python import rift as _rift
else:
    from python import rift as _rift

__all__ = ("PlayerAdapter", "NONE", "BLUE", "RED", "ALL")
NONE, BLUE, RED, ALL = 0, 31, 992, _rift.ALL

CATEGORY_NAMES = _rift.CATEGORY_NAMES
for _enum in _rift.COLUMNS.values():
    globals()[_enum.__name__] = _enum
__all__ += ("CATEGORY_NAMES", *(_enum.__name__ for _enum in _rift.COLUMNS.values()))

ROLES = tuple(_rift.SCHEMA["seat_roles"])


def _summoners(seat):
    return ("Smite", "Flash") if ROLES[seat % len(ROLES)] == "jungle" else ("Flash", "Heal")


def _attack_target(seat, actor, visible):
    # A committed windup may still be finishing after the player changes orders.
    if seat["hp"] <= 0:
        return None
    if actor["locked_target"] != _rift.NA:
        handle = int(actor["locked_target"]), int(actor["locked_generation"])
        source = "windup"
    elif seat["order"] == 4:  # sim-host encodes Order::Attack as 4
        handle = int(seat["order_target"]), int(seat["order_generation"])
        source = "order"
    else:
        return None
    unit = visible.get(handle)
    if unit is None or unit["hp"] <= 0 or not unit["can_target"]:
        return None
    return dict(source=source, kind=_name("units", unit["kind"]),
                champion=_name("champions", unit["champion"]),
                monster=_name("monsters", unit["monster"]),
                **_numbers(unit, ("x", "y", "hp", "max_hp")))


def _hud(seat, actor, visible, tick, index, tick_ms):
    def remaining(end):
        return max(0, int(end) - tick) * tick_ms / 1000

    hud = _numbers(seat, (
        "x", "y", "hp", "max_hp", "mana", "max_mana", "gold",
        "ad", "bonus_ad", "ap", "armor", "mr", "attack_speed", "attack_range", "ms", "crit",
    ))
    for k in ("level", "kills", "deaths", "assists", "cs"):
        hud[k] = int(seat[k])
    need = float(seat["next_level_xp"])
    hud.update(
        champion=_name("champions", actor["champion"]),
        xp_percent=min(100., max(0., 100 * float(seat["xp"]) / need)) if need > 0 else 100.,
        attack_target=_attack_target(seat, actor, visible),
        items=seat["items"].tolist(),
        respawn_seconds=remaining(seat["respawn"]), recall_seconds=remaining(seat["recall"]),
    )
    hud.update(
        skill_points=int(seat["skill_points"]), wards=int(seat["wards"]),
        ranks=seat["rank"].tolist(),
        cooldowns=[remaining(t) for t in seat["ready"]],
        item_cooldowns=[remaining(t) for t in seat["item_ready"]],
        ward_cooldown=remaining(seat["ward_ready"]),
        summoners={key: dict(name=name, cooldown=remaining(seat[name.lower() + "_ready"]))
                   for key, name in zip("DF", _summoners(index))},
    )
    if ROLES[index % len(ROLES)] == "jungle":
        hud["summoners"]["D"]["charges"] = int(seat["smites"])
    return hud


@dataclass(frozen=True)
class _Selection:
    groups: dict[str, str]
    units: dict[str, float]
    champions: tuple[float, ...]

    @classmethod
    def from_content(cls, content):
        # Resolve names once, including Master_Yi in the wire schema vs masteryi in JSON.
        try:
            units = {k: row["selection_radius"] for k, row in content["selection"]["units"].items()}
            heroes = {c["key"]: c["selection_radius"] for c in content["champions"]}
            champions = tuple(heroes[name.lower().replace("_", "")] for name in _rift.SCHEMA["champions"])
        except KeyError as exc:
            raise ValueError("Rebuild play/ with the current selection data") from exc
        if not all(type(r) in (int, float) and math.isfinite(r) and r > 0
                   for r in (*units.values(), *champions)):
            raise ValueError("Invalid selection radius in published data")
        return cls(content["unit_groups"], units, champions)


def _rules(host):
    content = host.player_data()
    if (_rift.SCHEMA.get("entity_identity") != "world_slot_generation"
            or host.release_version["a"] != PlayerAdapter.API_VERSION):
        raise ValueError("Incompatible PlayerAdapter API or entity identity")
    kits = {kit["key"]: kit["spells"] for kit in content["abilities"]}
    return _Selection.from_content(content), kits


def _name(table, value):
    return _rift.SCHEMA[table][int(value)] if value != _rift.NA else None


def _numbers(row, fields):
    return {k: float(row[k]) for k in fields}


def _cast_pose(team, index, kit):
    """Current visible animation and its public ground indicator, without timing."""
    code = int(team["cast_slot"][index])
    if not code:
        return None
    spell = kit[code - 1]
    stats, shape = spell["stats"], spell.get("indicator")
    pose = {"slot": "QWER"[code - 1], "indicator": None}
    if shape == "ring":
        pose["indicator"] = dict(shape=shape, inner_radius=stats["inner"][0],
                                 radius=stats["radius"][0])
    elif shape in ("cone", "line"):
        # Only the public cone and beam show a directional footprint.
        dx, dy = team["cast_facing"][2 * index:2 * index + 2].tolist()
        if dx or dy:
            if shape == "cone":
                pose["indicator"] = dict(shape=shape, direction=[dx, dy],
                                         radius=stats["radius"][0], angle_deg=stats["angle"][0])
            else:
                pose["indicator"] = dict(shape=shape, direction=[dx, dy],
                                         length=stats["range"][0], width=2 * stats["radius"][0])
    return pose


def _point(value):
    if (not isinstance(value, (tuple, list)) or len(value) != 2
            or not all(isinstance(x, Real) and not isinstance(x, bool)
                       and -7425 <= x <= 7425 and math.isfinite(x) for x in value)):
        raise ValueError("point must be two finite world coordinates in [-7425, 7425]")
    return tuple(map(float, value))


def _pick(units, team, point, selection, aim="Enemy", kinds=None):
    """Pick the nearest eligible center inside its world-space selection circle."""
    best = target = None
    for u in units:
        ally = int(u["team"]) == team
        if u["hp"] <= 0 or (aim == "Ally" and not ally) or (aim == "Enemy" and ally):
            continue
        if not ally and not u["can_target"]:
            continue
        kind = _name("units", u["kind"])
        if kinds is not None and kind not in kinds and selection.groups[kind] not in kinds:
            continue
        if kind == "Hero":
            radius = selection.champions[int(u["champion"])]
        else:
            radius = selection.units.get(kind)
            if radius is None:
                radius = float(u["radius"])
        x, y = float(u["x"]), float(u["y"])
        d2 = (point[0] - x) ** 2 + (point[1] - y) ** 2
        if d2 > radius * radius:
            continue
        # A wider circle admits a click but must not steal a nearer unit's click.
        score = (d2, x, y, kind, int(u["team"]))
        if best is None or score < best:
            best = score
            target = int(u["id"]), int(u["generation"])
    return target


@dataclass(frozen=True, slots=True)
class _TeamView:
    """Keep the batch and index. Legacy arrays remain lazy, even after a Step."""
    batch: object
    row: int
    team: int

    @property
    def tab(self):
        return self.batch.teams[self.row,self.team]

    @property
    def seats(self):
        return self.batch.seats[self.row,self.team*5:self.team*5+5]

    @property
    def units(self):
        return self.batch.entities(self.row,self.team*5)

    @property
    def shots(self):
        return self.batch.projectiles(self.row,self.team*5)

    @property
    def areas(self):
        return self.batch.zones(self.row,self.team*5)

    @property
    def ghosts(self):
        return self.batch.last_seen(self.row,self.team*5)


def _stamp(world):
    return world.route, world.tick, tuple(world.epoch), world.revision, world.submitted


def _done(world):
    return world.truncated or world.winner is not None


def _result(world, *, advanced=0, skipped=False, status=0):
    return dict(tick=world.tick, advanced_ticks=advanced, terminated=world.winner is not None,
                truncated=world.truncated, winner=world.winner, skipped=skipped, status=status)


def _seat(i):
    if type(i) is not int or not 0 <= i < 10:
        raise ValueError("seat must be an integer in 0..9")
    return i


class PlayerAdapter:
    """One trusted coordinator. Pass each player only the result of observe(seat=i)."""
    API_VERSION = _rift.PLAYER_API_VERSION
    CAPABILITIES = frozenset({"observe_seat", "batch_step", "action_delay_ticks", "observe_raw_trusted_v2"})

    def __init__(self, host, world, *, action_delay_ticks=1):
        self._single = not isinstance(world, list)
        self._worlds = (world,) if self._single else tuple(world)
        if not self._worlds:
            raise ValueError("Expected a World or a nonempty list of Worlds")
        for w in self._worlds:
            host._check(w)
        if len({w.route for w in self._worlds}) != len(self._worlds):
            raise ValueError("Duplicate World")
        limit = host.info["max_future_ticks"]
        if type(action_delay_ticks) is not int or not 0 <= action_delay_ticks <= limit:
            raise ValueError(f"action_delay_ticks must be an integer in 0..{limit}")
        self._delay = action_delay_ticks
        self._host = host
        self._selection, self._kits = _rules(host)
        self._stamps = [None] * len(self._worlds)
        self._cache = [[None, None] for _ in self._worlds]

        self._raw_batch = self._step_meta = None
        self._failed = set()

    @property
    def action_delay_ticks(self):
        return self._delay

    def _views(self, index, *, click=False):
        w = self._worlds[index]
        self._host._check(w)
        if w.checked_out:
            raise _rift.EngineError('world is in foreground')
        stamp = _stamp(w)
        # Submit changes last_seq but only queues orders. On the same tick it
        # cannot move anyone. Keep a click tied to the already observed frame.
        if click and self._stamps[index] and self._stamps[index][:-1] == stamp[:-1]:
            return self._cache[index]
        if self._stamps[index] != stamp:
            self._stamps[index] = stamp
            self._cache[index] = [None, None]
            self._raw_batch = None
            self._step_meta = None
            self._failed.discard(index)
        return self._cache[index]

    def _store(self, batch, row, index):
        w = self._worlds[index]
        views = self._views(index)
        mask = int(batch.results[row]['mask'])
        if _done(w) and len(batch.results) > 1:
            batch, row = _rift.detached(batch, row), 0
        for team,bits in enumerate((BLUE,RED)):
            if mask & bits:
                views[team] = _TeamView(batch,row,team)

    def _store_step(self, batch, active):
        self._raw_batch = self._step_meta = None
        self._failed.clear()
        for row,i in enumerate(active):
            if batch.results[row]['status']:
                self._cache[i] = [None, None]
                self._failed.add(i)
            else:
                self._store(batch,row,i)
        if (len(active) == len(self._worlds) and not self._failed
                and (batch.results['mask']==ALL).all()):
            self._raw_batch = batch
        else:
            self._step_meta = _rift.step_metadata(batch,active)

    def _fill(self, missing, mask):
        try:
            batch = self._host.observe([self._worlds[i] for i in missing],mask=mask)
        except _rift.ObservationOverflow:
            # Only split a read, never a Step or Submit. No new time boundary.
            if len(missing) < 2:
                raise
            half = len(missing)//2
            self._fill(missing[:half],mask)
            self._fill(missing[half:],mask)
            return
        for row,i in enumerate(missing):
            self._store(batch,row,i)
        if (len(missing)==len(self._worlds) and mask==ALL and self._step_meta is None
                and not len(batch.events) and not self._failed):
            self._raw_batch = batch

    def observe_raw(self):
        """One trusted, read-only, world-major snapshot. Never forward it to a policy."""
        missing = []
        mask = NONE
        for i in range(len(self._worlds)):
            views = self._views(i)
            if i in self._failed:
                continue
            needed = (BLUE if views[0] is None else NONE) | (RED if views[1] is None else NONE)
            if needed:
                missing.append(i)
                mask |= needed
        if missing:
            self._fill(missing,mask)
        if self._raw_batch is None:
            self._raw_batch = _rift.joined_snapshot(self._cache,self._step_meta,self._failed)
        return self._raw_batch.raw

    def observe(self, *, seat):
        """Fetch missing teams once, then materialize only the requested player."""
        team = _seat(seat) // 5
        missing = [i for i in range(len(self._worlds)) if self._views(i)[team] is None]
        if missing:
            mask = ALL if any(self._cache[i][1 - team] is None for i in missing) else (BLUE, RED)[team]
            self._fill(missing,mask)
        obs = [self._read(w,self._cache[i][team],seat) for i,w in enumerate(self._worlds)]
        return obs[0] if self._single else obs

    @staticmethod
    def _scoreboard(actors, items, champions, viewer, ultimate_ready, heroes):
        board = {"ally": {}, "enemy": {}}
        for i, champion in enumerate(champions):
            ally = i // 5 == viewer // 5
            h = heroes[(i + 5*(viewer//5)) % 10]
            row = dict(champion=champion, items=items[i].tolist(), current=i in actors,
                       kills=int(h[HeroF.KILLS]), deaths=int(h[HeroF.DEATHS]), assists=int(h[HeroF.ASSISTS]),
                       cs=int(h[HeroF.CS]), level=int(h[HeroF.LEVEL]), dead=bool(h[HeroF.DEAD]),
                       respawn_seconds=int(h[HeroF.RESPAWN_SECONDS]), visible=bool(h[HeroF.VISIBLE]),
                       age_seconds=float(h[HeroF.AGE_SECONDS]))
            if ally and i != viewer:
                row["ultimate_ready"] = bool(ultimate_ready & (1 << i))
            board["ally" if ally else "enemy"][ROLES[i % 5]] = row
        return board

    @staticmethod
    def _notices(raw, world, side):
        """Translate fixed seats once to relative HeroF rows, including each assist."""
        def relative(seat):
            return (seat+5*side) % 10
        return [dict(killer_row=relative(k), victim_row=relative(v),
                     assist_rows=sorted(relative(i) for i in range(10) if mask & (1<<i)),
                     age_seconds=age)
                for k,v,mask,age in raw.kill_feed[world,:raw.kill_feed_count[world]].tolist()]

    @staticmethod
    def _history(heroes):
        for h in heroes[5:]:
            if h[HeroF.VISIBLE] or h[HeroF.AGE_SECONDS]<0:
                continue
            row = {k.name.lower():float(h[k]) for k in (
                HeroF.X,HeroF.Y,HeroF.HP,HeroF.MAX_HP,HeroF.MANA,HeroF.MAX_MANA,
                HeroF.SHIELD,HeroF.MAGIC_SHIELD,HeroF.AGE_SECONDS)}
            row.update(level=int(h[HeroF.LEVEL]),champion=CATEGORY_NAMES["champions"][int(h[HeroF.CHAMPION])],
                       items=[int(v) for v in h[HeroF.ITEM_0:HeroF.ITEM_5+1]])
            # A frozen cue must never appear as a live spell or enter _pick.
            if h[HeroF.CAST_SLOT]:
                name=CATEGORY_NAMES["indicators"][int(h[HeroF.INDICATOR])]
                row["last_cast_pose"]=dict(slot="QWER"[int(h[HeroF.CAST_SLOT])-1],indicator=name,
                    direction=h[HeroF.DIR_X:HeroF.DIR_Y+1].tolist(),
                    radius=float(h[HeroF.RADIUS]),inner_radius=float(h[HeroF.INNER_RADIUS]),
                    angle_deg=float(h[HeroF.ANGLE_DEG]),length=float(h[HeroF.LENGTH]),width=float(h[HeroF.WIDTH]))
            yield row

    def _read(self, world, view, viewer):
        def side(team):
            return "neutral" if team == 2 else "ally" if team == viewer // 5 else "enemy"

        tick, tick_ms = world.tick, self._host.tick_ms
        tab = view.tab
        champions = [_name("champions", c) for c in tab["tab_champions"]]
        items = tab["tab_items"].reshape(10, 6)
        ultimate_ready = int(tab["ally_ultimate_ready"])
        units = []
        actors = {}
        visible = {}
        # Convert the public columns in bulk. Scalar indexing of every NumPy
        # record dominated legacy reads. Keep the original row only for HUD
        # lookups and never cache mutable dictionaries shared between players.
        rows = view.units
        columns = ["champion", "seat", "id", "generation", "kind", "team", "monster", "level",
                   "x", "y", "hp", "max_hp", "mana", "max_mana", "shield", "magic_shield"]
        for i, values in enumerate(rows[columns].tolist()):
            (hero, index, slot, generation, kind, team, monster, level,
             x, y, hp, max_hp, mana, max_mana, shield, magic_shield) = values
            champion = _name("champions", hero)
            if champion is not None:
                actors[index] = rows[i]
            if hp <= 0:
                continue
            visible[slot, generation] = rows[i]
            unit = dict(x=x, y=y, hp=hp, max_hp=max_hp, mana=mana, max_mana=max_mana,
                        shield=shield, magic_shield=magic_shield,
                        kind=_name("units", kind), team=side(team), champion=champion,
                        monster=_name("monsters", monster), level=level, is_self=index == viewer)
            if champion is not None:
                unit["items"] = items[index].tolist()
                kit = self._kits[champion.lower().replace("_", "")]
                unit["cast_pose"] = _cast_pose(tab, index, kit)
            units.append(unit)
        shot_columns = ["x", "y", "dx", "dy", "speed", "kind", "team"]
        shots = [dict(x=x, y=y, dx=dx, dy=dy, speed=speed, kind=_name("projectiles", kind), team=side(team))
                 for x, y, dx, dy, speed, kind, team in view.shots[shot_columns].tolist()]
        areas = [dict(x=x, y=y, radius=radius, team=side(team))
                 for x, y, radius, team in view.areas[["x", "y", "radius", "team"]].tolist()]
        # Rows arrive sorted by arena slot. Sort on the exported values instead.
        for rows in (units, shots, areas):
            rows.sort(key=lambda row: tuple("" if v is None else str(v) if isinstance(v, dict) else v
                                           for v in row.values()))

        raw = view.batch.raw
        heroes = raw.heroes[view.row,view.team]
        ghosts = list(self._history(heroes))
        ghosts.sort(key=lambda g: (g["age_seconds"], g["x"], g["y"], g["champion"] or ""))
        return dict(tick=tick, units=units, projectiles=shots, areas=areas,
                    team_kills=raw.team_kills[view.row, [view.team,1-view.team]].tolist(),
                    kill_feed=self._notices(raw,view.row,view.team),
                    scoreboard=self._scoreboard(actors, items, champions, viewer, ultimate_ready,heroes),
                    me=_hud(view.seats[viewer % 5], actors[viewer], visible, tick, viewer, tick_ms),
                    winner=None if world.winner is None else side(int(world.winner == "Red")),
                    truncated=world.truncated, last_seen=ghosts)

    def _resolve(self, view, i, action):
        if not isinstance(action, dict) or type(action.get("op")) is not str:
            raise ValueError("Expected an action dictionary with op")
        op = action["op"]
        fields = set(action) - {"op"}
        if op in ("Hold", "Stop", "Recall") and not fields:
            return dict(op=op)
        if op == "Buy" and fields == {"item"}:
            item = action["item"]
            if type(item) is int and 0 < item <= 65535:
                return dict(op=op, item=item)
        if op == "Learn" and fields == {"slot"} and action["slot"] in tuple("QWER"):
            return dict(op=op, slot=action["slot"])
        if op in ("Sell", "UseItem"):
            slot = action.get("slot")
            if type(slot) is not int or not 0 <= slot < 6:
                raise ValueError("Inventory slot must be 0..5")
            if fields == {"slot"}:
                return dict(op=op, slot=slot)
            if op == "UseItem" and fields == {"slot", "point"}:
                return dict(op=op, slot=slot, point=_point(action["point"]))
        if fields != {"point"}:
            raise ValueError("Invalid action or arguments")
        p = _point(action["point"])
        if op in ("D", "F"):
            op = _summoners(i)["DF".index(op)]
        if op in ("Move", "AttackMove", "Ward", "Flash", "Heal"):
            return dict(op=op, point=p)
        if view is None and (op in ("RightClick", "Smite") or op in tuple("QWER")):
            raise RuntimeError("Call observe(seat=...) for this team at the current tick")
        if op in ("RightClick", "Smite"):
            target = _pick(view.units, i // 5, p, self._selection)
            if target is not None:
                return dict(op="Attack" if op == "RightClick" else op, target=target)
            return dict(op="Move", point=p) if op == "RightClick" else dict(op="Hold")
        if op in tuple("QWER"):
            kit = self._kits[_name("champions", view.tab["tab_champions"][i]).lower().replace("_", "")]
            skill = kit["QWER".index(op)]
            aim = skill["target"]
            if aim == "Passive":
                return dict(op="Hold")
            target = None
            if aim in ("Enemy", "Ally", "Any"):
                kinds = skill["target_kinds"]
                target = _pick(view.units, i // 5, p, self._selection, aim, kinds)
                if target is None and aim == "Ally" and "Hero" in kinds:
                    # Match the client's self-cast fallback on a missed ally click.
                    own = next(u for u in view.units if u["seat"] == i)
                    if own["hp"] > 0:
                        target = int(own["id"]), int(own["generation"])
                if target is None:
                    return dict(op="Hold")
            return dict(op="Cast", slot=op, point=p, target=target)
        raise ValueError("Unsupported player action")

    def _orders(self, index, actions):
        if not isinstance(actions, dict):
            raise ValueError("Expected a dictionary keyed by seat")
        views = self._views(index, click=True)
        orders = []
        for seat, action in actions.items():
            order = self._resolve(views[_seat(seat) // 5], seat, action)
            if order["op"] != "Hold":
                orders.append((seat, order))
        return orders

    def step(self, actions, *, ticks=4, observe=ALL):
        """Submit once at T, execute at T + delay in Rust, return boundary summaries."""
        if type(ticks) is not int or not 1 <= ticks <= 3600:
            raise ValueError("ticks must be an integer in 1..3600")
        if type(observe) is not int or observe not in (NONE, BLUE, RED, ALL):
            raise ValueError("observe must be NONE, BLUE, RED or ALL")
        rows = [actions] if self._single else actions
        if not isinstance(rows, list) or len(rows) != len(self._worlds):
            raise ValueError("Expected one action dictionary per World, in the original order")

        for i,w in enumerate(self._worlds):
            if _done(w):
                self._views(i)
        active = [i for i, w in enumerate(self._worlds) if not _done(w)]
        results = [_result(w, skipped=True) if _done(w) else None for w in self._worlds]
        if active:
            # Resolve the complete input before consuming any sequence numbers.
            orders = [self._orders(i, rows[i]) for i in active]
            worlds = [self._worlds[i] for i in active]
            commands = [[w.command(seat, tick=w.tick + self._delay, **order) for seat, order in group]
                        for w, group in zip(worlds, orders)]
            try:
                batch = self._host.step_ticks(worlds, ticks, commands, mask=observe)
            except _rift.BatchError as exc:
                # Other rows may already have advanced. Never retry them.
                batch = exc.batch
            self._store_step(batch, active)
            for row, i in enumerate(active):
                result = batch.results[row]
                status = int(result["status"])
                results[i] = _result(self._worlds[i], advanced=int(result["advanced"]), status=status)
        else:
            self._store_step(None, [])
        return results[0] if self._single else results
