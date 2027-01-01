//! V7 knowledge belongs to the World, never to a connection or a camera.
//! Keep this projection out of game decisions and the R006 replay digest.
use crate::{resolution::Applied, state::Hero, *};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const FEED_CAPACITY: usize = 10;
const FEED_MS: u32 = 5000;

/// Only available on the trusted death event. Team-local event IDs are
/// independent and cannot be used as a global damage identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeathCredit {
    #[serde(default)]
    pub death_id: u64,
    pub killer: Option<EntityId>,
    pub killer_seat: Option<u8>,
    pub victim_seat: u8,
    #[serde(alias = "assist_mask")]
    pub assists: u16,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreLine {
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub cs: u32,
    pub level: u8,
    pub dead: bool,
    pub respawn_seconds: u32,
}

/// Absolute seats for both teams. No source position, target ID or private timer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct KillNotice {
    pub killer_seat: u8,
    pub victim_seat: u8,
    pub assist_mask: u16,
    pub age_seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RememberedCast {
    pub slot: Slot,
    pub facing: Option<Point>,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HeroHistory {
    pub seat: u8,
    pub tick: u32,
    pub pos: Point,
    pub hp: f64,
    pub max_hp: f64,
    pub mana: f64,
    pub max_mana: f64,
    pub shield: f64,
    pub magic_shield: f64,
    pub cast: Option<RememberedCast>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
struct Record {
    history: Option<HeroHistory>,
    items: [u16; 6],
    kills: u32,
    deaths: u32,
    assists: u32,
    cs: u32,
    level: u8,
    // Authorization only. The sole clock is the authoritative respawn_tick.
    disclosed: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Kill {
    killer: u8,
    victim: u8,
    assists: u16,
    tick: u32,
}
impl Kill {
    fn live(self, now: u32) -> bool {
        now.saturating_sub(self.tick) < ms(FEED_MS)
    }
    fn valid(self) -> bool {
        if self.killer as usize >= SEATS
            || self.victim as usize >= SEATS
            || Team::of(self.killer) == Team::of(self.victim)
        {
            return false;
        }
        let permitted = (0x1fu16 << (5 * Team::of(self.killer).side())) & !(1 << self.killer);
        self.assists & !permitted == 0
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Knowledge {
    // Exactly one opposing viewer-team per seat. Allies use live values.
    enemies: [Record; SEATS],
    feed: VecDeque<Kill>,
}

impl Record {
    fn live(h: &Hero) -> Self {
        Self {
            kills: h.kills,
            deaths: h.deaths,
            assists: h.assists,
            cs: h.cs,
            level: h.level,
            items: h.items,
            disclosed: h.respawn_tick != 0,
            history: None,
        }
    }
    fn line(&self, hero: &Hero, tick: u32) -> ScoreLine {
        let remaining = if self.disclosed {
            hero.respawn_tick.saturating_sub(tick)
        } else {
            0
        };
        ScoreLine {
            kills: self.kills,
            deaths: self.deaths,
            assists: self.assists,
            cs: self.cs,
            level: self.level,
            dead: remaining > 0,
            respawn_seconds: elapsed_ms(remaining).div_ceil(1000),
        }
    }
}

impl Knowledge {
    pub fn prune(&mut self, tick: u32, heroes: &[Hero]) {
        while self.feed.front().is_some_and(|v| !v.live(tick)) {
            self.feed.pop_front();
        }
        for (r, h) in self.enemies.iter_mut().zip(heroes) {
            if r.disclosed && h.respawn_tick == 0 {
                r.disclosed = false;
            }
        }
    }
    pub fn feed(&self, tick: u32) -> Vec<KillNotice> {
        self.feed
            .iter()
            .filter(|e| e.live(tick))
            .map(|e| KillNotice {
                killer_seat: e.killer,
                victim_seat: e.victim,
                assist_mask: e.assists,
                age_seconds: seconds(tick - e.tick),
            })
            .collect()
    }
    fn notify(&mut self, tick: u32, victim: u8, killer: Option<u8>, assists: u16, disclosed: bool) {
        if disclosed || killer.is_some() {
            let dead = &mut self.enemies[victim as usize];
            dead.deaths += 1;
            dead.disclosed = true;
        }
        let Some(killer) = killer else { return };
        self.enemies[killer as usize].kills += 1;
        for (i, r) in self.enemies.iter_mut().enumerate() {
            if assists & (1 << i) != 0 {
                r.assists += 1;
            }
        }
        let kill = Kill {
            tick,
            killer,
            victim,
            assists,
        };
        debug_assert!(kill.valid());
        if self.feed.len() >= FEED_CAPACITY {
            self.feed.pop_front();
        }
        self.feed.push_back(kill);
    }
    pub fn valid(&self, state: &state::State, rules: &Rules) -> bool {
        let mut last = 0;
        if self.feed.len() > FEED_CAPACITY {
            return false;
        }
        for &kill in &self.feed {
            if !kill.valid() || kill.tick < last || kill.tick > state.tick || !kill.live(state.tick)
            {
                return false;
            }
            last = kill.tick;
        }
        // Both team logs may carry the same credit, but only once per team.
        let mut known = std::collections::BTreeMap::new();
        for (side, stream) in state.events.iter().enumerate() {
            for event in &stream.log {
                let Some(c) = event.death else {
                    if event.kind == EventKind::Death
                        && state.heroes.iter().any(|h| Some(h.id) == event.target)
                    {
                        return false;
                    }
                    continue;
                };
                let Some(victim) = state.heroes.get(c.victim_seat as usize) else {
                    return false;
                };
                if event.kind != EventKind::Death
                    || event.target != Some(victim.id)
                    || c.death_id == 0
                    || c.death_id > state.event_serial
                {
                    return false;
                }
                if let Some(k) = c.killer_seat {
                    let kill = Kill {
                        killer: k,
                        victim: c.victim_seat,
                        assists: c.assists,
                        tick: event.tick,
                    };
                    if !kill.valid() || c.killer != Some(state.heroes[k as usize].id) {
                        return false;
                    }
                } else if c.killer.is_some()
                    || c.assists & !(31u16 << (5 * Team::of(c.victim_seat).opp().side())) != 0
                {
                    return false;
                }
                if let Some((other, tick, credit)) = known.insert(c.death_id, (side, event.tick, c))
                    && (other == side || tick != event.tick || c != credit)
                {
                    return false;
                }
            }
        }
        for (i, r) in self.enemies.iter().enumerate() {
            let hero = &state.heroes[i];
            if r.kills > hero.kills
                || r.deaths > hero.deaths
                || r.assists > hero.assists
                || r.cs > hero.cs
                || r.level > 18
                || r.items
                    .iter()
                    .any(|id| *id != 0 && !rules.items.contains_key(id))
                || (r.disclosed && hero.respawn_tick == 0)
            {
                return false;
            }
            if let Some(h) = r.history {
                if h.seat as usize != i
                    || h.tick > state.tick
                    || !h.pos.valid()
                    || r.level == 0
                    || [h.hp, h.max_hp, h.mana, h.max_mana, h.shield, h.magic_shield]
                        .iter()
                        .any(|x| !x.is_finite() || *x < 0.)
                    || h.cast.and_then(|c| c.facing).is_some_and(|p| !p.valid())
                {
                    return false;
                }
            } else if r.level != 0 || r.items != [0; 6] || r.cs != 0 {
                return false;
            }
        }
        true
    }
}

/// Exists only within one ledger commit. Never retain a VecDeque index across
/// pushes. A full log may evict a row, but cannot redirect the credit.
pub(crate) struct PendingDeath {
    id: u64,
    victim: u8,
    events: [Option<u64>; 2],
    disclosed: bool,
}
impl World {
    pub(crate) fn remember_enemy(&mut self, seat: usize) {
        let hero = &self.s.heroes[seat];
        let u = &self.s.units[hero.id];
        let team = u.team.opp();
        let fx = self.effects(team, u, Some(hero));
        let cast = self.cast_pose(team, u, hero).map(|p| RememberedCast {
            slot: p.slot,
            facing: p.facing,
        });
        self.s.knowledge.enemies[seat] = Record {
            history: Some(HeroHistory {
                seat: seat as u8,
                tick: self.s.tick,
                pos: u.pos,
                hp: u.hp,
                max_hp: u.max_hp,
                mana: hero.mana,
                max_mana: hero.max_mana,
                shield: fx.shield,
                magic_shield: fx.magic_shield,
                cast,
            }),
            ..Record::live(hero)
        };
    }
    pub(crate) fn known_scores(
        &self,
        team: Team,
        tab: &mut [TabInventory; SEATS],
        units: &[UnitView],
    ) -> ([ScoreLine; SEATS], Vec<HeroHistory>) {
        let mut current = [false; SEATS];
        for u in units {
            if let Some(seat) = u.seat {
                current[seat as usize] = true;
            }
        }
        let mut history = Vec::new();
        let score = std::array::from_fn(|i| {
            let h = &self.s.heroes[i];
            if team == Team::of(i as u8) || current[i] {
                return Record::live(h).line(h, self.tick());
            }
            let r = &self.s.knowledge.enemies[i];
            if let Some(old) = r.history {
                tab[i] = TabInventory {
                    champion: Some(h.champion),
                    items: r.items,
                };
                history.push(old);
            }
            r.line(h, self.tick())
        });
        (score, history)
    }
    pub(crate) fn begin_death(&mut self, e: &Applied) -> Option<PendingDeath> {
        let before = self.s.events.each_ref().map(|stream| stream.next);
        self.emit(EventKind::Death, e.source, Some(e.target), 0.);
        let victim = self.s.units[e.target].seat?;
        let events =
            std::array::from_fn(|i| (self.s.events[i].next != before[i]).then_some(before[i]));
        let seen = events[Team::of(victim).opp().side()].is_some();
        if seen {
            self.remember_enemy(victim as usize);
        }
        let epic = self
            .s
            .units
            .get(e.source)
            .and_then(|u| u.monster)
            .is_some_and(MonsterKind::epic);
        Some(PendingDeath {
            id: e.event_id,
            victim,
            events,
            disclosed: seen || epic,
        })
    }
    pub(crate) fn finish_death(
        &mut self,
        pending: PendingDeath,
        e: &Applied,
        killer: Option<u8>,
        assists: u16,
    ) {
        assert_eq!(
            pending.id, e.event_id,
            "death must match the settled damage"
        );
        let credit = DeathCredit {
            death_id: e.event_id,
            killer: killer.map(|k| self.actor(k)),
            killer_seat: killer,
            victim_seat: pending.victim,
            assists,
        };
        for (stream, expected) in self.s.events.iter_mut().zip(pending.events) {
            let Some(id) = expected else { continue };
            let first = stream.next - stream.log.len() as u64;
            if let Some(index) = id.checked_sub(first) {
                let event = &mut stream.log[index as usize];
                debug_assert!(
                    event.id == id
                        && event.target == Some(e.target)
                        && event.kind == EventKind::Death
                );
                event.death = Some(credit);
            }
        }
        self.s.knowledge.notify(
            self.s.tick,
            pending.victim,
            killer,
            assists,
            pending.disclosed,
        );
    }
}
