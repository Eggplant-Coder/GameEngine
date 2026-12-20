//! Neutral-objective summons. The owner survives the summon and receives
//! combat credit via Proposal::credit, not by reassigning the entity type.
use crate::{
    combat::{DamageType, Impact},
    state::*,
    *,
};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum PetKind {
    Mercenary,
    Voidmite,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Pending {
    owner: EntityId,
    kind: PetKind,
    at: u32,
    point: Point,
    level: u8,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Pet {
    id: EntityId,
    kind: PetKind,
    born: u32,
    leap: Option<(EntityId, u32)>,
    charges: u8,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Pets {
    pub dropped: Option<(Team, Point, u32)>,
    pending: Vec<Pending>,
    active: Vec<Pet>,
}
impl Pets {
    pub fn valid(&self, units: &Pool<Unit>) -> bool {
        self.pending
            .iter()
            .all(|v| units.get(v.owner).is_some() && (1..=18).contains(&v.level))
            && self.active.iter().all(|m| {
                units.get(m.id).is_some_and(|u| u.kind == Kind::Summon)
                    && m.leap
                        .is_none_or(|(id, _)| units.get(id).is_some_and(|v| v.kind.structure()))
            })
    }
}
impl World {
    pub(crate) fn spawn_mite(&mut self, owner: EntityId, target: EntityId) {
        let point = self.s.units[owner]
            .pos
            .towards(self.s.units[target].pos, 75.);
        self.s
            .battle
            .as_mut()
            .unwrap()
            .jungle
            .pets
            .pending
            .push(Pending {
                owner,
                kind: PetKind::Voidmite,
                at: self.s.tick + at(self.rules.objectives.estimates.mite_delay),
                point,
                level: 1,
            })
    }
    pub(crate) fn call_herald(&mut self, i: usize, p: Point) -> Result<(), Reject> {
        let level = self.average_level().round().max(9.) as u8;
        let cfg = &self.rules.objectives;
        let h = &mut self.s.heroes[i];
        let id = h.id;
        let Some(b) = &mut self.s.battle else {
            return Err(Reject::Unavailable);
        };
        let t = self.s.tick;
        if h.buffs.eye == 0 {
            return Err(Reject::Unavailable);
        }
        if t < h.buffs.eye && h.buffs.eye_lock > t {
            return Err(Reject::Cooldown);
        }
        let origin = self.s.units[id].pos;
        let point = origin + (p - origin).unit() * cfg.eye_range;
        h.buffs.eye = 0;
        h.recall_until = 0;
        let u = &mut self.s.units[id];
        u.order = Order::Idle;
        self.s
            .effects
            .apply(id, u, id, t, Status::Root, t + at(cfg.eye_cast), 0.);
        b.jungle.pets.pending.push(Pending {
            owner: id,
            kind: PetKind::Mercenary,
            point,
            at: t + at(cfg.eye_cast + cfg.eye_delay),
            level,
        });
        self.emit(EventKind::Herald, id, None, 0.);
        Ok(())
    }
    pub(crate) fn pet_upkeep(&mut self) -> bool {
        let t = self.s.tick;
        for i in 0..SEATS {
            let eye = self.s.heroes[i].buffs.eye;
            if eye != 0 && t >= eye {
                let _ = self.call_herald(i, Point::ZERO);
            }
        }
        let cfg = &self.rules.objectives;
        let s = &mut self.s;
        let pets = &mut s.battle.as_mut().unwrap().jungle.pets;
        if let Some((team, p, until)) = pets.dropped {
            if t >= until {
                pets.dropped = None
            } else if let Some(h) = s.heroes.iter_mut().find(|h| {
                let u = &s.units[h.id];
                u.team == team && u.alive() && u.pos.distance(p) <= cfg.estimates.herald_pickup
            }) {
                h.buffs.eye = t + at(cfg.eye_time);
                pets.dropped = None
            }
        }
        let mut changed = false;
        pets.active.retain(|p| {
            if !s.units[p.id].alive() {
                s.units.remove(p.id);
                changed = true;
                false
            } else {
                true
            }
        });
        let mut i = 0;
        while i < pets.pending.len() {
            let plan = pets.pending[i];
            if plan.at > t {
                i += 1;
                continue;
            }
            pets.pending.remove(i);
            s.serial += 1;
            let team = s.units[plan.owner].team;
            let mut u = Unit::blank(Kind::Summon, team, plan.point, s.serial);
            u.owner = Some(plan.owner);
            match plan.kind {
                PetKind::Voidmite => {
                    let d = &self.rules.lane.minions[0];
                    u.hp = d.hp;
                    u.ad = d.ad;
                    u.attack_speed = d.attack_speed * cfg.mite_as;
                    u.ms = self.rules.lane.speed * cfg.mite_speed;
                    u.radius = cfg.mite_radius;
                    u.range = cfg.mite_range;
                    u.windup = cfg.estimates.mite_windup;
                }
                PetKind::Mercenary => {
                    let k = plan.level as usize - 1;
                    u.hp = cfg.merc_hp[k];
                    u.ad = cfg.merc_ad[k];
                    u.armor = cfg.merc_armor[k];
                    u.mr = cfg.merc_mr[k];
                    u.ms = cfg.merc_speed;
                    u.range = cfg.merc_range;
                    u.radius = cfg.merc_radius;
                    u.attack_speed = cfg.merc_as;
                    u.windup = cfg.estimates.merc_windup;
                    u.sight = cfg.estimates.merc_sight;
                }
            }
            u.max_hp = u.hp;
            u.path_radius = u.radius;
            u.pos = rift().reachable(u.pos, u.path_radius, team);
            u.previous = u.pos;
            u.pet = Some(plan.kind);
            pets.active.push(Pet {
                id: s.units.insert(u),
                kind: plan.kind,
                born: t,
                leap: None,
                charges: 0,
            });
            changed = true
        }
        changed
    }
    pub(crate) fn move_summons(&mut self, hits: &mut Vec<Impact>) {
        let Some(b) = &self.s.battle else { return };
        let count = b.jungle.pets.active.len();
        let t = self.s.tick;
        for i in 0..count {
            let b = self.s.battle.as_ref().unwrap();
            let pet = b.jungle.pets.active[i];
            let id = pet.id;
            let u = &self.s.units[id];
            if !u.alive() || u.stunned > t || u.swing.is_some() {
                continue;
            }
            let pos = u.pos;
            let team = u.team;
            let cfg = &self.rules.objectives;
            if let Some((target, when)) = pet.leap {
                if t < when {
                    continue;
                }
                let v = &self.s.units[target];
                if v.alive() && self.exposed(v) {
                    let goal = v.pos.towards(pos, v.radius + u.range);
                    if rift().clear(pos, goal, u.path_radius, team) {
                        let amount = cfg.merc_charge * (2. / 3.0f64).powi(i32::from(pet.charges));
                        hits.push(Impact::spell(id, target, amount, DamageType::True));
                        let u = &mut self.s.units[id];
                        u.hp *= 1. - cfg.merc_cost;
                        u.pos = goal;
                        u.path = Default::default();
                        self.s.battle.as_mut().unwrap().jungle.pets.active[i].charges += 1
                    }
                }
                self.s.battle.as_mut().unwrap().jungle.pets.active[i].leap = None;
                continue;
            }
            let closest = b
                .forts
                .iter()
                .filter_map(|f| {
                    let v = &self.s.units[f.id];
                    if v.team == team || !v.alive() || !self.exposed(v) {
                        return None;
                    }
                    Some((pos.distance(v.pos), f.id, v.radius))
                })
                .min_by(|a, b| a.partial_cmp(b).unwrap());
            let Some((distance, target, r)) = closest else {
                continue;
            };
            if pet.kind == PetKind::Mercenary {
                if distance < cfg.estimates.merc_charge_range && distance > u.range + u.radius + r {
                    self.s.battle.as_mut().unwrap().jungle.pets.active[i].leap =
                        Some((target, t + at(cfg.merc_windup)));
                    continue;
                }
                let nearby = b
                    .march
                    .iter()
                    .filter_map(|m| {
                        let v = &self.s.units[m.id];
                        let d = v.pos.distance(pos);
                        (v.team != team
                            && v.alive()
                            && d < distance.min(500.)
                            && self.visible(team, v))
                        .then_some((d, m.id))
                    })
                    .min_by(|a, b| a.partial_cmp(b).unwrap());
                if let Some((_, minion)) = nearby {
                    self.s.units[id].order = Order::Attack(minion);
                    self.pursue(id, minion);
                    continue;
                }
            } else if t > pet.born
                && (t - pet.born).is_multiple_of(5 * HZ)
                && self.s.units[target].lane.is_some()
            {
                let v = &mut self.s.units[id];
                v.hp = (v.hp - 100.).max(0.);
                if !v.alive() {
                    continue;
                }
            }
            self.s.units[id].order = Order::Attack(target);
            if self.visible(team, &self.s.units[target]) {
                self.pursue(id, target)
            } else {
                let goal = self.s.units[target].pos.towards(pos, r + 90.);
                self.walk(id, goal)
            }
        }
    }
    pub(crate) fn baron_aura(&mut self) {
        let Some(b) = &self.s.battle else { return };
        let cfg = &self.rules.objectives;
        let t = self.s.tick;
        if !t.is_multiple_of(6) {
            return;
        }
        let mut grant = [false; SEATS];
        let mut live = false;
        for (i, h) in self.s.heroes.iter().enumerate() {
            if h.buffs.baron <= t {
                continue;
            }
            live = true;
            let p = &self.s.units[h.id];
            grant[i] = b.march.iter().any(|m| {
                let u = &self.s.units[m.id];
                u.team == p.team
                    && !u.empowered
                    && u.alive()
                    && u.pos.distance(p.pos) <= cfg.baron_trigger
            })
        }
        for m in &b.march {
            let u = &self.s.units[m.id];
            if !u.alive() || !u.empowered && !live {
                continue;
            }
            let active = self.s.heroes.iter().enumerate().any(|(i, h)| {
                if h.buffs.baron <= t || !grant[i] && !u.empowered {
                    return false;
                }
                let p = &self.s.units[h.id];
                p.team == u.team
                    && p.pos.distance(u.pos)
                        <= if u.empowered {
                            cfg.baron_limit
                        } else {
                            cfg.baron_grant
                        }
            });
            if u.empowered == active {
                continue;
            }
            let k = crate::lanes::index(u.kind);
            let base = &self.rules.lane.minions[k];
            let u = &mut self.s.units[m.id];
            u.empowered = active;
            u.range = base.range + if active { cfg.baron_ranges[k] } else { 0. };
            u.ad += if active {
                cfg.baron_bonus[k]
            } else {
                -cfg.baron_bonus[k]
            };
            u.attack_speed = base.attack_speed * if active { cfg.baron_attacks[k] } else { 1. };
            u.radius = base.radius * if active { cfg.baron_sizes[k] } else { 1. };
            let d = &self.rules.lane.assumptions;
            u.missile = if active {
                cfg.baron_speed[k]
            } else {
                match k {
                    1 => d.caster_missile,
                    2 => d.siege_missile,
                    _ => 0.,
                }
            };
        }
    }
}
