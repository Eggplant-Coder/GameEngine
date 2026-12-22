//! Typed, data-driven spell primitives. Launch attributes are frozen, while
//! geometry and target health are sampled at contact. A missile's hit list is
//! stored only for spell shots, never on ordinary attacks.
use crate::{
    combat::{AttackTag, DamageType, Impact},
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
    pub fn inputs(self) -> Inputs {
        Inputs {
            rank: self.key.rank,
            ad: self.ad,
            bonus_ad: self.bad,
            ap: self.ap,
            ..Default::default()
        }
    }
    pub fn power(self, r: &Rules) -> f64 {
        self.read(r).primary().amount().eval(self.inputs())
    }
    pub fn hit(self, r: &Rules, id: EntityId) -> Impact {
        self.hit_with(r, id, self.inputs())
    }
    pub fn hit_with(self, r: &Rules, id: EntityId, ctx: Inputs) -> Impact {
        let a = self.read(r);
        let def = a.primary();
        let school = match def.basic_effects[0] {
            BasicEffect::Shield { .. } => DamageType::True, // carries a grant, never dealt
            _ => def.damage_school().into(),
        };
        let mut h = Impact::spell(self.owner, id, def.amount().eval(ctx), school);
        h.skill = Some(self.key);
        if a.has(Modifier::OncePerCast) {
            h.window = Some(hit_history::Window::cast(self.cast));
        }
        h
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Flight {
    pub spell: Invocation,
    pub returning: bool,
    pub contacts: crate::hit_history::HitHistory,
    pub last: Option<EntityId>,
    pub homing: Option<(EntityId, u32)>,
    pub burst: bool,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Area {
    pub spell: Invocation,
    pub point: Point,
    pub start: u32,
    pub pulses: Option<PulseSchedule>,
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
    pub id: u64,
    pub start: u32,
    pub owner: EntityId,
    pub target: EntityId,
    pub life: u32,
    pub kind: MarkKind,
    pub until: u32,
    pub stacks: u8,
    pub amount: f64,
    pub pulses: Option<PulseSchedule>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Magic {
    pub flights: Pool<Flight>,
    pub areas: Vec<Area>,
    pub links: Vec<Link>,
    pub immediate: Vec<Impact>,
}
impl Default for Magic {
    fn default() -> Self {
        Self {
            flights: Pool::new(12),
            areas: vec![],
            links: vec![],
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
        let mut radius = if a.program.delivery == Delivery::Fan {
            inv.stat(&self.rules, "width") * 0.5
        } else {
            inv.value(&self.rules, "radius")
        };
        if a.area.is_some() {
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
            contacts: Default::default(),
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
    fn launch_fan(&mut self, inv: Invocation) {
        let v = |name| inv.stat(&self.rules, name);
        let angle = v("angle").to_radians();
        let n = v("count") as usize;
        let dir = inv.dir;
        let origin = inv.pos + dir * v("origin");
        let half_width = v("origin_width") / 2.;
        let damage = inv.power(&self.rules);
        for k in 0..n {
            let mid = k as f64 - (n - 1) as f64 / 2.;
            let a = angle * mid / (n - 1) as f64;
            let dir2 = dir * a.cos() + dir.perp() * a.sin();
            let offset = if n.is_multiple_of(2) {
                let j = mid.abs() - 0.5;
                mid.signum() * (10. + 15. * j.min(1.) + 12.5 * (j - 1.).max(0.)).min(half_width)
            } else {
                mid.signum() * (mid.abs() * 12.5).min(half_width)
            };

            let ray = Invocation {
                pos: origin + dir.perp() * offset,
                dir: dir2,
                ..inv
            };
            self.launch(ray, None, damage);
        }
    }
    pub(crate) fn program_release(&mut self, i: usize, c: CastState, hits: &mut Vec<Impact>) {
        let inv = self.invocation(i, c);
        let a = inv.read(&self.rules);
        let t = self.s.tick;
        let v = |k| inv.value(&self.rules, k);
        match a.program.delivery {
            Delivery::Fan => self.launch_fan(inv),
            Delivery::Projectile if a.area.is_some() => {
                // Travel to the ground point. Area damage is evaluated on detonation.
                self.launch(inv, None, 0.);
            }
            Delivery::Projectile | Delivery::Return => {
                let power = inv.power(&self.rules);
                if a.has(Modifier::FollowLast) {
                    self.s.heroes[i].runtime.lock = t + at(v("range") / v("speed"))
                }
                self.launch(inv, None, power);
            }
            Delivery::Barrier => {
                let Some(id) = c.target else { return };
                let u = &mut self.s.units[id];
                self.s.effects.apply(
                    id,
                    u,
                    inv.owner,
                    t,
                    Status::MagicShield,
                    t + a.primary().duration_at(inv.key.rank),
                    inv.power(&self.rules),
                );
            }
            Delivery::Instant | Delivery::Circle => {
                let p = inv.pos.towards(inv.point, v("range"));
                let start = t + at(v("delay"));
                let pulses = a.area.as_ref().map(|zone| {
                    PulseSchedule::from_ms(
                        start,
                        zone.first_pulse_ms,
                        zone.interval_ms,
                        zone.duration_ms,
                    )
                });
                let until = pulses.map_or_else(
                    || start + a.stat_rule(StatChange::Slow).duration_at(inv.key.rank),
                    |p| p.end(),
                );
                if a.has(Modifier::Vision) {
                    self.s.zones.push(Zone {
                        owner: inv.owner,
                        center: p,
                        until: start + a.effect(Trigger::OnRelease).duration_at(inv.key.rank),
                        radius: a.effect(Trigger::OnRelease).radius(),
                        kind: ZoneKind::Sight,
                    })
                }
                self.s.magic.areas.push(Area {
                    spell: inv,
                    point: p,
                    start,
                    pulses,
                    until,
                })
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
                h.runtime.empowered = Some((
                    inv,
                    t + a.effect(Trigger::OnNextAttack).duration_at(inv.key.rank),
                ));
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
    // Plan A: only the ground area owns its clock. Keep insertion order stable
    // and reuse the same allocation. No Entity or timer per potential victim.
    pub(crate) fn spell_areas(&mut self, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        let mut areas = std::mem::take(&mut self.s.magic.areas);
        let mut kept = 0;
        for i in 0..areas.len() {
            let mut area = areas[i];
            let mut keep = true;
            if area.start <= t {
                if let Some(clock) = &mut area.pulses {
                    // A zone that pulses on placement excludes the end boundary.
                    if t >= area.until {
                        continue;
                    }
                    if clock.pop(t).is_some() {
                        self.area_contacts(&area, &areas[..kept], Some(Trigger::OnAreaPulse), hits);
                    }
                } else if area.spell.read(&self.rules).has(Modifier::Recast) {
                    keep = t < area.until;
                    if !keep {
                        let sight = area.spell.stat(&self.rules, "sight");
                        self.s.zones.retain(|p| {
                            p.owner != area.spell.owner
                                || p.center != area.point
                                || p.radius != sight
                        });
                    }
                    self.area_contacts(&area, &[], (!keep).then_some(Trigger::OnAreaEnd), hits);
                } else {
                    // Delayed, single-hit circles (e.g. Solar Flare).
                    self.area_contacts(&area, &[], None, hits);
                    keep = false;
                }
            }
            if keep {
                areas[kept] = area;
                kept += 1;
            }
        }
        areas.truncate(kept);
        self.s.magic.areas = areas;
    }

    fn area_contacts(
        &mut self,
        zone: &Area,
        older: &[Area],
        event: Option<Trigger>,
        hits: &mut Vec<Impact>,
    ) {
        let t = self.s.tick;
        let inv = zone.spell;
        let a = inv.read(&self.rules);
        let v = |k| inv.value(&self.rules, k);
        let rad = a
            .area
            .as_ref()
            .map_or_else(|| v("radius"), |area| area.radius);
        let exclusive = a
            .area
            .as_ref()
            .is_some_and(|r| r.overlap == Overlap::OldestPerCaster);
        let slow = a
            .has(Modifier::Recast)
            .then(|| a.effect(Trigger::WhileInsideArea));
        let damage = event.map(|trigger| a.effect(trigger));
        self.grid
            .query(Bounds::disc(zone.point, rad), &mut self.candidates);
        for &id in &self.candidates {
            let u = &self.s.units[id];
            if !self.spell_candidate(u, inv.team, a.program.applies) {
                continue;
            }
            let dist = u.pos.distance(zone.point);
            let unit_radius = u.radius;
            if dist > rad + u.radius {
                continue;
            }
            // One active field per caster, spell and victim in the overlap.
            // Comparing coverage (not just this tick's hits) also covers staggered casts.
            if exclusive
                && older.iter().any(|prev| {
                    prev.start <= t
                        && t < prev.until
                        && prev.spell.owner == inv.owner
                        && prev.spell.key.champion == inv.key.champion
                        && prev.spell.key.slot == inv.key.slot
                        && prev.point.distance(u.pos) <= rad + u.radius
                })
            {
                continue;
            }
            if let Some(rule) = slow {
                let u = &mut self.s.units[id];
                if u.magic_until <= t || u.magic_shield <= 0. {
                    self.s.effects.slow(
                        id,
                        u,
                        inv.owner,
                        t,
                        rule.stat(inv.key.rank),
                        rule.duration_at(inv.key.rank),
                        SlowCurve::Constant,
                    );
                }
            }
            if let Some(rule) = damage {
                let u = &self.s.units[id];
                let amount = rule.damage(Inputs {
                    rank: inv.key.rank,
                    ad: inv.ad,
                    bonus_ad: inv.bad,
                    ap: inv.ap,
                    max_hp: u.max_hp,
                    missing_fraction: 1. - u.hp / u.max_hp,
                    monster: u.kind == Kind::Monster,
                    ..Default::default()
                });
                let school = rule.damage_school().into();
                let mut h = Impact::spell(inv.owner, id, amount, school);
                h.skill = Some(inv.key);
                h.window = Some(hit_history::Window::Area {
                    cast: inv.cast,
                    due: t,
                });
                hits.push(h);
            } else if a.area.is_none() {
                let mut h = inv.hit(&self.rules, id);
                if dist <= v("inner") + unit_radius {
                    h.stun = a.effect(Trigger::OnCenterHit).duration_at(inv.key.rank);
                }
                h.window.get_or_insert(hit_history::Window::Area {
                    cast: inv.cast,
                    due: t,
                });
                hits.push(h);
            }
        }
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
        let leg = hit_history::Window::Flight {
            projectile: id,
            returning,
        };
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
                h.window.get_or_insert(leg);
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
        if let Some(zone) = &a.area {
            p.pos = end;
            p.left -= dist;
            if p.left > 1e-8 {
                return true;
            }
            let until = if f.burst { t } else { t + ms(zone.duration_ms) };
            self.s.magic.areas.push(Area {
                spell: inv,
                point: end,
                start: t,
                until,
                pulses: None,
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
        if a.has(Modifier::SightTrail) && due(t, 100) {
            self.s.zones.push(Zone {
                center: end,
                until: t + a.effect(Trigger::OnTrail).duration_at(inv.key.rank),
                radius: a.effect(Trigger::OnTrail).radius(),
                owner: inv.owner,
                kind: ZoneKind::Sight,
            })
        }
        self.grid
            .query(Bounds::sweep(p.pos, end, p.radius), &mut self.candidates);
        let fan = a.program.delivery == Delivery::Fan;
        let mut nearest = None;
        let mut contacts = Vec::new();
        for &target in &self.candidates {
            let u = &self.s.units[target];
            if !self.spell_candidate(u, p.team, a.program.applies) {
                continue;
            }
            if a.has(Modifier::Shield) && target == inv.owner && returning && p.left > dist {
                continue;
            }
            if let Some(at) = contact(p.pos - u.previous, end - u.pos, p.radius + u.radius) {
                let candidate = (at, u.serial, target);
                if fan {
                    // No allocation or sorting for single-contact fan missiles.
                    if nearest.is_none_or(|best| candidate < best) {
                        nearest = Some(candidate);
                    }
                } else {
                    contacts.push(candidate)
                }
            }
        }
        contacts.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let f = &mut self.s.magic.flights[id];
        for (time, _, target) in nearest.into_iter().chain(contacts) {
            // A fan missile stops at its first body even if a sibling already
            // hit it. Piercing shots remember contacts for this leg only.
            if !fan && !f.contacts.claim(target, self.s.units[target].life) {
                continue;
            }
            let u = &mut self.s.units[target];
            if a.has(Modifier::Shield) {
                let mut grant = inv.hit(&self.rules, target);
                grant.window = Some(leg);
                grant.tag = AttackTag::Shield;
                grant.shield_ticks = a.effect(Trigger::OnShieldPass).duration_at(inv.key.rank);
                grant.damage = p.damage;
                grant.at = (time * 1e6).round() as u32;
                hits.push(grant);
                continue;
            }
            if u.kind == Kind::Hero {
                f.last = Some(target)
            }
            let mut h = inv.hit(&self.rules, target);
            h.window.get_or_insert(leg);
            if fan {
                h.tag = AttackTag::Volley;
                h.damage = p.damage;
            }
            if returning && a.program.delivery == Delivery::Return {
                h.damage_type = a.effect(Trigger::OnReturnHit).damage_school().into()
            }
            if a.effects.iter().any(|e| e.trigger == Trigger::OnMinorHit)
                && (u.kind.minion() || u.monster.is_some_and(|k| !k.epic()))
            {
                let minor = a.effect(Trigger::OnMinorHit);
                h.damage = minor.damage(inv.inputs());
                h.damage_type = minor.damage_school().into();
            }
            if a.has(Modifier::Flux) {
                h.damage = 0.
            }
            h.at = (time * 1e6).round() as u32;
            hits.push(h);
            if fan
                || a.value("contacts", 1)
                    .is_some_and(|n| f.contacts.count() >= n as usize)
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
            f.contacts.next_pass();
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
