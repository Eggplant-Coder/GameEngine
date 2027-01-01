//! Neutral spawns, camp leash and rewards. The neutral clock is independent of
//! the camera, decisions and which champions have an attached controller.
use crate::{resolution::Applied, state::*, trinkets::Ward, *};
use MonsterKind::*;
use serde::{Deserialize, Serialize};
#[cfg(test)]
mod reset_tests;
impl MonsterKind {
    pub fn element(self) -> Option<usize> {
        if matches!(
            self,
            Infernal | Mountain | Ocean | Cloud | Hextech | Chemtech
        ) {
            Some(self as usize - Infernal as usize)
        } else {
            None
        }
    }
    pub fn epic(self) -> bool {
        self as usize >= Infernal as usize
    }
    pub fn scuttle(self) -> bool {
        matches!(self, FirstScuttle | Scuttle)
    }
    fn from_member(k: &str) -> Self {
        match k {
            "gromp" => Gromp,
            "blue" => Blue,
            "red" => Red,
            "krug" => AncientKrug,
            "krug-medium" => Krug,
            "wolf" => Wolf,
            "wolf-mini" => Pup,
            "raptor" => Raptor,
            "raptor-mini" => Chick,
            "scuttle" => FirstScuttle,
            "dragon" => Infernal,
            "baron" => Grub,
            _ => unreachable!("unrecognized map member"),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Jungle {
    pub drakes: [[u8; 6]; 2],
    pub grubs: [u8; 2],
    pub wards: Vec<Ward>,
    pub smites: Vec<(EntityId, EntityId)>,
    pub camps: Vec<CampState>,
    pub elements: [MonsterKind; 3],
    pub shrines: Vec<(Team, Point, u32)>,
    splits: Vec<(u32, u8, Point, u8)>,
    crabs: [usize; 2],
    pub objective_kills: u32,
    pub pets: crate::summons::Pets,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CampState {
    pub next: u32,
    pub species: MonsterKind,
    pub center: Point,
    pub members: Vec<Monster>,
    pub level: u8,
    pub aggro: Option<EntityId>,
    patience: u32,
    reset: Option<u32>,
    grace: u32,
    last_hit: u32,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Monster {
    pub id: EntityId,
    home: Point,
}
pub(crate) fn sample(rng: &mut u64, n: usize) -> usize {
    *rng = rng.wrapping_add(0x9e3779b97f4a7c15);
    let mut x = *rng;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((x ^ (x >> 31)) % n as u64) as usize
}
impl Jungle {
    pub fn new(r: &Rules, mut seed: u64) -> Self {
        let mut list = [Infernal, Mountain, Ocean, Cloud, Hextech, Chemtech];
        for i in 0..3 {
            let j = i + sample(&mut seed, 6 - i);
            list.swap(i, j)
        }
        let elements = [list[0], list[1], list[2]];
        let mut crabs = Vec::new();
        let camps = rift()
            .geo
            .camps
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let mut species = MonsterKind::from_member(&c.members[0].kind);
                if species == Infernal {
                    species = elements[0]
                }
                if species.scuttle() {
                    crabs.push(i)
                }
                let d = &r.jungle.monsters[species as usize];
                CampState {
                    next: at(d.initial),
                    species,
                    center: c.members[0].pos,
                    members: vec![],
                    level: 1,
                    aggro: None,
                    patience: 0,
                    reset: None,
                    grace: 0,
                    last_hit: 0,
                }
            })
            .collect();
        Self {
            drakes: [[0; 6]; 2],
            grubs: [0; 2],
            wards: vec![],
            smites: vec![],
            camps,
            elements,
            shrines: vec![],
            splits: vec![],
            crabs: crabs.try_into().unwrap(),
            objective_kills: 0,
            pets: Default::default(),
        }
    }
}
impl State {
    fn monster(&mut self, r: &Rules, site: usize, kind: MonsterKind, p: Point) {
        let campus = &mut self.battle.as_mut().unwrap().jungle.camps[site];
        let d = &r.jungle.monsters[kind as usize];
        let idx = campus.level.max(d.min_level) as usize - 1;
        let home = rift().reachable(p, d.path_radius, Team::Neutral);
        self.serial += 1;
        let mut u = Unit::blank(Kind::Monster, Team::Neutral, home, self.serial);
        u.site = Some(site as u8);
        u.monster = Some(kind);
        u.radius = d.radius;
        u.path_radius = d.path_radius;
        u.max_hp = d.hp[idx];
        u.hp = u.max_hp;
        u.armor = d.armor[idx];
        u.mr = d.mr[idx];
        u.ms = d.ms;
        u.ad = d.ad[idx];
        u.range = d.range;
        u.attack_speed = d.attack_speed;
        u.windup = r.jungle.assumptions.windup;
        let id = self.units.insert(u);
        campus.members.push(Monster { id, home });
    }
    fn spawn_camp(&mut self, r: &Rules, site: usize, level: u8) {
        let camp = &mut self.battle.as_mut().unwrap().jungle.camps[site];
        let kind = camp.species;
        let d = &r.jungle.monsters[kind as usize];
        camp.level = level.max(d.min_level);
        camp.next = u32::MAX;
        camp.patience = at(r.jungle.assumptions.patience);
        camp.reset = None;
        camp.aggro = None;
        camp.grace = 0;
        camp.last_hit = self.tick;
        let center = camp.center;
        if kind == Grub {
            for offset in [
                Point::new(0., -150.),
                Point::new(130., 75.),
                Point::new(-130., 75.),
            ] {
                self.monster(r, site, Grub, center + offset)
            }
        } else if kind.epic() || kind.scuttle() {
            self.monster(r, site, kind, center)
        } else {
            for member in &rift().geo.camps[site].members {
                self.monster(r, site, MonsterKind::from_member(&member.kind), member.pos)
            }
        }
    }
    fn respawn_at(&mut self, r: &Rules, site: usize) {
        let j = &mut self.battle.as_mut().unwrap().jungle;
        let k = j.camps[site].species;
        let t = self.tick;
        let delay = |k: MonsterKind| t + at(r.jungle.monsters[k as usize].respawn);
        let initial = |k: MonsterKind| at(r.jungle.monsters[k as usize].initial);
        let (dest, kind, next) = if k.scuttle() {
            if j.crabs.iter().any(|&v| !j.camps[v].members.is_empty()) {
                return;
            }
            let d = j.crabs[sample(&mut self.rng, 2)];
            (d, Scuttle, delay(Scuttle))
        } else if k.element().is_some() {
            let counts = j.drakes.map(|c| c.iter().sum::<u8>());
            let next = if counts.into_iter().max().unwrap() >= 4 {
                Elder
            } else {
                j.elements[(counts[0] + counts[1]).min(2) as usize]
            };
            (site, next, delay(next))
        } else if k == Grub {
            (site, Herald, initial(Herald))
        } else if k == Herald {
            (site, Baron, initial(Baron))
        } else {
            (site, k, delay(k))
        };
        let c = &mut j.camps[dest];
        c.species = kind;
        c.next = next
    }
}
impl World {
    pub(crate) fn jungle_upkeep(&mut self) -> bool {
        let level = self.average_level().round() as u8;
        let s = &mut self.s;
        let t = s.tick;
        let j = &mut s.battle.as_mut().unwrap().jungle;
        let mut changed = false;
        j.wards.retain(|w| {
            if w.expires == u32::MAX {
                let u = &mut s.units[w.id];
                if u.alive() && u.hp < u.max_hp && elapsed_ms(t) >= u.regen_at_ms {
                    u.hp += 1.;
                    u.regen_at_ms += self.rules.items[&2055].ward_spec().regen_interval_ms
                }
            }
            if t >= w.expires || !s.units[w.id].alive() {
                s.units.remove(w.id);
                changed = true;
                false
            } else {
                true
            }
        });
        j.shrines.retain(|&(_, _, until)| until > t);
        let count = j.camps.len();
        let mut due = Vec::new();
        j.splits.retain(|&(tick, site, pos, n)| {
            if t >= tick {
                due.push((site, pos, n));
                false
            } else {
                true
            }
        });
        for (site, pos, n) in due {
            for offset in [
                Point::new(45., 0.),
                Point::new(-45., 0.),
                Point::new(0., 45.),
                Point::new(0., -45.),
            ]
            .into_iter()
            .take(n as usize)
            {
                s.monster(&self.rules, site as usize, MiniKrug, pos + offset);
            }
            changed = true
        }
        for site in 0..count {
            let j = &mut s.battle.as_mut().unwrap().jungle;
            let c = &mut j.camps[site];
            if t >= c.next {
                s.spawn_camp(&self.rules, site, level);
                changed = true;
                continue;
            }
            if c.members.is_empty() {
                continue;
            }
            let despawn = match c.species {
                Grub => 885,
                Herald => 1185,
                _ => 0,
            };
            let expired = despawn > 0 && t >= sec(despawn + if c.aggro.is_some() { 10 } else { 0 });
            let marked = matches!(c.species, AncientKrug | Wolf | Raptor)
                && t >= c.last_hit + sec(10)
                && !c
                    .members
                    .iter()
                    .any(|m| s.units[m.id].monster == Some(c.species) && s.units[m.id].alive());
            c.members.retain(|m| {
                if expired || marked || !s.units[m.id].alive() {
                    s.units.remove(m.id);
                    changed = true;
                    false
                } else {
                    true
                }
            });
            if c.members.is_empty() {
                c.aggro = None;
                c.reset = None;
                if !j.splits.iter().any(|&(_, i, _, _)| i as usize == site) {
                    s.respawn_at(&self.rules, site)
                }
            }
        }
        changed
    }
    pub(crate) fn camp_actions(&mut self) {
        let Some(b) = self.s.battle.as_ref() else {
            return;
        };
        let n = b.jungle.camps.len();
        let t = self.s.tick;
        for i in 0..n {
            let j = &mut self.s.battle.as_mut().unwrap().jungle;
            let c = &mut j.camps[i];
            if c.members.is_empty() || c.aggro.is_none() && c.reset.is_none() {
                continue;
            }
            let d = &self.rules.jungle.monsters[c.species as usize];
            let cfg = &self.rules.jungle;
            let leash = d.leash;
            let patience = at(cfg.assumptions.patience);
            if c.reset.is_none() {
                let target = c
                    .aggro
                    .and_then(|id| self.s.units.get(id))
                    .filter(|v| v.alive());
                let out = c
                    .members
                    .iter()
                    .map(|m| self.s.units[m.id].pos.distance(c.center))
                    .fold(0., f64::max);
                if target.is_none() || t >= c.last_hit + sec(10) && c.species.scuttle() {
                    c.patience = 0;
                } else if t >= c.grace && out > leash && !c.species.scuttle() {
                    let loss = 1
                        + ((out - leash) / cfg.assumptions.leash_margin) as u32
                        + u32::from(t > c.last_hit + sec(1));
                    c.patience = c.patience.saturating_sub(loss)
                } else if out < leash {
                    c.patience = (c.patience + 1).min(patience)
                }
                if c.patience == 0 {
                    c.reset = Some(t);
                    c.aggro = None;
                    for m in &c.members {
                        let u = &mut self.s.units[m.id];
                        u.order = Order::Idle;
                        u.swing = None;
                        u.path = Default::default()
                    }
                    let id = c.members[0].id;
                    self.emit(EventKind::CampReset, id, None, 0.);
                    continue;
                }
            }
            let reset = c.reset;
            // After the soft window and a full hard-heal cycle, a blocked
            // survivor must not keep the whole camp in reset indefinitely.
            let hard_since = reset.map(|start| start + at(cfg.soft_time));
            let hard = hard_since.is_some_and(|start| t >= start);
            let recover = hard_since
                .is_some_and(|start| hard && t - start >= at(1. / cfg.assumptions.hard_heal));
            let k = c.species;
            let aggro = c.aggro;
            let center = c.center;
            let len = c.members.len();
            let mut arrived = true;
            for m in 0..len {
                let member = self.s.battle.as_ref().unwrap().jungle.camps[i].members[m];
                let id = member.id;
                let u = &mut self.s.units[id];
                if !u.alive() {
                    continue;
                }
                if reset.is_some() {
                    let fraction = if hard {
                        self.rules.jungle.assumptions.hard_heal
                    } else {
                        self.rules.jungle.soft_heal
                    };
                    let base = self.rules.jungle.monsters[u.monster.unwrap() as usize].ms;
                    u.ms = base * if hard { 2. } else { 1.2 };
                    u.hp = (u.hp + u.max_hp * fraction * DT).min(u.max_hp);
                    // Separation happens *after* walk. Its last waypoint may
                    // have been consumed just before another body pushed us.
                    if hard {
                        u.ghost = u.ghost.max(t + 1);
                    }
                    if recover && u.pos.distance(member.home) > 0.1 {
                        // Home was projected to a walkable point at spawn.
                        // No swept contact across the recovery displacement.
                        u.pos = member.home;
                        u.previous = member.home;
                        u.path = Default::default();
                        u.ms = base;
                    } else if u.pos.distance(member.home) > 0.1 {
                        arrived = false;
                        if !u.path.points.is_empty() && u.path.next >= u.path.points.len() {
                            u.path.points.clear();
                            u.path.next = 0;
                            u.path.retry = t;
                        }
                        self.walk(id, member.home)
                    } else {
                        u.ms = base
                    }
                    continue;
                }
                if u.stunned > t || u.swing.is_some() {
                    continue;
                }
                if let Some(target) = aggro {
                    if k.scuttle() {
                        let pos = u.pos;
                        let v = self.s.units[target].pos;
                        let away = (pos - v).unit();
                        let dest = pos + away * 350.;
                        let goal = center.towards(dest, 850.);
                        if due(t, 500) || self.s.units[id].order == Order::Idle {
                            self.s.units[id].order = Order::Move(goal)
                        }
                        if let Order::Move(p) = self.s.units[id].order {
                            self.walk(id, p)
                        }
                    } else {
                        u.order = Order::Attack(target);
                        let u = &self.s.units[id];
                        if k == Baron
                            && u.pos.distance(self.s.units[target].pos)
                                > u.range + u.radius + self.s.units[target].radius
                        {
                            self.s.battle.as_mut().unwrap().jungle.camps[i].patience = 0;
                            continue;
                        }
                        self.pursue(id, target)
                    }
                }
            }
            if arrived && hard {
                let camp = &mut self.s.battle.as_mut().unwrap().jungle.camps[i];
                let full = camp
                    .members
                    .iter()
                    .all(|m| self.s.units[m.id].hp >= self.s.units[m.id].max_hp);
                if full || recover {
                    camp.reset = None;
                    camp.patience = patience
                }
            }
        }
    }
    pub(crate) fn jungle_event(&mut self, e: &Applied, credit: Option<u8>) {
        if self.s.battle.is_none() {
            return;
        }
        let t = self.s.tick;
        if let Some(victim) = self.s.units[e.target].seat {
            let h = &mut self.s.heroes[victim as usize];
            h.buffs.combat_until = t + sec(5);
            h.buffs.eye_lock = t + at(self.rules.objectives.eye_lock);
            if e.lethal {
                let hero_killer = credit.or(h.last_player.filter(|&s| {
                    h.contributors[s as usize]
                        .is_some_and(|x| t - x <= ms(self.rules.general.kill_window_ms))
                }));
                let (red, blue) = (h.buffs.red, h.buffs.blue);
                h.buffs.red = 0;
                h.buffs.blue = 0;
                h.buffs.baron = 0;
                h.buffs.elder = 0;
                if let Some(killer) = hero_killer.filter(|&s| Team::of(s) != Team::of(victim)) {
                    let a = &mut self.s.heroes[killer as usize].buffs;
                    if red > t {
                        a.red = t + at(self.rules.jungle.crest_time)
                    }
                    if blue > t {
                        a.blue = t + at(self.rules.jungle.crest_time)
                    }
                }
                self.refresh_stats(victim as usize)
            }
        }
        let Some(seat) = credit else { return };
        let src = self.actor(seat);
        let team = Team::of(seat);
        let u = &self.s.units[e.target];
        if matches!(u.kind, Kind::Hero | Kind::Turret) || u.monster.is_some_and(|m| m.epic()) {
            self.s.heroes[seat as usize].buffs.combat_until = t + sec(5);
        }
        if e.lethal
            && let Some(kind) = u.pet
        {
            let r = &self.rules.objectives;
            let (gold, xp) = if kind == PetKind::Mercenary {
                (r.merc_gold, r.merc_xp)
            } else {
                (1., 0.)
            };
            self.grant(seat as usize, gold, xp);
            return;
        }
        if u.kind == Kind::Ward && e.lethal {
            let bounty = if u.stealth_at.is_some() {
                self.rules.jungle.ward_bounty
            } else {
                self.rules.items[&2055].ward_spec().bounty
            };
            self.grant(seat as usize, bounty, 0.);
            return;
        }
        let (Some(k), Some(site)) = (u.monster, u.site) else {
            return;
        };
        let j = &mut self.s.battle.as_mut().unwrap().jungle;
        let c = &mut j.camps[site as usize];
        let cfg = &self.rules.jungle;
        let d = &cfg.monsters[k as usize];
        c.last_hit = t;
        if let Some(start) = c.reset {
            if t < start + at(cfg.soft_time) && u.pos.distance(c.center) <= d.leash {
                c.reset = None;
                c.patience = at(cfg.assumptions.patience * 0.5);
                c.grace = t + at(cfg.reset_grace);
                c.aggro = Some(src);
            }
        } else {
            if c.aggro.is_some_and(|v| v != src) && !k.epic() {
                c.patience = c.patience.saturating_sub(at(cfg.assumptions.patience / 6.));
            }
            c.aggro = Some(src)
        }
        if !e.lethal {
            return;
        }
        let idx = c.level as usize - 1;
        let hero = &mut self.s.heroes[seat as usize];
        let b = &mut hero.buffs;
        let cs = d.cs + b.jungle_cs;
        hero.cs += cs.floor() as u32;
        b.jungle_cs = cs.fract();
        let side = team.side();
        match k {
            Blue => b.blue = t + at(cfg.crest_time),
            Red => b.red = t + at(cfg.crest_time),
            AncientKrug | Krug => j.splits.push((
                t + sec(1),
                site,
                u.pos,
                if k == AncientKrug { 4 } else { 2 },
            )),
            Grub => j.grubs[side] += 1,
            Herald => j.pets.dropped = Some((team, u.pos, t + at(self.rules.objectives.eye_drop))),
            FirstScuttle | Scuttle => j.shrines.push((team, c.center, t + sec(90))),
            _ => {}
        }
        if let Some(element) = k.element() {
            j.drakes[side][element] += 1
        }
        let mut gold = d.gold[idx];
        let mut xp = d.xp[idx];
        if hero.gear.jungle != 0 && !matches!(k, Pup | Chick | MiniKrug | Krug) {
            let reward = self.rules.jungle.reward();
            let progress = self.rules.jungle.progress_rule();
            xp += reward.xp
                + if hero.gear.treats == 0 {
                    reward.first_xp
                } else {
                    0.
                };
            hero.gear.treats = hero.gear.treats.saturating_add(1).min(progress.evolve);
            hero.gear.meal = t + ms(reward.delay_ms);
            if hero.gear.bonus_treats > 0 {
                gold += progress.bonus_gold;
                hero.gear.bonus_treats =
                    hero.gear
                        .bonus_treats
                        .saturating_sub(if hero.gear.treats == progress.evolve {
                            progress.final_cost
                        } else {
                            1
                        })
            }
            if hero.gear.treats == progress.evolve {
                if let Some(slot) = hero.items.iter_mut().find(|v| **v == hero.gear.jungle) {
                    *slot = 0
                }
                if hero.gear.jungle == 1101 {
                    hero.gear.embers = self.rules.items[&1101]
                        .effect(Trigger::OnRegenPulse)
                        .recharge()
                        .1;
                }
            }
        }
        if k.epic() {
            j.objective_kills += 1;
            for stream in &mut self.s.events {
                stream.push(Event {
                    death: None,
                    id: 0,
                    tick: t,
                    kind: EventKind::Objective,
                    source: None,
                    target: None,
                    seq: None,
                    value: (side * 100 + k as usize) as f64,
                })
            }
            for i in 0..SEATS {
                if Team::of(i as u8) != team {
                    continue;
                }
                let h = &mut self.s.heroes[i];
                if self.s.units[h.id].alive() {
                    if k == Baron {
                        h.buffs.baron = t + at(self.rules.jungle.baron_time);
                        h.buffs.baron_level =
                            (elapsed_ms(t) / 120_000).saturating_sub(10).min(10) as usize;
                    }
                    if k == Elder {
                        h.buffs.elder = t + sec(150)
                    }
                }
                if matches!(k, Baron | Elder) {
                    self.grant(i, 150., 0.)
                }
                self.refresh_stats(i)
            }
        }
        self.grant(
            seat as usize,
            if matches!(k, Baron | Elder) {
                100.
            } else {
                gold
            },
            xp,
        );
    }
}
