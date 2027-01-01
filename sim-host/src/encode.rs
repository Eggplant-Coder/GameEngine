//! The pipe transmits shared geometry once per team. Fields that differ by
//! observer (e.g. attack range) are masks indexed by absolute seat number.
use crate::wire::*;
use sim_core::*;
use std::time::Instant;
const NA: u32 = u32::MAX;
type Buffer = Vec<u8>;
#[path = "matrix.rs"]
mod matrix;
fn words(b: &mut Buffer, n: impl IntoIterator<Item = u32>) {
    for v in n {
        b.extend(v.to_le_bytes())
    }
}
fn scalars(b: &mut Buffer, n: impl IntoIterator<Item = f64>) {
    for v in n {
        b.extend((v as f32).to_le_bytes())
    }
}
fn pair(id: Option<EntityId>) -> [u32; 2] {
    id.map_or([NA, 0], |v| [v.slot, v.generation])
}
fn event(b: &mut Buffer, e: &Event) {
    use EventKind::*;
    let (kind, detail) = match e.kind {
        Applied => (0, 0),
        Rejected(r) => (1, code(r)),
        Basic => (2, 0),
        Release(s) => (3, s as u32),
        Hit => (4, 0),
        Death => (5, 0),
        Respawn => (6, 0),
        Purchase => (7, 0),
        Sale => (8, 0),
        Learned(s) => (9, s as u32),
        Recall => (10, 0),
        Returned => (11, 0),
        Interrupted => (12, 0),
        Gold => (13, 0),
        Level => (14, 0),
        Victory => (15, 0),
        Ward => (16, 0),
        Flash => (17, 0),
        Heal => (18, 0),
        Smite => (19, 0),
        Objective => (20, 0),
        CampReset => (21, 0),
        Herald => (22, 0),
        Item => (23, 0),
        BasicRelease => (24, 0),
        LastHit => (25, 0),
        Channel(slot) => (26, slot as u32),
        ChannelComplete(slot) => (27, slot as u32),
    };
    b.extend(e.id.to_le_bytes());
    b.extend(e.seq.unwrap_or(0).to_le_bytes());
    words(b, [e.tick, kind]);
    words(b, pair(e.source));
    words(b, pair(e.target));
    words(b, [detail, u32::from(e.seq.is_some())]);
    b.extend(e.value.to_le_bytes())
}
fn actor(b: &mut Buffer, u: &HeroView, seat: u8, permit: Permit) {
    let (order, target, p) = match u.order {
        Order::Idle => (0, None, Point::ZERO),
        Order::Move(p) => (2, None, p),
        Order::AttackMove(p) => (3, None, p),
        Order::Attack(v) => (4, Some(v), Point::ZERO),
    };
    words(
        b,
        [
            u.id.slot,
            u.id.generation,
            seat as u32,
            u.level as u32,
            order,
        ],
    );
    words(b, pair(target));
    words(b, [u.skill_points as u32]);
    words(b, u.rank.map(u32::from));
    words(b, u.ready);
    words(b, u.items.map(u32::from));
    words(b, u.item_ready);
    let a = u.actions;
    let mask = [
        a.locomotion,
        a.attack,
        a.shop,
        a.recall,
        a.flash,
        a.heal,
        a.smite,
        a.ward,
    ]
    .into_iter()
    .chain(a.learn)
    .chain(a.cast)
    .enumerate()
    .fold(0u32, |s, (i, flag)| s | (u32::from(flag) << i));
    words(
        b,
        [
            mask,
            u.recall_until,
            u.attacks_at,
            u.respawn,
            u.casting.map_or(NA, |s| s as u32),
            u.release,
            u.kills,
            u.deaths,
            u.assists,
            u.cs,
            u.flash_ready,
            u.heal_ready,
            u.smite_ready,
            u.ward_ready,
            u.eye,
            u.wards as u32,
            u.smites as u32,
            u.treats as u32,
            u.focus as u32,
            u.e_charges as u32,
            permit.epoch(),
        ],
    );
    scalars(b, [u.xp, u.next_level_xp, p.x, p.y]);
    b.extend(u.last_seq.to_le_bytes());
    words(
        b,
        [
            u.recasts as u32,
            u.recast_until,
            u.recast_ready,
            u.charge_start.unwrap_or(NA),
            u.stance,
            u.stacks,
            u.ward_next,
            u.smite_next,
            u.e_next,
        ],
    );
}
fn unit(b: &mut Buffer, u: &UnitView, range: u32, inactive: bool, ordinal: usize) {
    words(
        b,
        [u.id.slot, u.id.generation, u.team as u32, u.kind as u32],
    );
    let with_score = inactive || u.seat.is_some();
    if with_score {
        words(
            b,
            [
                u.seat.map_or(NA, u32::from),
                u.champion.map_or(NA, |v| v as u32),
            ],
        );
    } else {
        debug_assert!(u.champion.is_none() && u.score.is_none());
    }
    words(
        b,
        [
            u.level as u32,
            u.monster.map_or(NA, |v| v as u32),
            u.lane.map_or(NA, u32::from),
            u.site.map_or(NA, u32::from),
            u.pet.map_or(NA, |v| v as u32),
            u32::from(u.attackable),
            range,
        ],
    );
    words(b, pair(u.owner));
    words(b, pair(u.target));
    let e = &u.effects;
    words(
        b,
        [
            u.windup,
            e.stunned,
            e.silenced,
            e.rooted,
            e.slowed,
            e.haste,
            e.red,
            e.blue,
            e.baron,
            e.elder,
            e.revealed,
            u32::from(u.empowered),
        ],
    );
    if inactive {
        scalars(b, [u.pos.x, u.pos.y, u.hp, u.max_hp, u.mana, u.max_mana]);
    }
    scalars(b, [u.radius, u.moving.x, u.moving.y]);
    if inactive {
        scalars(b, [e.shield, e.magic_shield]);
    }
    scalars(b, [u.ad, u.armor, u.mr, u.ms, u.attack_speed, u.range]);
    let s = u.score.unwrap_or_default();
    words(
        b,
        [
            u.casting.map_or(NA, |k| k as u32),
            u.release,
            u32::from(u.spin),
            u32::from(u.dash),
            u.marked as u32,
        ],
    );
    if with_score {
        words(b, [s.kills, s.deaths, s.assists, s.cs]);
        words(b, s.items.map(u32::from));
    }
    words(b, [ordinal as u32]);
}
fn missile(b: &mut Buffer, p: &ProjectileView) -> u32 {
    let (kind, hero, slot) = match p.kind {
        ProjectileKind::Attack => (0, NA, NA),
        ProjectileKind::Volley => (1, 0, 1),
        ProjectileKind::Flurry => (2, 0, 0),
        ProjectileKind::Crystal => (3, 0, 3),
        ProjectileKind::Hawk => (4, 0, 2),
        ProjectileKind::Spell(h, s) => (5, h as u32, s as u32),
    };
    words(b, [p.team as u32, kind, hero, slot]);
    words(b, pair(p.owner));
    words(b, pair(p.target));
    scalars(b, [p.radius]);
    kind
}
impl Default for Output {
    fn default() -> Self {
        Self {
            tables: std::array::from_fn(|_| Buffer::new()),
            recorded: Vec::new(),
        }
    }
}
pub(crate) struct Output {
    pub tables: [Buffer; TABLES],
    pub recorded: Vec<Input>,
}
impl std::ops::Index<u32> for Output {
    type Output = Buffer;
    fn index(&self, t: u32) -> &Buffer {
        &self.tables[t as usize]
    }
}
impl std::ops::IndexMut<u32> for Output {
    fn index_mut(&mut self, t: u32) -> &mut Buffer {
        &mut self.tables[t as usize]
    }
}
impl Output {
    pub fn count(&self, kind: u32) -> u32 {
        (self[kind].len() / stride(kind)) as u32
    }
    pub fn result(key: Route, tick: u32, status: u32) -> Self {
        let mut out = Self::default();
        words(
            &mut out[RESULTS],
            [
                key.match_id,
                key.generation,
                tick,
                0,
                status,
                0,
                NA,
                0,
                0,
                NA,
                0,
                0,
                0,
                0,
            ],
        );
        out
    }
    pub fn failed(task: &Task, err: u32, index: usize) -> Self {
        let mut out = Self::result(task.key, task.tick, err);
        out[RESULTS][36..40].copy_from_slice(&(index as u32).to_le_bytes());
        if task.mask != 0 {
            out.fill_empty();
        }
        out
    }
    pub fn fill_empty(&mut self) {
        self.blank(TEAM_KILLS, 1);
        self.blank(KILL_FEED, FEED_CAPACITY);
        self.blank(KILL_FEED_COUNT, 1);
        self.blank_team();
        self.blank_team();
    }
    fn blank(&mut self, section: u32, n: usize) {
        let b = &mut self[section];
        b.resize(b.len() + stride(section) * n, 0);
    }
    fn blank_actor(&mut self) {
        for (k, n) in [
            (META_SEATS, 1),
            (SELF_STATE, 1),
            (SKILLS, 4),
            (INVENTORY, 6),
            (SUMMONERS, 2),
            (ATTACK_TARGET, 1),
            (ATTACK_TARGET_MASK, 1),
        ] {
            self.blank(k, n);
        }
    }
    fn blank_team(&mut self) {
        let pos = self[META_TEAMS].len();
        self.blank(META_TEAMS, 1);
        for (field, k) in [
            (DEATH_START, META_DEATHS),
            (LIVE_START, UNIT_VALUES),
            (SHOT_START, SHOT_VALUES),
            (AREA_START, AREA_VALUES),
            (INACTIVE_START, INACTIVE),
        ] {
            let value = self.count(k);
            self[META_TEAMS][pos + field..pos + field + 4].copy_from_slice(&value.to_le_bytes());
        }
        self.blank(META_HEROES, SEATS);
        self.blank(HEROES, SEATS);
        self.blank(ALLY_R_READY, 5);
        for _ in 0..5 {
            self.blank_actor();
        }
    }
    fn team(&mut self, world: &World, group: TeamFrame, team: usize, unit_start: u32) {
        let f = group.shared;
        if self[TEAM_KILLS].is_empty() {
            words(&mut self[TEAM_KILLS], f.kills);
            self[KILL_FEED_COUNT].push(f.kill_feed.len() as u8);
            for k in &f.kill_feed {
                let buf = &mut self[KILL_FEED];
                buf.extend([k.killer_seat, k.victim_seat]);
                buf.extend(k.assist_mask.to_le_bytes());
                buf.extend((k.age_seconds as f32).to_le_bytes());
            }
            self.blank(KILL_FEED, FEED_CAPACITY - f.kill_feed.len());
        }
        let mut actors = [None; SEATS];
        let mut indices = [0; SEATS];
        let mut facing = [0.; 2 * SEATS];
        let offsets = [
            unit_start,
            f.units.len() as u32,
            self.count(SHOT_VALUES),
            f.projectiles.len() as u32,
            self.count(AREA_VALUES),
            f.areas.len() as u32,
            self.count(EVENTS),
            f.events.len() as u32,
            self.count(GHOSTS),
            f.last_seen.len() as u32,
        ];
        let live_start = self.count(UNIT_VALUES);
        let inactive_start = self.count(INACTIVE);
        self[META_UNITS].reserve(f.units.len() * stride(META_UNITS));
        self[UNIT_VALUES].reserve(f.units.len() * stride(UNIT_VALUES));
        for (i, u) in f.units.iter().enumerate() {
            if let Some(seat) = u.seat {
                let seat = seat as usize;
                actors[seat] = Some(u);
                indices[seat] = i;
                if let Some(d) = u.cast_pose.and_then(|p| p.facing) {
                    facing[2 * seat] = d.x;
                    facing[2 * seat + 1] = d.y;
                }
            }
            if u.hp as f32 <= 0. {
                // Only the compatibility API exposes inactive rows. These do
                // not enter a live matrix and cannot be selected.
                unit(&mut self[INACTIVE], u, group.range[i], true, i);
            } else if u.seat.is_none() {
                matrix::live(&mut self[UNIT_VALUES], u, team);
                unit(&mut self[META_UNITS], u, group.range[i], false, i);
            }
        }
        for j in 0..SEATS {
            let seat = matrix::relative(j, team);
            if let Some(u) = actors[seat].filter(|u| u.hp as f32 > 0.) {
                let i = indices[seat];
                unit(&mut self[META_HEROES], u, group.range[i], false, i);
                words(&mut self[META_HEROES], [1]);
            } else {
                self.blank(META_HEROES, 1);
            }
        }
        for seat in team * 5..team * 5 + 5 {
            if let Some(u) = &group.actors[seat] {
                actor(
                    &mut self[META_SEATS],
                    u,
                    seat as u8,
                    world.seat(seat as u8).unwrap(),
                );
                matrix::player(
                    self,
                    seat,
                    actors[seat].expect("own seat in team frame"),
                    u,
                    &f,
                );
            } else {
                self.blank_actor();
            }
        }
        matrix::heroes(self, &f, team, &actors);
        let segments = [
            live_start,
            self.count(UNIT_VALUES) - live_start,
            inactive_start,
            self.count(INACTIVE) - inactive_start,
        ];
        let death_start = self.count(META_DEATHS);
        for e in &f.events {
            if let Some(c) = e.death {
                let index = self.count(EVENTS);
                let buf = &mut self[META_DEATHS];
                buf.extend(index.to_le_bytes());
                buf.extend(c.death_id.to_le_bytes());
                buf.extend([c.killer_seat.unwrap_or(u8::MAX), c.victim_seat]);
                buf.extend(c.assists.to_le_bytes());
            }
            event(&mut self[EVENTS], e);
        }
        let deaths = [death_start, self.count(META_DEATHS) - death_start];
        let team_row = &mut self[META_TEAMS];
        words(team_row, offsets);
        words(
            team_row,
            f.drakes.into_iter().flatten().chain(f.grubs).map(u32::from),
        );
        team_row.extend(f.first_event.to_le_bytes());
        team_row.extend(f.next_event.to_le_bytes());
        words(team_row, deaths);
        scalars(team_row, facing);
        words(team_row, segments);
        for p in &f.projectiles {
            let kind = missile(&mut self[META_PROJECTILES], p);
            matrix::projectile(&mut self[SHOT_VALUES], p, team, kind);
        }
        for a in &f.areas {
            words(
                &mut self[META_AREAS],
                [a.team as u32, a.kind as u32, a.until],
            );
            matrix::area(&mut self[AREA_VALUES], a, team);
        }
        for g in &f.last_seen {
            words(&mut self[GHOSTS], [g.seat as u32, g.level as u32, g.tick]);
            scalars(&mut self[GHOSTS], [g.pos.x, g.pos.y, g.hp]);
        }
    }
    pub fn observations(&mut self, world: &World, task: &Task, advanced: u32, elapsed: u64) {
        let timer = Instant::now();
        if task.mask != 0 {
            let mut start = 0;
            for (team, side) in [Team::Blue, Team::Red].into_iter().enumerate() {
                if let Some(group) = world
                    .team_frame(side, task.mask, task.after[team])
                    .expect("validated seat mask")
                {
                    let count = group.shared.units.len() as u32;
                    self.team(world, group, team, start);
                    start += count;
                } else {
                    self.blank_team();
                }
            }
        }
        let key = world.route();
        let accepted = self.count(RECEIPTS);
        words(
            &mut self[RESULTS],
            [
                key.match_id,
                key.generation,
                world.tick(),
                advanced,
                0,
                task.mask,
                world.winner().map_or(NA, |t| t as u32),
                u32::from(world.truncated()),
                accepted,
                NA,
            ],
        );
        self[RESULTS].extend(elapsed.to_le_bytes());
        self[RESULTS].extend((timer.elapsed().as_nanos() as u64).to_le_bytes());
    }
    pub fn accept(&mut self, receipt: &Receipt, seat: u8, key: Route) {
        self[RECEIPTS].extend(receipt.seq.to_le_bytes());
        words(
            &mut self[RECEIPTS],
            [key.match_id, receipt.scheduled_tick, seat as u32, 0],
        );
    }
    pub fn diagnostics(&mut self, w: &World) {
        let s = w.summary();
        let b = &mut self[HEALTH];
        words(
            b,
            [
                s.alive_champions,
                s.minions,
                s.monsters,
                s.wards,
                s.summons,
                s.structures,
                s.shots,
                s.zones,
            ]
            .map(|v| v as u32),
        );
        words(
            b,
            [
                s.waves,
                s.minion_kills,
                s.towers_fallen[0],
                s.towers_fallen[1],
            ],
        );
        for n in s.lane_damage {
            b.extend(n.to_le_bytes())
        }
        b.extend((w.snapshot().map_or(0, |v| v.len()) as u64).to_le_bytes());
        let usage = w.usage();
        words(b, usage.peaks);
        words(b, usage.capacity);
        words(b, usage.allocations);
        for n in [
            usage.samples,
            usage.queries,
            usage.candidates,
            usage.max_candidates as u64,
        ] {
            b.extend(n.to_le_bytes())
        }
    }
    pub fn append_result(&mut self, single: Output) {
        self[RESULTS].extend_from_slice(&single[RESULTS]);
    }
    pub fn finish(&self, op: u16, id: u64, n: usize) -> Result<Vec<u8>, u32> {
        let tables = self
            .tables
            .iter()
            .enumerate()
            .filter(|(_, v)| !v.is_empty())
            .map(|(i, v)| (i as u32, v.as_slice()))
            .collect::<Vec<_>>();
        build(op, id, n, 0, &tables)
    }
}

#[test]
fn channel_events_are_distinct_and_keep_slot_offsets() {
    let schema: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../protocol/schema.json")).unwrap();
    for (kind, name, code) in [
        (EventKind::Release(Slot::E), "Release", 3),
        (EventKind::Channel(Slot::E), "Channel", 26),
        (EventKind::ChannelComplete(Slot::E), "ChannelComplete", 27),
    ] {
        let mut frame = vec![];
        event(
            &mut frame,
            &Event {
                death: None,
                id: 1,
                tick: 0,
                seq: None,
                source: None,
                target: None,
                value: 0.,
                kind,
            },
        );
        assert_eq!(frame.len(), stride(EVENTS));
        assert_eq!(u32::from_le_bytes(frame[20..24].try_into().unwrap()), code);
        assert_eq!(
            u32::from_le_bytes(frame[40..44].try_into().unwrap()),
            Slot::E as u32
        );
        assert_eq!(schema["events"][code as usize], name);
    }
}
