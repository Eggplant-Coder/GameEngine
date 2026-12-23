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
/// Carried by value across launch, hit, movement and area lifetimes.
pub(crate) struct CastContext {
    pub owner_life: u32,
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
pub(crate) type Invocation = CastContext;
impl CastContext {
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
        if a.once_per_cast() {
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
    pub last: Option<(EntityId, u32)>,
    pub arrive_at: Option<u32>,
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
    ring_locks: std::collections::BTreeMap<(EntityId, u8, EntityId, u32), u32>,
}
impl Default for Magic {
    fn default() -> Self {
        Self {
            flights: Pool::new(12),
            areas: vec![],
            links: vec![],
            immediate: vec![],
            ring_locks: Default::default(),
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
            owner_life: u.life,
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
        let mut speed = inv.value(&self.rules, "speed");
        let mut left = inv.value(&self.rules, "range");
        let mut radius = if a.mode(FlightMode::Fan) {
            inv.stat(&self.rules, "width") * 0.5
        } else {
            inv.value(&self.rules, "radius")
        };
        if a.area().is_some() {
            left = inv.point.distance(inv.pos).min(left);
            radius = 0.
        }
        let arrive_at = a.projectile().and_then(|p| p.travel_ms).map(|time| {
            speed = left * 1000. / time as f64;
            self.s.tick + ms(time)
        });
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
            arrive_at,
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
    pub(crate) fn release_actions(&mut self, i: usize, c: CastState, hits: &mut Vec<Impact>) {
        let inv = self.invocation(i, c);
        let a = inv.read(&self.rules);
        let t = self.s.tick;
        let v = |k| inv.value(&self.rules, k);
        let action = a.action(Trigger::OnRelease);
        match action {
            Some(BasicEffect::SendProjectile(p)) if p.mode == FlightMode::Fan => {
                self.launch_fan(inv)
            }
            Some(BasicEffect::SendProjectile(p)) if p.mode == FlightMode::Ground => {
                // Travel to the ground point. Area damage is evaluated on detonation.
                self.launch(inv, None, 0.);
            }
            Some(BasicEffect::SendProjectile(_)) => {
                let power = inv.power(&self.rules);
                if a.follows_last() {
                    self.s.heroes[i].runtime.lock = t + at(v("range") / v("speed"))
                }
                self.launch(inv, None, power);
            }
            None if a.target == Aim::Ally => {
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
            Some(BasicEffect::CreateArea(_) | BasicEffect::QueryArea { .. }) => {
                let p = inv.pos.towards(inv.point, v("range"));
                let start = match action {
                    Some(BasicEffect::QueryArea {
                        delay_ms,
                        delay_from,
                        ..
                    }) => {
                        let base = match delay_from {
                            DelayFrom::Release => t,
                            DelayFrom::CastStart => t.saturating_sub(at(a.cast)),
                        };
                        (base + ms(*delay_ms)).max(t)
                    }
                    _ => t,
                };
                if let Some(zone) = a.area()
                    && let Shape::Ring { delay_ms, .. } = zone.shape
                {
                    let start = t + ms(delay_ms);
                    self.s.magic.areas.push(Area {
                        spell: inv,
                        point: p,
                        start,
                        until: start + ms(zone.duration_ms),
                        pulses: None,
                    });
                    return;
                }
                let pulses = a.area().map(|zone| {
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
                if matches!(action, Some(BasicEffect::QueryArea { .. })) {
                    self.s.zones.push(Zone {
                        area_cast: None,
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
            Some(BasicEffect::Ray {}) => {
                let end = inv.pos + inv.dir * v("range");
                let radius = v("radius");
                for (id, u) in self.s.units.iter() {
                    if self.spell_candidate(u, inv.team, a.applies())
                        && contact(inv.pos - u.pos, end - u.pos, radius + u.radius).is_some()
                    {
                        hits.push(inv.hit(&self.rules, id))
                    }
                }
            }
            Some(BasicEffect::EmpowerAttack { reset_attack, .. }) => {
                let h = &mut self.s.heroes[i];
                h.runtime.empowered = Some((
                    inv,
                    t + a.effect(Trigger::OnNextAttack).duration_at(inv.key.rank),
                ));
                let u = &mut self.s.units[h.id];
                if *reset_attack {
                    u.attacks_at = t;
                    u.swing = None;
                }
            }
            Some(BasicEffect::Blink {}) => self.blink(inv),
            Some(BasicEffect::Dash {
                destination: Destination::CastPoint,
            }) => self.spirit_rush(i, inv),
            None if a.cast_query() => {}
            None => self.custom_spell(i, c, inv, hits),
            _ => unreachable!("invalid release binding"),
        }
    }
    /// A recast owns a single existing action, even when positions coincide.
    pub(crate) fn burst_cast(&self, id: EntityId, slot: Slot) -> Option<u64> {
        let valid = |inv: Invocation| {
            inv.owner == id
                && inv.key.slot == slot
                && inv.owner_life == self.s.units[id].life
                && inv.read(&self.rules).recastable()
        };
        self.s
            .magic
            .flights
            .iter()
            .filter(|(_, f)| !f.burst && valid(f.spell))
            .map(|(_, f)| f.spell.cast)
            .chain(
                self.s
                    .magic
                    .areas
                    .iter()
                    .filter(|a| a.until > self.s.tick && valid(a.spell))
                    .map(|a| a.spell.cast),
            )
            .max()
    }
    pub(crate) fn detonate(&mut self, id: EntityId, cast: u64) {
        for (_, f) in self.s.magic.flights.iter_mut() {
            if f.spell.owner == id && f.spell.cast == cast {
                f.burst = true;
                return;
            }
        }
        for a in &mut self.s.magic.areas {
            if a.spell.owner == id && a.spell.cast == cast {
                a.until = self.s.tick;
                return;
            }
        }
    }
    // Plan A: only the ground area owns its clock. Keep insertion order stable
    // and reuse the same allocation. No Entity or timer per potential victim.
    pub(crate) fn spell_areas(&mut self, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        self.s.magic.ring_locks.retain(|_, until| *until > t);
        let mut areas = std::mem::take(&mut self.s.magic.areas);
        let mut kept = 0;
        for i in 0..areas.len() {
            let mut area = areas[i];
            let mut keep = true;
            if area.start <= t {
                let def = area.spell.read(&self.rules);
                if def
                    .area()
                    .is_some_and(|zone| matches!(zone.shape, Shape::Ring { .. }))
                {
                    if t >= area.until {
                        continue;
                    }
                    self.ring_contacts(&area, hits);
                } else if def.cast_query() {
                    self.area_contacts(&area, &[], Some(Trigger::OnImpact), hits);
                    keep = false;
                } else if let Some(clock) = &mut area.pulses {
                    // A zone that pulses on placement excludes the end boundary.
                    if t >= area.until {
                        continue;
                    }
                    if clock.pop(t).is_some() {
                        self.area_contacts(&area, &areas[..kept], Some(Trigger::OnAreaPulse), hits);
                    }
                } else if area.spell.read(&self.rules).recastable() {
                    keep = t < area.until;
                    if !keep {
                        self.s.zones.retain(|p| {
                            p.area_cast != Some(area.spell.cast) || p.owner != area.spell.owner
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

    /// The band uses centre distances. Test the swept segment for a crossing
    /// even if neither endpoint remains in the band. Blinks reset previous.
    fn ring_contacts(&mut self, area: &Area, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        let inv = area.spell;
        let def = inv.read(&self.rules);
        let Some(zone) = def.area() else {
            return;
        };
        let Shape::Ring {
            inner_radius,
            target_rehit_lock_ms,
            credit_radius,
            ..
        } = zone.shape
        else {
            return;
        };
        let Some(seat) = self.s.units.get(inv.owner).and_then(|u| u.seat) else {
            return;
        };
        self.grid
            .query(Bounds::disc(area.point, zone.radius), &mut self.candidates);
        for &id in &self.candidates {
            let u = &self.s.units[id];
            if !self.spell_candidate(u, inv.team, def.applies()) {
                continue;
            }
            let end = u.pos - area.point;
            let start = if t == area.start {
                end
            } else {
                u.previous - area.point
            };
            if end.len() <= credit_radius
                && let Some(v) = u.seat
            {
                self.s.heroes[v as usize].contributors[seat as usize] = Some(t);
            }
            if !crosses_ring(start, end, inner_radius, zone.radius) {
                continue;
            }
            // A blocked pass still consumes the re-entry window.
            let lock = (inv.owner, inv.key.slot as u8, id, u.life);
            if self
                .s
                .magic
                .ring_locks
                .get(&lock)
                .is_some_and(|until| *until > t)
            {
                continue;
            }
            self.s
                .magic
                .ring_locks
                .insert(lock, t + ms(target_rehit_lock_ms));
            let mut h = Impact::spell(inv.owner, id, 0., DamageType::Magic);
            h.skill = Some(inv.key);
            h.stun = def
                .control_rule(ControlKind::Stun)
                .duration_at(inv.key.rank);
            h.window = Some(hit_history::Window::Area {
                cast: inv.cast,
                due: t,
            });
            hits.push(h);
        }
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
        let rad = a.area().map_or_else(|| v("radius"), |area| area.radius);
        let exclusive = a
            .area()
            .is_some_and(|r| r.overlap == Overlap::OldestPerCaster);
        let slow = a.recastable().then(|| a.effect(Trigger::WhileInsideArea));
        let damage = event.map(|trigger| a.effect(trigger));
        self.grid
            .query(Bounds::disc(zone.point, rad), &mut self.candidates);
        for &id in &self.candidates {
            let u = &self.s.units[id];
            if !self.spell_candidate(u, inv.team, a.applies()) {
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
            } else if a.area().is_none() {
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
                h.projectile = true;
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
        if let Some(BasicEffect::CreateArea(zone)) = a.action(Trigger::OnProjectileArrival) {
            p.pos = end;
            p.left -= dist;
            if f.arrive_at.map_or(p.left > 1e-8, |until| t < until) {
                return true;
            }
            let end = if f.arrive_at.is_some() {
                inv.pos.towards(inv.point, v("range"))
            } else {
                end
            };
            let until = if f.burst { t } else { t + ms(zone.duration_ms) };
            self.s.magic.areas.push(Area {
                spell: inv,
                point: end,
                start: t,
                until,
                pulses: None,
            });
            self.s.zones.push(Zone {
                area_cast: Some(inv.cast),
                center: end,
                until,
                radius: v("sight"),
                owner: inv.owner,
                kind: ZoneKind::Sight,
            });
            return false;
        }
        if a.sight_trail() && due(t, 100) {
            self.s.zones.push(Zone {
                area_cast: None,
                center: end,
                until: t + a.effect(Trigger::OnTrail).duration_at(inv.key.rank),
                radius: a.effect(Trigger::OnTrail).radius(),
                owner: inv.owner,
                kind: ZoneKind::Sight,
            })
        }
        self.grid
            .query(Bounds::sweep(p.pos, end, p.radius), &mut self.candidates);
        let fan = a.mode(FlightMode::Fan);
        let mut nearest = None;
        let mut contacts = Vec::new();
        for &target in &self.candidates {
            let u = &self.s.units[target];
            if !self.spell_candidate(u, p.team, a.applies()) {
                continue;
            }
            if a.mode(FlightMode::ReturnShield) && target == inv.owner && returning && p.left > dist
            {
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
            if a.mode(FlightMode::ReturnShield) {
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
                f.last = Some((target, u.life))
            }
            let mut h = inv.hit(&self.rules, target);
            h.projectile = true;
            h.window.get_or_insert(leg);
            if fan {
                h.tag = AttackTag::Volley;
                h.damage = p.damage;
            }
            if returning && (a.mode(FlightMode::Return) || a.mode(FlightMode::ReturnShield)) {
                h.damage_type = a.effect(Trigger::OnReturnHit).damage_school().into()
            }
            if a.effects.iter().any(|e| e.trigger == Trigger::OnMinorHit)
                && (u.kind.minion() || u.monster.is_some_and(|k| !k.epic()))
            {
                let minor = a.effect(Trigger::OnMinorHit);
                h.damage = minor.damage(inv.inputs());
                h.damage_type = minor.damage_school().into();
            }
            if a.flux() {
                h.damage = 0.
            }
            h.at = (time * 1e6).round() as u32;
            hits.push(h);
            if a.follow_contact() {
                self.follow_contact(inv, target);
                return false;
            }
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
        if !returning && (a.mode(FlightMode::Return) || a.mode(FlightMode::ReturnShield)) {
            f.contacts.next_pass();
            f.returning = true;
            p.speed = a.value("return_min", 1).unwrap_or(p.speed);
            return true;
        }
        if a.follows_last()
            && let Some((target, life)) = f.last
            && self.s.units.get(target).is_some_and(|u| u.life == life)
            && self
                .s
                .units
                .get(inv.owner)
                .is_some_and(|u| u.life == inv.owner_life)
        {
            self.follow_blade(inv, target);
        }
        false
    }
}

pub(crate) fn crosses_ring(a: Point, b: Point, inner: f64, outer: f64) -> bool {
    if a.len().max(b.len()) < inner {
        return false;
    }
    let d = b - a;
    let t = if d.dot(d) > 0. {
        (-a.dot(d) / d.dot(d)).clamp(0., 1.)
    } else {
        0.
    };
    (a + d * t).len() <= outer
}
