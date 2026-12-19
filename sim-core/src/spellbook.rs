//! Typed, data-driven spell primitives. Launch attributes are frozen, while
//! geometry and target health are sampled at contact. A missile's hit list is
//! stored only for spell shots, never on ordinary attacks.
use crate::{
    combat::{DamageType, Impact},
    state::*,
    *,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct SpellKey {
    pub champion: Champion,
    pub slot: Slot,
    pub rank: u8,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Invocation {
    pub key: SpellKey,
    pub cast: u64,
    pub owner: EntityId,
    pub team: Team,
    pub pos: Point,
    pub point: Point,
    pub dir: Point,
    pub ad: f64,
    pub bad: f64,
    pub ap: f64,
}
impl Invocation {
    pub fn read(self, r: &Rules) -> &Ability {
        r.spell(self.key.champion, self.key.slot).unwrap()
    }
    pub fn stat(self, r: &Rules, k: &str) -> f64 {
        self.read(r).stat(k, self.key.rank)
    }
    pub fn value(self, r: &Rules, k: &str) -> f64 {
        self.read(r).value(k, self.key.rank).unwrap_or_default()
    }
    pub fn power(self, r: &Rules) -> f64 {
        self.value(r, "base")
            + self.value(r, "ad") * self.ad
            + self.value(r, "bad") * self.bad
            + self.value(r, "ap") * self.ap
    }
    pub fn hit(self, r: &Rules, id: EntityId) -> Impact {
        let a = self.read(r);
        let school = match a.program.school {
            School::Magic => DamageType::Magic,
            School::Physical => DamageType::Physical,
            School::None => DamageType::True,
        };
        let mut h = Impact::spell(self.owner, id, self.power(r), school);
        h.skill = Some(self.key);
        h
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Flight {
    pub spell: Invocation,
    pub returning: bool,
    pub seen: Vec<EntityId>,
    pub last: Option<EntityId>,
    pub homing: Option<(EntityId, u32)>,
    pub burst: bool,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Area {
    pub spell: Invocation,
    pub point: Point,
    pub start: u32,
    pub next: u32,
    pub until: u32,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Link {
    pub owner: EntityId,
    pub victim: EntityId,
    pub life: u32,
    pub until: u32,
    pub spell: Invocation,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) enum MarkKind {
    Illumination,
    Sunlight,
    Flux,
    Bleed,
    Dent,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Mark {
    pub owner: EntityId,
    pub target: EntityId,
    pub life: u32,
    pub kind: MarkKind,
    pub until: u32,
    pub stacks: u8,
    pub amount: f64,
    pub next: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Magic {
    pub flights: Pool<Flight>,
    pub areas: Vec<Area>,
    pub links: Vec<Link>,
    pub marks: Vec<Mark>,
    pub immediate: Vec<Impact>,
}
impl Default for Magic {
    fn default() -> Self {
        Self {
            flights: Pool::new(12),
            areas: vec![],
            links: vec![],
            marks: vec![],
            immediate: vec![],
        }
    }
}
impl World {
    pub(crate) fn invocation(&self, i: usize, c: CastState) -> Invocation {
        let h = &self.s.heroes[i];
        let u = &self.s.units[h.id];
        Invocation {
            key: SpellKey {
                champion: h.champion,
                slot: c.slot,
                rank: c.rank,
            },
            cast: c.cast,
            owner: h.id,
            team: u.team,
            pos: u.pos,
            dir: (c.point - u.pos).unit(),
            point: c.point,
            ad: u.ad,
            bad: h.bonus_ad,
            ap: h.ap,
        }
    }
    pub(crate) fn spell_candidate(&self, v: &Unit, team: Team, filter: Applies) -> bool {
        if !v.alive() || v.untargetable > self.s.tick || v.kind == Kind::Ward {
            return false;
        }
        match filter {
            Applies::Allies => v.team == team && v.kind == Kind::Hero,
            Applies::Enemies => v.team != team && !v.kind.structure(),
            Applies::Major => {
                v.team != team
                    && (v.kind == Kind::Hero
                        || v.kind.structure() && self.exposed(v)
                        || v.monster.is_some_and(|k| k.epic()))
            }
        }
    }
    pub(crate) fn launch(&mut self, inv: Invocation, target: Option<EntityId>, damage: f64) {
        let a = inv.read(&self.rules);
        let speed = inv.stat(&self.rules, "speed");
        let mut left = inv.value(&self.rules, "range");
        let mut radius = inv.value(&self.rules, "radius");
        if a.program.delivery == Delivery::Zone {
            left = inv.point.distance(inv.pos).min(left);
            radius = 0.
        }
        let homing = target.map(|id| (id, self.s.units[id].life));
        if homing.is_some() {
            radius = 0.;
            left = HALF * 4.
        }
        let f = self.s.magic.flights.insert(Flight {
            spell: inv,
            seen: vec![],
            returning: false,
            homing,
            last: None,
            burst: false,
        });
        self.s.shots.push(Shot {
            owner: inv.owner,
            team: inv.team,
            pos: inv.pos,
            dir: inv.dir,
            speed,
            radius,
            damage,
            left,
            kind: Payload::Spell(f),
        })
    }
    pub(crate) fn program_release(&mut self, i: usize, c: CastState, hits: &mut Vec<Impact>) {
        let inv = self.invocation(i, c);
        let a = inv.read(&self.rules);
        let t = self.s.tick;
        let v = |k| inv.value(&self.rules, k);
        match a.program.delivery {
            Delivery::Line | Delivery::Return => {
                let power = inv.power(&self.rules);
                if a.has(Modifier::FollowLast) {
                    self.s.heroes[i].runtime.lock = t + at(v("range") / v("speed"))
                }
                self.launch(inv, None, power);
            }
            Delivery::Barrier => {
                let Some(id) = c.target else { return };
                let u = &mut self.s.units[id];
                u.magic_shield = inv.power(&self.rules);
                u.magic_until = t + at(v("duration"));
            }
            Delivery::Zone | Delivery::Circle => {
                let p = inv.pos.towards(inv.point, v("range"));
                if a.has(Modifier::Recast) {
                    self.launch(inv, None, inv.power(&self.rules))
                } else {
                    let start = t + at(v("delay"));
                    let until = start + at(v("duration"));
                    if a.has(Modifier::Vision) {
                        self.s.zones.push(Zone {
                            owner: inv.owner,
                            center: p,
                            until: start + at(v("sight_linger")),
                            radius: v("sight"),
                            kind: ZoneKind::Sight,
                        })
                    }
                    self.s.magic.areas.push(Area {
                        spell: inv,
                        point: p,
                        start,
                        next: start,
                        until,
                    })
                }
            }
            Delivery::Ray => {
                let end = inv.pos + inv.dir * v("range");
                let radius = v("radius");
                for (id, u) in self.s.units.iter() {
                    if self.spell_candidate(u, inv.team, a.program.applies)
                        && contact(inv.pos - u.pos, end - u.pos, radius + u.radius).is_some()
                    {
                        hits.push(inv.hit(&self.rules, id))
                    }
                }
            }
            Delivery::Empower => {
                let h = &mut self.s.heroes[i];
                h.runtime.empowered = Some((inv, t + at(v("duration"))));
                let u = &mut self.s.units[h.id];
                u.attacks_at = t;
                u.swing = None;
            }
            Delivery::Blink => self.blink_bolt(inv),
            Delivery::Custom => self.custom_spell(i, c, inv, hits),
        }
    }
    pub(crate) fn can_burst(&self, id: EntityId) -> bool {
        self.s.magic.flights.iter().any(|(_, f)| {
            f.spell.owner == id && !f.burst && f.spell.read(&self.rules).has(Modifier::Recast)
        }) || self.s.magic.areas.iter().any(|f| {
            f.spell.owner == id
                && f.spell.read(&self.rules).has(Modifier::Recast)
                && f.until > self.s.tick
        })
    }
    pub(crate) fn detonate(&mut self, id: EntityId) -> bool {
        for (_, f) in self.s.magic.flights.iter_mut() {
            if f.spell.owner == id && !f.burst && f.spell.read(&self.rules).has(Modifier::Recast) {
                f.burst = true;
                return true;
            }
        }
        for f in &mut self.s.magic.areas {
            if f.spell.owner == id && f.spell.read(&self.rules).has(Modifier::Recast) {
                f.until = self.s.tick;
                return true;
            }
        }
        false
    }
    pub(crate) fn spell_areas(&mut self, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        let mut areas = std::mem::take(&mut self.s.magic.areas);
        areas.retain_mut(|z| {
            if t < z.next {
                return true;
            }
            let inv = z.spell;
            let a = inv.read(&self.rules);
            let v = |k| inv.value(&self.rules, k);
            let rad = v("radius");
            let pulse = a.has(Modifier::Pulse);
            let hold = a.has(Modifier::Recast);
            let detonate = !hold || z.until <= t;
            if hold && detonate {
                self.s.zones.retain(|p| {
                    p.owner != inv.owner || p.center != z.point || p.radius != v("sight")
                });
            }
            self.grid
                .query(Bounds::disc(z.point, rad), &mut self.candidates);
            for &id in &self.candidates {
                let u = &self.s.units[id];
                if !self.spell_candidate(u, inv.team, a.program.applies) {
                    continue;
                }
                let dist = u.pos.distance(z.point);
                if dist > rad + u.radius {
                    continue;
                }
                let mut h = inv.hit(&self.rules, id);
                if pulse {
                    h.damage *= 1. + v("missing") * (1. - u.hp / u.max_hp);
                    if u.kind == Kind::Monster {
                        h.damage *= v("monster")
                    }
                }
                if a.has(Modifier::CenterStun) && dist <= v("inner") + u.radius {
                    h.stun = at(v("stun"))
                }
                if hold {
                    let u = &mut self.s.units[id];
                    if u.magic_until <= t || u.magic_shield <= 0. {
                        u.apply_slow(t, v("slow"), at(v("linger")));
                    }
                }
                if detonate {
                    hits.push(h)
                }
            }
            if pulse {
                z.next += at(v("period"));
                return z.next < z.until;
            }
            hold && !detonate
        });
        self.s.magic.areas = areas;
    }
    pub(crate) fn move_spell(
        &mut self,
        p: &mut Shot,
        id: EntityId,
        hits: &mut Vec<Impact>,
    ) -> bool {
        let f = &self.s.magic.flights[id];
        let inv = f.spell;
        let a = inv.read(&self.rules);
        let t = self.s.tick;
        let returning = f.returning;
        let v = |k| inv.value(&self.rules, k);
        if let Some((target, life)) = f.homing {
            let Some(u) = self
                .s
                .units
                .get(target)
                .filter(|u| u.alive() && u.untargetable <= t && life == u.life)
            else {
                return false;
            };
            p.dir = (u.pos - p.pos).unit();
            p.left -= p.speed * DT;
            let d = u.pos.distance(p.pos);
            if d <= p.speed * DT {
                let mut h = inv.hit(&self.rules, target);
                h.damage = p.damage;
                h.at = (d / (p.speed * DT) * 1e6).round() as u32;
                hits.push(h);
                return false;
            }
            p.pos = p.pos + p.dir * (p.speed * DT);
            return p.left > 0.;
        }
        if returning {
            let owner = &self.s.units[p.owner];
            if !owner.alive() {
                return false;
            }
            if let Some(max) = a.value("return_max", 1) {
                p.speed = (p.speed + v("return_accel_estimate") * DT).min(max)
            }
            p.dir = (owner.pos - p.pos).unit();
            p.left = (owner.pos - p.pos).len();
        }
        let dist = (p.speed * DT).min(p.left);
        let end = p.pos + p.dir * dist;
        if a.program.delivery == Delivery::Zone {
            p.pos = end;
            p.left -= dist;
            if p.left > 1e-8 {
                return true;
            }
            let until = if f.burst { t } else { t + at(v("duration")) };
            self.s.magic.areas.push(Area {
                spell: inv,
                point: end,
                start: t,
                until,
                next: t,
            });
            self.s.zones.push(Zone {
                center: end,
                until,
                radius: v("sight"),
                owner: inv.owner,
                kind: ZoneKind::Sight,
            });
            return false;
        }
        if a.has(Modifier::SightTrail) && t.is_multiple_of(6) {
            self.s.zones.push(Zone {
                center: end,
                until: t + at(v("sight_duration_estimate")),
                radius: v("sight_estimate"),
                owner: inv.owner,
                kind: ZoneKind::Sight,
            })
        }
        self.grid
            .query(Bounds::sweep(p.pos, end, p.radius), &mut self.candidates);
        let mut contacts = Vec::new();
        for &target in &self.candidates {
            let u = &self.s.units[target];
            if f.seen.contains(&target) || !self.spell_candidate(u, p.team, a.program.applies) {
                continue;
            }
            if a.has(Modifier::Shield) && target == inv.owner && returning && p.left > dist {
                continue;
            }
            if let Some(at) = contact(p.pos - u.previous, end - u.pos, p.radius + u.radius) {
                contacts.push((at, u.serial, target))
            }
        }
        contacts.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let f = &mut self.s.magic.flights[id];
        for (time, _, target) in contacts {
            let u = &mut self.s.units[target];
            f.seen.push(target);
            if a.has(Modifier::Shield) {
                u.shield += p.damage;
                u.shield_until = t + at(v("duration"));
                continue;
            }
            if u.kind == Kind::Hero {
                f.last = Some(target)
            }
            let mut h = inv.hit(&self.rules, target);
            if returning && a.has(Modifier::TrueReturn) {
                h.damage_type = DamageType::True
            }
            if a.has(Modifier::SmallDamage)
                && (u.kind.minion() || u.monster.is_some_and(|k| !k.epic()))
            {
                h.damage = v("small") + v("small_bad") * inv.bad + v("small_ap") * inv.ap;
            }
            if a.has(Modifier::Flux) {
                h.damage = 0.
            }
            h.at = (time * 1e6).round() as u32;
            hits.push(h);
            if let Some(n) = a.value("contacts", 1)
                && f.seen.len() >= n as usize
            {
                return false;
            }
        }
        p.pos = end;
        p.left -= dist;
        if p.left > 1e-8 {
            return p.pos.valid();
        }
        if !returning && a.program.delivery == Delivery::Return {
            f.seen.clear();
            f.returning = true;
            p.speed = a.value("return_min", 1).unwrap_or(p.speed);
            return true;
        }
        if a.has(Modifier::FollowLast)
            && let Some(target) = f.last
        {
            self.follow_blade(inv, target);
        }
        false
    }
}
impl Unit {
    pub(crate) fn apply_slow(&mut self, t: u32, amount: f64, ticks: u32) {
        if amount <= 0.
            || self.slow_immune > t
            || self.immune_until > t
            || self.monster.is_some_and(|m| m.epic())
        {
            return;
        }
        if self.slow_until <= t || self.slow <= amount {
            self.slow = amount;
            self.slow_decay = 0;
            self.slow_until = t + self.control(t, ticks)
        }
    }
}
