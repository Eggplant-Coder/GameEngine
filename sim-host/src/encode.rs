//! The pipe transmits shared geometry once per team. Fields that differ by
//! observer (e.g. attack range) are masks indexed by absolute seat number.
use crate::wire::*;
use sim_core::*;
use std::time::Instant;
const NA: u32 = u32::MAX;
type Buffer = Vec<u8>;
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
    scalars(
        b,
        [
            u.pos.x,
            u.pos.y,
            u.hp,
            u.max_hp,
            u.mana,
            u.max_mana,
            u.gold,
            u.xp,
            u.next_level_xp,
            u.ad,
            u.ap,
            u.armor,
            u.mr,
            u.attack_speed,
            u.ms,
            u.range,
            p.x,
            p.y,
        ],
    );
    b.extend(u.last_seq.to_le_bytes());
    words(
        b,
        [
            u.recasts as u32,
            u.recast_until,
            u.recast_ready,
            u.charge_start.unwrap_or(NA),
            u.stance,
            u.stacks as u32,
            u.ward_next,
            u.smite_next,
            u.e_next,
        ],
    );
    scalars(b, [u.crit, u.bonus_ad]);
}
fn unit(b: &mut Buffer, u: &UnitView, range: u32) {
    words(
        b,
        [
            u.id.slot,
            u.id.generation,
            u.team as u32,
            u.kind as u32,
            u.seat.map_or(NA, u32::from),
            u.champion.map_or(NA, |v| v as u32),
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
    scalars(
        b,
        [
            u.pos.x,
            u.pos.y,
            u.hp,
            u.max_hp,
            u.mana,
            u.max_mana,
            u.radius,
            u.moving.x,
            u.moving.y,
            e.shield,
            e.magic_shield,
            u.ad,
            u.armor,
            u.mr,
            u.ms,
            u.attack_speed,
            u.range,
        ],
    );
    let s = u.score.unwrap_or_default();
    words(
        b,
        [
            u.casting.map_or(NA, |k| k as u32),
            u.release,
            u32::from(u.spin),
            u32::from(u.dash),
            u.marked as u32,
            s.kills,
            s.deaths,
            s.assists,
            s.cs,
        ],
    );
    words(b, s.items.map(u32::from));
}
fn missile(b: &mut Buffer, p: &ProjectileView) {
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
    scalars(b, [p.pos.x, p.pos.y, p.dir.x, p.dir.y, p.speed, p.radius])
}
#[derive(Default)]
pub(crate) struct Output {
    pub tables: [Buffer; 16],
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
        out[SEATS_DATA].resize(SEATS * stride(SEATS_DATA), 0);
        out[TEAMS].resize(2 * stride(TEAMS), 0);
        out
    }
    pub fn observations(&mut self, world: &World, task: &Task, advanced: u32, elapsed: u64) {
        let timer = Instant::now();
        for team in 0..2 {
            let group = world
                .team_frame(
                    if team == 0 { Team::Blue } else { Team::Red },
                    task.mask,
                    task.after[team],
                )
                .expect("validated seat mask");
            for seat in team * 5..team * 5 + 5 {
                if let Some(u) = group.as_ref().and_then(|g| g.actors[seat]) {
                    actor(
                        &mut self[SEATS_DATA],
                        &u,
                        seat as u8,
                        world.seat(seat as u8).unwrap(),
                    )
                } else {
                    let bytes = self[SEATS_DATA].len();
                    self[SEATS_DATA].resize(bytes + stride(SEATS_DATA), 0);
                }
            }
            if let Some(group) = group {
                let f = group.shared;
                let masks = group.range;
                let offsets = [
                    self.count(UNITS),
                    f.units.len() as u32,
                    self.count(MISSILES),
                    f.projectiles.len() as u32,
                    self.count(AREAS),
                    f.areas.len() as u32,
                    self.count(EVENTS),
                    f.events.len() as u32,
                    self.count(GHOSTS),
                    f.last_seen.len() as u32,
                ];
                words(&mut self[TEAMS], offsets);
                words(
                    &mut self[TEAMS],
                    f.drakes.into_iter().flatten().chain(f.grubs).map(u32::from),
                );
                self[TEAMS].extend(f.first_event.to_le_bytes());
                self[TEAMS].extend(f.next_event.to_le_bytes());
                words(&mut self[TEAMS], f.kills);
                words(
                    &mut self[TEAMS],
                    f.tab
                        .iter()
                        .map(|row| row.champion.map_or(NA, |c| c as u32)),
                );
                for row in f.tab {
                    for item in row.items {
                        self[TEAMS].extend(item.to_le_bytes());
                    }
                }
                self[TEAMS].extend(u32::from(f.ally_ultimate_ready).to_le_bytes());
                // Only actors in this team's current frame contribute. Never
                // copy the GUI clock, target handles or aim points into the cue.
                let mut slots = [0u32; SEATS];
                let mut facing = [0.; 2 * SEATS];
                for (u, range) in f.units.iter().zip(masks) {
                    if let (Some(seat), Some(pose)) = (u.seat, u.cast_pose) {
                        let i = seat as usize;
                        slots[i] = pose.slot as u32 + 1;
                        if let Some(d) = pose.facing {
                            facing[2 * i] = d.x;
                            facing[2 * i + 1] = d.y;
                        }
                    }
                    unit(&mut self[UNITS], u, range)
                }
                words(&mut self[TEAMS], slots);
                scalars(&mut self[TEAMS], facing);
                for p in &f.projectiles {
                    missile(&mut self[MISSILES], p)
                }
                for a in &f.areas {
                    words(&mut self[AREAS], [a.team as u32, a.kind as u32, a.until]);
                    scalars(&mut self[AREAS], [a.center.x, a.center.y, a.radius])
                }
                for e in &f.events {
                    event(&mut self[EVENTS], e)
                }
                for g in &f.last_seen {
                    words(&mut self[GHOSTS], [g.seat as u32, g.level as u32, g.tick]);
                    scalars(&mut self[GHOSTS], [g.pos.x, g.pos.y, g.hp])
                }
            } else {
                let bytes = self[TEAMS].len();
                self[TEAMS].resize(bytes + stride(TEAMS), 0);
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
    /// Offsets are counts into the merged packet, not byte addresses or pool rows.
    pub fn append(&mut self, mut single: Output) {
        for team in single[TEAMS].chunks_exact_mut(stride(TEAMS)) {
            for (i, kind) in [UNITS, MISSILES, AREAS, EVENTS, GHOSTS]
                .into_iter()
                .enumerate()
            {
                let p = i * 8;
                let offset = self.count(kind) + u32_at(team, p);
                team[p..p + 4].copy_from_slice(&offset.to_le_bytes());
            }
        }
        for (a, b) in self.tables.iter_mut().zip(single.tables) {
            a.extend(b)
        }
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
