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
    pub producer: Option<u8>,
    pub selected: Option<(EntityId, u32)>,
    pub precast_stacks: u8,
    pub armor: f64,
    pub max_mana: f64,
    pub path: dispatch::Path,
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
            armor: self.armor,
            max_mana: self.max_mana,
            ad: self.ad,
            bonus_ad: self.bad,
            ap: self.ap,
            ..Default::default()
        }
    }
    pub fn primary(self, r: &Rules) -> &EffectDefinition {
        let a = self.read(r);
        if let Some(id) = self.producer {
            if let Some(base) = a.index.as_ref().unwrap().rules[id as usize].base_hit {
                return &a.effects[base as usize];
            }
            if let Some(rule) = a
                .listeners(Some(id), &[Trigger::OnProjectileHit, Trigger::OnShieldPass])
                .find(|d| {
                    matches!(
                        d.basic_effects.first(),
                        Some(BasicEffect::Damage { .. } | BasicEffect::Shield { .. })
                    )
                })
            {
                return rule;
            }
        }
        a.primary()
    }
    pub fn power(self, r: &Rules) -> f64 {
        self.primary(r).amount().eval(self.inputs())
    }
    pub fn hit(self, r: &Rules, id: EntityId) -> Impact {
        self.hit_with(r, id, self.inputs())
    }
    pub fn impact(self, target: EntityId, amount: f64, school: DamageType) -> Impact {
        let mut hit = Impact::spell(self.owner, target, amount, school);
        hit.skill = Some(self.key);
        hit.cast_life = Some(self.owner_life);
        hit.cast = Some(self.cast);
        hit.producer = self.producer;
        hit
    }
    pub fn hit_with(self, r: &Rules, id: EntityId, ctx: Inputs) -> Impact {
        let a = self.read(r);
        let def = self.primary(r);
        let school = match def.basic_effects[0] {
            BasicEffect::Shield { .. } => DamageType::True, // carries a grant, never dealt
            _ => def.damage_school().into(),
        };
        let mut h = self.impact(id, def.amount().eval(ctx), school);
        h.origin = Some(self.pos);
        h.cause = self.path.child();
        if a.once_per_cast() {
            h.window = Some(hit_history::Window::cast(self.cast));
        }
        h
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Flight {
    pub cancelled: bool,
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
    pub manual: bool,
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
    Passive(u8),
    Attached {
        key: SpellKey,
        cast: u64,
        caster_life: u32,
    },
    Illumination,
    Sunlight,
    Flux,
    Bleed,
    Dent,
    Revealing {
        key: SpellKey,
        cast: u64,
        caster_life: u32,
    },
    PulseCharges(Slot),
    PullSight,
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
    pub guards: Vec<(u64, intercept::Barrier)>,
    pub flights: Pool<Flight>,
    pub areas: Vec<Area>,
    pub links: Vec<Link>,
    pub immediate: Vec<Impact>,
    pub(crate) ring_locks: std::collections::BTreeMap<(EntityId, u8, EntityId, u32), u32>,
}
impl Default for Magic {
    fn default() -> Self {
        Self {
            flights: Pool::new(12),
            guards: vec![],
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
        let def = self.rules.spell(h.champion, c.slot).unwrap();
        Invocation {
            path: Default::default(),
            selected: c.target.zip(c.target_life),
            armor: u.armor,
            max_mana: h.max_mana,
            precast_stacks: c.precast_stacks,
            producer: def.producer(if def.cast_query() {
                Trigger::OnCast
            } else {
                Trigger::OnRelease
            }),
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
        let mut speed = inv
            .producer
            .and_then(|n| match &a.effects[n as usize].basic_effects[0] {
                BasicEffect::SendProjectile(p) => p.speed,
                _ => None,
            })
            .unwrap_or_else(|| inv.value(&self.rules, "speed"));
        let mut left = a
            .value("missile_range", inv.key.rank)
            .unwrap_or_else(|| inv.value(&self.rules, "range"));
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
        if let Some(FlightMode::Piercing(profile)) = a.projectile().map(|p| &p.mode)
            && let Some(width) = profile.width
        {
            radius = width * 0.5;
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
            arrive_at,
            burst: false,
            cancelled: false,
        });
        if let Some(rule) = inv.producer.and_then(|n| a.effects.get(n as usize))
            && let Some(BasicEffect::SendProjectile(p)) = rule.basic_effects.first()
            && let Some(lock) = &p.owner_lockout
            && let Some(seat) = self.s.units[inv.owner].seat
        {
            self.s.heroes[seat as usize]
                .runtime
                .locks
                .push(phase_runtime::ActionLease {
                    flight: f,
                    life: inv.owner_life,
                    cast: inv.cast,
                    until: None,
                    mask: phase_runtime::ActionLease::mask(&lock.actions),
                });
        }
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
    pub(crate) fn launch_fan(&mut self, inv: Invocation) {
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
        if inv
            .read(&self.rules)
            .listeners(None, &[Trigger::OnRelease])
            .any(|r| {
                matches!(
                    r.basic_effects[0],
                    BasicEffect::Dodge { .. } | BasicEffect::PreventDamage { .. }
                )
            })
            && self.start_defense(i, inv)
        {
            return;
        }
        let a = inv.read(&self.rules);
        let t = self.s.tick;
        let v = |k| inv.value(&self.rules, k);
        let action = a.action(Trigger::OnRelease);
        match action {
            Some(BasicEffect::SendProjectile(_)) => {
                self.dispatch_entry(inv, Trigger::OnRelease, hits)
            }
            None if a.listeners(None, &[Trigger::OnRelease]).any(|rule| {
                matches!(
                    rule.basic_effects.first(),
                    Some(BasicEffect::ModifyStat {
                        stat: StatChange::AttackSpeed,
                        ..
                    })
                )
            }) =>
            {
                self.dispatch_entry(inv, Trigger::OnRelease, hits);
            }
            None if a
                .listeners(None, &[Trigger::OnCast])
                .any(|e| matches!(e.basic_effects[0], BasicEffect::Heal { .. })) => {}
            None if a.enemy_ramps().is_some() => self.apply_ramp(inv),
            None if a.aim() == Aim::Ally => {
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
            Some(BasicEffect::QueryArea {
                shape: Shape::Line, ..
            }) => {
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
            Some(BasicEffect::CreateArea(_) | BasicEffect::QueryArea { .. }) => {
                let p = if a.aim() == Aim::SelfCast
                    || matches!(
                        action,
                        Some(BasicEffect::QueryArea {
                            shape: Shape::Cone,
                            ..
                        })
                    ) {
                    inv.pos
                } else {
                    inv.pos.towards(inv.point, v("range"))
                };
                let start = match action {
                    Some(BasicEffect::QueryArea {
                        delay_ms,
                        delay_from,
                        travel,
                        ..
                    }) => {
                        let base = match delay_from {
                            DelayFrom::Release => t,
                            DelayFrom::CastStart => t.saturating_sub(at(a.cast)),
                        };
                        let delay = travel
                            .map_or(*delay_ms, |p2| p2.delay(inv.pos.distance(p)).ceil() as u32);
                        (base + ms(delay)).max(t)
                    }
                    Some(BasicEffect::CreateArea(zone)) => t + ms(zone.delay_ms),
                    _ => t,
                };
                if let Some(zone) = a.area()
                    && let Shape::Ring { delay_ms, .. } = zone.shape
                {
                    let start = t + ms(delay_ms);
                    self.s.magic.areas.push(Area {
                        manual: false,
                        spell: inv,
                        point: p,
                        start,
                        until: start + ms(zone.duration_ms),
                        pulses: None,
                    });
                    return;
                }
                let pulses = a.area().and_then(|zone| zone.pulses(start, a));
                let until = a
                    .area()
                    .map_or(start + 1, |zone| start + ms(zone.life_ms(a)));
                let mut sight = |rule: &definitions::EffectDefinition, origin: u32| {
                    if let Some(zone) = rule.ground_sight(inv.owner, p, origin, inv.key.rank) {
                        self.s.zones.push(zone)
                    }
                };
                if let Some(crate::composition::Plan::GroundField { vision }) = a.composition() {
                    // The field delay doesn't extend independent release sight.
                    sight(&a.effects[usize::from(*vision)], t);
                } else {
                    // R002 query areas keep their existing impact-relative deadline.
                    for rule in a.listeners(None, &[Trigger::OnRelease]) {
                        sight(rule, start);
                    }
                }
                self.s.magic.areas.push(Area {
                    manual: false,
                    spell: inv,
                    point: p,
                    start,
                    pulses,
                    until,
                })
            }
            Some(BasicEffect::EmpowerAttack { reset_attack, .. }) => {
                let h = &mut self.s.heroes[i];
                let arm = &a.effects[inv.producer.unwrap() as usize];
                let lifetime = if arm.timing == Timing::Duration {
                    arm
                } else {
                    a.effect(Trigger::OnNextAttack)
                };
                h.arm_attack(inv, t + lifetime.duration_at(inv.key.rank), a);
                let u = &mut self.s.units[h.id];
                if *reset_attack {
                    u.attacks_at = t;
                    u.swing = None;
                }
            }
            Some(BasicEffect::Blink {}) => self.blink(inv),
            Some(BasicEffect::Dash {
                destination: Destination::HitTarget,
                speed: Some(speed),
                ..
            }) => {
                if let Some((target, life)) = inv.selected
                    && let Some(v) = self
                        .s
                        .units
                        .get(target)
                        .filter(|v| v.alive() && v.life == life)
                {
                    self.dash_to(inv, v.pos, speed.base);
                    if let Some(d) = &mut self.s.heroes[i].runtime.dash {
                        d.target = Some(target);
                        d.follow_life = Some(life);
                    }
                }
            }
            Some(BasicEffect::Dash {
                destination: Destination::CastPoint | Destination::CastDirection,
                ..
            }) => {
                let event = if self.s.heroes[i].runtime.recast_until > t {
                    Trigger::OnRecast
                } else {
                    Trigger::OnRelease
                };
                self.dispatch_entry(inv, event, hits)
            }
            None if a.cast_query() => {}
            Some(BasicEffect::NativeAction { .. }) | None => self.custom_spell(i, c, inv, hits),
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
            .filter(|(_, f)| {
                !f.burst
                    && !f.cancelled
                    && valid(f.spell)
                    && matches!(
                        f.spell.read(&self.rules).action(Trigger::OnRecast),
                        Some(BasicEffect::EndArea {
                            if_in_flight: definitions::InFlight::QueueUntilCreated
                        })
                    )
            })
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
        // Resolve target.ref in this cast's namespace. A flight can reserve
        // only the area it will create, never an unrelated active field.
        let signature = |inv: Invocation, in_flight: bool| {
            if inv.owner != id || inv.cast != cast || inv.owner_life != self.s.units[id].life {
                return false;
            }
            let def = inv.read(&self.rules);
            let ir = def.index.as_ref().unwrap();
            let Some(end) = def.producer(Trigger::OnRecast) else {
                return false;
            };
            let Some(field) = ir.rules[end as usize].target_ref else {
                return false;
            };
            if in_flight {
                ir.rules[field as usize].from == inv.producer
            } else {
                inv.producer == Some(field)
            }
        };
        for (_, f) in self.s.magic.flights.iter_mut() {
            if !f.burst && signature(f.spell, true) {
                f.burst = true;
                #[cfg(test)]
                self.dispatch.entries.push(Trigger::OnRecast);
                return;
            }
        }
        for a in &mut self.s.magic.areas {
            if a.until > self.s.tick && signature(a.spell, false) {
                a.manual = true;
                a.until = self.s.tick;
                #[cfg(test)]
                self.dispatch.entries.push(Trigger::OnRecast);
                return;
            }
        }
    }
    // Plan A: only the ground area owns its clock. Keep insertion order stable
    // and reuse the same allocation. No Entity or timer per potential victim.
    pub(crate) fn spell_areas(&mut self, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        self.pay_toggles();
        self.s.magic.ring_locks.retain(|_, until| *until > t);
        self.s.effects.begin_area_scan(&mut self.s.units, t);
        let mut areas = std::mem::take(&mut self.s.magic.areas);
        let mut kept = 0;
        for i in 0..areas.len() {
            let mut area = areas[i];
            let mut keep = true;
            if area
                .spell
                .read(&self.rules)
                .area()
                .is_some_and(|a| a.follows())
            {
                let Some((center, _)) = self.field_geometry(&area) else {
                    continue;
                };
                area.point = center;
            }
            if let Some(q) = area.sequence(&self.rules) {
                if let Some(pulses) = area.pulses.as_mut()
                    && pulses.pop(t).is_some()
                {
                    self.sequence_contacts(area, q);
                }
                if t < area.until {
                    areas[kept] = area;
                    kept += 1;
                }
                continue;
            }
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
                } else if def.cast_query()
                    || def
                        .listeners(area.spell.producer, &[Trigger::OnImpact])
                        .next()
                        .is_some()
                        && def.area().is_none()
                {
                    self.area_contacts(&area, &[], &[Trigger::OnImpact], hits);
                    keep = false;
                } else if def.area().is_some() {
                    keep = t < area.until;
                    let has = |event| {
                        def.listeners(area.spell.producer, &[event])
                            .next()
                            .is_some()
                    };
                    // Lifetime controls retention. A scheduled pulse may coincide
                    // with natural expiry, but a cancellation never forces one.
                    let pulse = !area.manual
                        && t <= area.until
                        && area
                            .pulses
                            .as_mut()
                            .is_some_and(|clock| clock.pop(t).is_some());
                    let start = keep && t == area.start && has(Trigger::OnAreaStart);
                    let end = !keep && has(Trigger::OnAreaEnd);
                    if !keep {
                        self.s.zones.retain(|p| {
                            p.area_cast != Some(area.spell.cast) || p.owner != area.spell.owner
                        });
                    }
                    // Query membership once. A rule subscribed to two facts
                    // gets one delivery, with a due pulse taking priority.
                    use Trigger::{OnAreaEnd, OnAreaPulse, OnAreaStart};
                    let tags: &[Trigger] = match (pulse, start, end) {
                        (true, _, true) => &[OnAreaPulse, OnAreaEnd],
                        (true, true, _) => &[OnAreaPulse, OnAreaStart],
                        (true, _, _) => &[OnAreaPulse],
                        (_, _, true) => &[OnAreaEnd],
                        (_, true, _) => &[OnAreaStart],
                        _ => &[],
                    };
                    if !tags.is_empty() || has(Trigger::WhileInsideArea) {
                        self.area_contacts(&area, &areas[..kept], tags, hits);
                    }
                } else if matches!(
                    def.action(Trigger::OnRelease),
                    Some(BasicEffect::Blink {} | BasicEffect::Dash { .. })
                ) {
                    let hit = def
                        .listeners(area.spell.producer, &[Trigger::OnDashHit])
                        .next()
                        .is_some();
                    self.area_contacts(
                        &area,
                        &[],
                        &[if hit {
                            Trigger::OnDashHit
                        } else {
                            Trigger::OnArrival
                        }],
                        hits,
                    );
                    keep = false;
                } else if matches!(
                    def.action(Trigger::OnRelease),
                    Some(BasicEffect::QueryArea {
                        shape: Shape::Cone,
                        ..
                    })
                ) || def.aim() == Aim::SelfCast
                {
                    self.area_contacts(&area, &[], &[Trigger::OnAreaHit], hits);
                    keep = false;
                } else {
                    // Delayed, single-hit circles (e.g. Solar Flare).
                    self.area_contacts(&area, &[], &[], hits);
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
            let mut h = inv.impact(id, 0., DamageType::Magic);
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
        events: &[Trigger],
        hits: &mut Vec<Impact>,
    ) {
        let t = self.s.tick;
        let inv = zone.spell;
        let rules = self.rules.clone();
        let a = inv.read(&rules);
        let v = |k| inv.value(&rules, k);
        let rad = if events.contains(&Trigger::OnDashHit) {
            v("end_collision_radius")
        } else {
            if a.area().is_some() {
                self.field_geometry(zone).unwrap().1
            } else {
                v("radius")
            }
        };
        let exclusive = a
            .area()
            .is_some_and(|r| r.overlap == Overlap::OldestPerCaster);
        let inside = a
            .listeners(inv.producer, &[Trigger::WhileInsideArea])
            .next()
            .is_some();
        let mut return_target = None;
        let mut primary: Option<(bool, f64, u64, EntityId)> = None;
        let center_rings = a.effects.iter().any(|e| e.listens(Trigger::OnCenterHit));
        self.grid
            .query(Bounds::disc(zone.point, rad), &mut self.candidates);
        for idx in 0..self.candidates.len() {
            let id = self.candidates[idx];
            let u = &self.s.units[id];
            if !self.spell_candidate(u, inv.team, a.applies()) {
                continue;
            }
            if matches!(
                a.action(Trigger::OnRelease),
                Some(BasicEffect::QueryArea {
                    shape: Shape::Cone,
                    ..
                })
            ) && (u.pos - inv.pos).unit().dot(inv.dir) < (v("angle") * 0.5).to_radians().cos()
            {
                continue;
            }
            let dist = u.pos.distance(zone.point);
            // Both radii of a center-range query measure to the target center.
            let padding = if center_rings { 0. } else { u.radius };
            if dist > rad + padding {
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
            if events.contains(&Trigger::OnArrival)
                && u.kind == Kind::Hero
                && inv.selected.is_some()
            {
                let priority = (
                    inv.selected == Some((id, u.life)),
                    dist,
                    u64::MAX - u.serial,
                    id,
                );
                if primary.is_none_or(|best| priority > best) {
                    primary = Some(priority);
                }
            }
            if events.contains(&Trigger::OnImpact)
                && u.kind == Kind::Hero
                && return_target.is_none()
            {
                return_target = Some(u.pos)
            }
            let contact = dispatch::Payload::Contact {
                target: id,
                life: u.life,
                start: zone.start,
                until: zone.until,
            };
            if inside {
                self.route_ops(inv, Trigger::WhileInsideArea, contact, None)
            }
            if !events.is_empty() {
                let reason = events
                    .contains(&Trigger::OnAreaEnd)
                    .then_some(if zone.manual {
                        definitions::EndReason::Recast
                    } else {
                        definitions::EndReason::Expired
                    });
                self.route_events(inv, events, contact, reason);
            } else if a.area().is_none() {
                let mut h = inv.hit(&self.rules, id);
                if dist <= v("inner") + padding {
                    h.stun = a.effect(Trigger::OnCenterHit).duration_at(inv.key.rank);
                }
                h.window.get_or_insert(hit_history::Window::Area {
                    cast: inv.cast,
                    due: t,
                });
                hits.push(h);
            }
        }
        if let Some((_, _, _, target)) = primary
            && let Some(i) = self
                .s
                .units
                .get(inv.owner)
                .filter(|u| u.life == inv.owner_life && u.alive())
                .and_then(|u| u.seat)
        {
            self.contact_mark(i as usize, target, Some(inv.key.slot))
        }
        if let Some(p) = return_target {
            self.start_return(inv, p)
        }
    }

    pub(crate) fn move_spell(
        &mut self,
        p: &mut Shot,
        id: EntityId,
        hits: &mut Vec<Impact>,
    ) -> Option<intercept::End> {
        use intercept::End;
        let f = &self.s.magic.flights[id];
        if f.cancelled {
            return Some(End::Cancelled);
        }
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
                return Some(End::TargetLost);
            };
            p.dir = (u.pos - p.pos).unit();
            // Integrate the interval in two parts if the cap is reached
            // mid-step. A snapshot already carries the instantaneous speed.
            let accelerated = matches!(
                a.composition(),
                Some(composition::Plan::Reactive(
                    composition::reactive::Contract::AcceleratingExecute
                ))
            );
            let distance = if accelerated {
                let accel = v("acceleration");
                let cap = v("max_speed");
                let ramp = ((cap - p.speed) / accel).clamp(0., DT);
                let length = p.speed * ramp + 0.5 * accel * ramp * ramp + cap * (DT - ramp);
                p.speed = (p.speed + accel * DT).min(cap);
                length
            } else {
                p.speed * DT
            };
            p.left -= distance;
            let d = u.pos.distance(p.pos);
            let end = p.pos.towards(u.pos, distance);
            if let Some(c) = self.barrier_contact(p, id, f, end) {
                return Some(c.end());
            }
            if d <= distance {
                if a.projectile().is_some_and(|p| p.return_path.is_some()) {
                    return Some(End::Arrived);
                }
                let mut h = inv.hit(&self.rules, target);
                h.projectile = true;
                h.window.get_or_insert(leg);
                h.damage = if accelerated {
                    inv.primary(&self.rules).damage(Inputs {
                        missing_fraction: 1. - u.hp / u.max_hp,
                        ..inv.inputs()
                    })
                } else if a
                    .listeners(inv.producer, &[Trigger::OnProjectileHit])
                    .any(|e| matches!(e.basic_effects.first(), Some(BasicEffect::Mark { .. })))
                {
                    0.
                } else {
                    p.damage
                };
                hits.push(h);
                return Some(End::Hit);
            }
            p.pos = p.pos + p.dir * distance;
            return (p.left <= 0.).then_some(End::Expired);
        }
        if returning {
            let owner = &self.s.units[p.owner];
            if !owner.alive() {
                return Some(End::TargetLost);
            }
            if let Some(max) = a.value("return_max", 1) {
                p.speed = (p.speed + v("return_accel") * DT).min(max)
            }
            p.dir = (owner.pos - p.pos).unit();
            p.left = (owner.pos - p.pos).len();
        }
        let dist = (p.speed * DT).min(p.left);
        let end = p.pos + p.dir * dist;
        let barrier = self.barrier_contact(p, id, f, end);
        if a.mode(FlightMode::Ground) {
            if let Some(c) = barrier {
                return Some(c.end());
            }
            p.pos = end;
            p.left -= dist;
            if f.arrive_at.map_or(p.left > 1e-8, |until| t < until) {
                return None;
            }
            let end = if f.arrive_at.is_some() {
                inv.pos.towards(inv.point, v("range"))
            } else {
                end
            };
            self.route_ops(
                inv,
                Trigger::OnProjectileArrival,
                dispatch::Payload::Create {
                    at: end,
                    burst: f.burst,
                },
                None,
            );
            return Some(End::Arrived);
        }
        if a.sight_trail() && due(t, 100) {
            self.s.zones.push(Zone {
                area_cast: None,
                center: barrier.map_or(end, |b| p.pos + (end - p.pos) * b.fraction),
                until: t + a.effect(Trigger::OnTrail).duration_at(inv.key.rank),
                radius: a.effect(Trigger::OnTrail).radius(),
                owner: inv.owner,
                kind: a.effect(Trigger::OnTrail).zone_kind(),
            })
        }
        let hook = matches!(
            a.composition(),
            Some(crate::composition::Plan::Reactive(
                crate::composition::reactive::Contract::Hook
            ))
        );
        let tip = hook && p.left - dist <= 1e-8;
        let bound = if tip {
            inv.pos + p.dir * v("range")
        } else {
            end
        };
        self.grid
            .query(Bounds::sweep(p.pos, bound, p.radius), &mut self.candidates);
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
            let mut when = contact(p.pos - u.previous, end - u.pos, p.radius + u.radius);
            if hook {
                // The tip checks the target centre against a narrow rectangle.
                // A large body can also reach the shorter edge-range endpoint.
                let longitudinal = |pos: Point| (pos - inv.pos).dot(p.dir);
                let length = v("missile_range");
                when =
                    when.filter(|&f| longitudinal(u.previous + (u.pos - u.previous) * f) <= length);
                if when.is_none() && tip {
                    let along = longitudinal(u.pos);
                    let side = (u.pos - inv.pos - p.dir * along).len();
                    let edge = v("edge_range");
                    if ((length..=v("range")).contains(&along)
                        && side <= v("end_rectangle_width") * 0.5)
                        || (u.radius > v("range") - edge
                            && u.pos.distance(inv.pos + p.dir * edge) <= u.radius)
                    {
                        when = Some(1.);
                    }
                }
            }
            if let Some(at) = when {
                if barrier.is_some_and(|b| at >= b.fraction) {
                    continue;
                }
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
        for (_, _, target) in nearest.into_iter().chain(contacts) {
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
                hits.push(grant);
                continue;
            }
            if u.kind == Kind::Hero
                || !a.follows_last()
                    && u.monster.is_some_and(|m| {
                        !m.epic()
                            && !matches!(
                                m,
                                MonsterKind::Pup
                                    | MonsterKind::Chick
                                    | MonsterKind::Krug
                                    | MonsterKind::MiniKrug
                            )
                    })
            {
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
            if a.effects.iter().any(|e| e.listens(Trigger::OnMinorHit))
                && (u.kind.minion() || u.monster.is_some_and(|k| !k.epic()))
            {
                let minor = a.effect(Trigger::OnMinorHit);
                h.damage = minor.damage(inv.inputs());
                h.damage_type = minor.damage_school().into();
            }
            if a.flux() {
                h.damage = 0.
            }
            hits.push(h);
            if a.follow_contact() {
                self.follow_contact(inv, target);
                return Some(End::Hit);
            }
            if fan
                || a.value("contacts", 1)
                    .is_some_and(|n| f.contacts.count() >= n as usize)
            {
                return Some(End::Hit);
            }
        }
        if let Some(c) = barrier {
            return Some(c.end());
        }
        p.pos = end;
        p.left -= dist;
        if p.left > 1e-8 {
            return (!p.pos.valid()).then_some(End::Expired);
        }
        if !returning && (a.mode(FlightMode::Return) || a.mode(FlightMode::ReturnShield)) {
            f.contacts.next_pass();
            f.returning = true;
            p.speed = a.value("return_min", 1).unwrap_or(p.speed);
            return None;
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
        Some(End::Expired)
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
