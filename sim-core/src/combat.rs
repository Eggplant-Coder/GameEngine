use crate::{state::*, *};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum DamageType {
    Physical,
    Magic,
    True,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum AttackTag {
    Basic,
    Flurry,
    Volley,
    Spell,
    Periodic,
    Summoner,
    Proc,
    Companion,
    Obelisk,
    Echo,
    Repeat,
    Handle,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Impact {
    pub skill: Option<crate::spellbook::SpellKey>,
    pub critical: bool,
    pub owner: EntityId,
    pub target: EntityId,
    pub damage: f64,
    pub at: u32,
    pub damage_type: DamageType,
    pub tag: AttackTag,
    pub stun: u32,
    pub silence: u32,
    pub shred: Option<(f64, u32)>,
}
impl Impact {
    pub fn spell(owner: EntityId, target: EntityId, damage: f64, damage_type: DamageType) -> Self {
        Self {
            owner,
            target,
            damage,
            damage_type,
            skill: None,
            critical: false,
            at: 0,
            tag: AttackTag::Spell,
            stun: 0,
            silence: 0,
            shred: None,
        }
    }
    pub fn basic(owner: EntityId, target: EntityId, damage: f64) -> Self {
        Self {
            tag: AttackTag::Basic,
            ..Self::spell(owner, target, damage, DamageType::Physical)
        }
    }
}
/// First contact on a relative segment. Use the more stable quadratic root near grazing angles.
pub fn contact(start: Point, end: Point, radius: f64) -> Option<f64> {
    let d = end - start;
    let a = d.len2();
    let c = start.len2() - radius * radius;
    if c <= 0. {
        return Some(0.);
    }
    if a < 1e-14 {
        return None;
    }
    let b = start.dot(d);
    let det = b * b - a * c;
    if b >= 0. || det < 0. {
        return None;
    }
    let x = c / (-b + det.sqrt());
    (x <= 1.).then_some(x)
}
impl World {
    pub(crate) fn progress(&mut self) -> Result<(), Reject> {
        let mut hits = std::mem::take(&mut self.s.magic.immediate);
        self.movement();
        self.displacements();
        self.move_skills(&mut hits);
        self.march();
        self.camp_actions();
        self.move_summons(&mut hits);
        self.pulses(&mut hits);
        self.separate();
        self.rebuild_index();
        self.turrets();
        self.objective_clocks(&mut hits);
        self.release_smites(&mut hits);
        self.gear_timers(&mut hits);
        self.advance_shots(&mut hits);
        self.release_basic(&mut hits);
        self.release_spells(&mut hits);
        self.spell_areas(&mut hits);
        self.skill_clocks(&mut hits);
        self.hero_timers(&mut hits);
        self.settle(hits)?;
        let mut reactions = Vec::new();
        self.pulses(&mut reactions);
        self.settle(reactions)
    }
    fn release_basic(&mut self, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        let mut launches = Vec::new();
        for (id, u) in self.s.units.iter() {
            let Some(s) = u.swing else { continue };
            let valid = self.s.units.get(s.target).is_some_and(|v| {
                v.alive()
                    && u.alive()
                    && self.exposed(v)
                    && (u.team == Team::Neutral || self.visible(u.team, v))
                    && u.stunned <= t
            });
            if !valid || s.finish <= t {
                launches.push((id, s.target, valid))
            }
        }
        launches.sort_unstable_by_key(|v| self.s.units[v.0].serial);
        for (id, target, valid) in launches {
            if valid {
                self.expose_attack(id, target)
            }
            let critical = valid
                && !self.s.units[target].kind.structure()
                && self.s.units[target].kind != Kind::Ward
                && self.roll_critical(id);
            let u = &mut self.s.units[id];
            u.swing = None;
            if !valid {
                u.attacks_at = t;
                continue;
            }
            let mut damage = u.ad;
            let mut silence = 0;
            let mut flurry = 1;
            if let Some(i) = u.seat {
                let h = &mut self.s.heroes[i as usize];
                if h.champion == Champion::Ashe && h.rank[0] > 0 {
                    let q = self.rules.spell(h.champion, Slot::Q).unwrap();
                    if h.q_until > t {
                        flurry = q.stat("arrows", 1) as u32;
                        damage *= q.stat("ad", h.rank[0]) / flurry as f64
                    } else {
                        h.focus = (h.focus + 1).min(q.stat("stacks", 1) as u8);
                        h.focus_until = t + at(q.stat("focus_duration", 1));
                    }
                }
                if h.champion == Champion::Garen && h.q_until > t {
                    let q = self.rules.spell(h.champion, Slot::Q).unwrap();
                    h.q_until = 0;
                    damage += q.stat("base", h.rank[0]) + q.stat("ad", h.rank[0]) * u.ad;
                    silence = at(q.stat("silence", h.rank[0]));
                }
            }
            if u.missile > 0. {
                let template = Shot {
                    owner: id,
                    team: u.team,
                    pos: u.pos,
                    dir: Point::ZERO,
                    speed: u.missile,
                    radius: 0.,
                    damage,
                    left: 0.,
                    kind: Payload::Volley { cast: 0 },
                };
                let life = self.s.units[target].life;
                for k in 0..flurry {
                    let kind = if flurry == 1 {
                        Payload::Basic {
                            target,
                            life,
                            critical,
                        }
                    } else {
                        Payload::Flurry {
                            target,
                            life,
                            first: k == 0,
                            critical,
                        }
                    };
                    let p = Shot {
                        kind,
                        ..template.clone()
                    };
                    if k == 0 {
                        self.s.shots.push(p)
                    } else {
                        // Explicit approximation: four simulation ticks between Q arrows.
                        self.s.delayed.push((t + 4 * k, p))
                    }
                }
            } else {
                let mut h = Impact::basic(id, target, damage);
                h.silence = silence;
                h.critical = critical;
                self.enhanced_basic(&mut h, hits);
                hits.push(h)
            }
        }
        self.s.delayed.retain(|(when, p)| {
            if *when > t {
                return true;
            }
            self.s.shots.push(p.clone());
            false
        });
    }
    fn advance_shots(&mut self, hits: &mut Vec<Impact>) {
        let mut shots = std::mem::take(&mut self.s.shots);
        let mut seen = std::mem::take(&mut self.s.hits);
        let t = self.s.tick;
        shots.retain_mut(|p| {
            let units = &self.s.units;
            let step = p.speed * DT;
            match p.kind {
                Payload::Spell(id) => {
                    let active = self.move_spell(p, id, hits);
                    if !active {
                        self.s.magic.flights.remove(id);
                    }
                    active
                }
                Payload::Basic {
                    target,
                    life,
                    critical,
                }
                | Payload::Flurry {
                    target,
                    life,
                    critical,
                    ..
                } => {
                    if units
                        .get(p.owner)
                        .is_some_and(|a| a.kind == Kind::Turret && !a.alive())
                    {
                        return false;
                    }
                    let Some(v) = units
                        .get(target)
                        .filter(|q| q.alive() && q.life == life && q.untargetable <= t)
                    else {
                        return false;
                    };
                    let d = p.pos.distance(v.pos);
                    if d <= step + 1e-9 {
                        let mut h = Impact::basic(p.owner, target, p.damage);
                        h.critical = critical;
                        h.at = (d / step * 1e6).round() as u32;
                        if matches!(p.kind, Payload::Flurry { first: false, .. }) {
                            h.tag = AttackTag::Flurry
                        }
                        hits.push(h);
                        false
                    } else {
                        p.pos = p.pos.towards(v.pos, step);
                        true
                    }
                }
                Payload::Hawk { mut trail } => {
                    let e = self.rules.spell(Champion::Ashe, Slot::E).unwrap();
                    let distance = p.left.min(step);
                    let spacing = e.stat("trail_step", 1);
                    let mut reveal = |center, duration| {
                        self.s.zones.push(Zone {
                            center,
                            owner: p.owner,
                            kind: ZoneKind::Sight,
                            until: t + at(duration),
                            radius: e.stat("radius", 1),
                        })
                    };
                    while trail <= distance {
                        reveal(p.pos + p.dir * trail, e.stat("trail_duration", 1));
                        trail += spacing
                    }
                    p.kind = Payload::Hawk {
                        trail: trail - distance,
                    };
                    p.pos = p.pos + p.dir * distance;
                    p.left -= distance;
                    if p.left <= 0. {
                        reveal(p.pos, e.stat("duration", 1));
                        return false;
                    }
                    true
                }
                Payload::Crystal { traveled } => {
                    let r = self.rules.spell(Champion::Ashe, Slot::R).unwrap();
                    let v = |k| r.stat(k, 1);
                    let next = (p.speed + v("acceleration") * DT).min(v("max_speed"));
                    let dist = (p.speed + next) * 0.5 * DT;
                    let end = p.pos + p.dir * dist;
                    p.speed = next;
                    let mut closest = None;
                    for h in &self.s.heroes {
                        let u = &units[h.id];
                        if u.team == p.team || !u.alive() || u.untargetable > t {
                            continue;
                        }
                        if let Some(frac) =
                            contact(p.pos - u.previous, end - u.pos, p.radius + u.radius)
                        {
                            let key = (frac, h.id);
                            if closest.is_none_or(|prev| key < prev) {
                                closest = Some(key)
                            }
                        }
                    }
                    if let Some((frac, id)) = closest {
                        let distance = traveled + frac * dist;
                        let center = units[id].pos;
                        let stun =
                            at((v("stun_per_unit") * distance).clamp(v("stun_min"), v("stun_max")));
                        self.s.zones.push(Zone {
                            center,
                            radius: v("sight"),
                            owner: p.owner,
                            kind: ZoneKind::Sight,
                            until: t + at(v("sight_duration")),
                        });
                        for (b, u) in units.iter() {
                            if !u.alive()
                                || u.team == p.team
                                || u.kind.structure()
                                || u.kind == Kind::Ward
                                || u.untargetable > t
                            {
                                continue;
                            }
                            if u.pos.distance(center) > v("radius") {
                                continue;
                            }
                            let mut h = Impact::spell(p.owner, b, p.damage, DamageType::Magic);
                            if b == id {
                                h.stun = stun
                            }
                            h.at = (frac * 1e6).round() as u32;
                            hits.push(h);
                        }
                        return false;
                    }
                    p.kind = Payload::Crystal {
                        traveled: traveled + dist,
                    };
                    p.pos = end;
                    p.left -= dist;
                    p.left > 0. && p.pos.valid()
                }
                Payload::Volley { cast } => {
                    let end = p.pos + p.dir * step.min(p.left);
                    let mut first: Option<(f64, u64, EntityId)> = None;
                    self.grid
                        .query(Bounds::sweep(p.pos, end, p.radius), &mut self.candidates);
                    for &id in &self.candidates {
                        let u = &units[id];
                        if u.team == p.team
                            || !u.alive()
                            || u.kind.structure()
                            || u.kind == Kind::Ward
                            || u.untargetable > t
                        {
                            continue;
                        }
                        if let Some(frac) =
                            contact(p.pos - u.previous, end - u.pos, p.radius + u.radius)
                        {
                            let k = (frac, u.serial, id);
                            if first.is_none_or(|v| k < v) {
                                first = Some(k)
                            }
                        }
                    }
                    if let Some((frac, _, id)) = first {
                        if !seen.contains(&(cast, id)) {
                            seen.push((cast, id));
                            let mut h = Impact::spell(p.owner, id, p.damage, DamageType::Physical);
                            h.at = (frac * 1e6).round() as u32;
                            h.tag = AttackTag::Volley;
                            hits.push(h)
                        }
                        return false;
                    }
                    p.pos = end;
                    p.left -= step;
                    p.left > 1e-9
                }
            }
        });
        for p in self.s.shots.iter() {
            shots.push(p)
        }
        self.s.shots = shots;
        self.s.hits = seen;
        self.s.hits.retain(|&(cast, _)| {
            self.s
                .shots
                .iter()
                .any(|p| matches!(p.kind,Payload::Volley{cast:c} if c==cast))
        });
    }
}
