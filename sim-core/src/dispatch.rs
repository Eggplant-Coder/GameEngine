//! Per-World, single-threaded boundaries. A trigger stays in the producer;
//! messages carry only validated operation IDs and the data that must survive
//! recycling the producing object. Timed work stays on flights/areas/casts.
use crate::{
    combat::Impact,
    definitions::EndReason,
    graph::{RuleId, System},
    spellbook::{Area, Invocation},
    state::{Zone, ZoneKind},
    *,
};
use serde::{Deserialize, Serialize};
// Membership and usage lookup only. Never iterate maps to choose execution order.
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Path {
    pub root: u64,
    pub event: u64,
    pub depth: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) enum Stage {
    Launch,
    Fields,
    Effects,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Payload {
    Launch,
    Create {
        at: Point,
        burst: bool,
    },
    Sight {
        at: Point,
        until: u32,
    },
    Contact {
        target: EntityId,
        life: u32,
        start: u32,
        until: u32,
    },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Message {
    pub tick: u32,
    pub event: u64,
    pub destination: System,
    pub trigger: Trigger,
    pub cast: u64,
    pub stage: Stage,
    pub source: Invocation,
    pub rule: RuleId,
    pub operation: u8,
    pub payload: Payload,
}
impl Message {
    fn target(&self) -> Option<(EntityId, u32)> {
        match self.payload {
            Payload::Contact { target, life, .. } => Some((target, life)),
            _ => None,
        }
    }
    pub fn valid_target(&self, w: &World) -> bool {
        self.tick == w.tick()
            && self.target().is_none_or(|(id, life)| {
                w.s.units
                    .get(id)
                    .is_some_and(|u| u.life == life && u.alive())
            })
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Budget {
    pub max_depth: u16,
    pub per_root: usize,
    pub per_tick: usize,
}
impl Default for Budget {
    fn default() -> Self {
        let limits = resolution::Limits::default();
        Self {
            max_depth: limits.max_depth,
            per_root: 4096,
            per_tick: limits.max_events,
        }
    }
}

/// Trusted host diagnostics for the first over-budget operation. Never
/// included in the seat observations or the player protocol.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BudgetFailure {
    pub tick: u32,
    pub root: u64,
    pub depth: u16,
    pub root_work: usize,
    pub tick_work: usize,
    pub rule: Option<u8>,
    pub cast: Option<u64>,
}

type Receipt = (u64, RuleId, u8, Option<(EntityId, u32)>);

#[derive(Clone, Default)]
pub(crate) struct Queue {
    pub budget: Budget,
    used: usize,
    roots: HashMap<u64, usize>,
    pending: Vec<Message>,
    seen: HashSet<Receipt>,
    fault: Option<Reject>,
    failure: Option<BudgetFailure>,
    #[cfg(test)]
    pub delivered: Vec<Message>,
    #[cfg(test)]
    pub entries: Vec<Trigger>,
}
impl Queue {
    #[cfg(test)]
    pub fn scratch_capacity(&self) -> (usize, usize) {
        (self.roots.capacity(), self.seen.capacity())
    }
    #[cfg(test)]
    pub fn tick_work(&self) -> usize {
        self.used
    }

    pub fn begin(&mut self) {
        self.used = 0;
        self.roots.clear();
        self.seen.clear();
        #[cfg(test)]
        {
            self.delivered.clear();
            self.entries.clear();
        }
    }
    pub fn finish(&self) -> Result<(), Reject> {
        if let Some(err) = self.fault {
            return Err(err);
        }
        if !self.pending.is_empty() {
            return Err(Reject::InvalidConfig);
        }
        Ok(())
    }
    pub fn charge(&mut self, root: u64, depth: u16) -> Result<(), Reject> {
        if let Some(err) = self.fault {
            return Err(err);
        }
        let work = self.roots.entry(root).or_default();
        if self.used >= self.budget.per_tick
            || *work >= self.budget.per_root
            || depth > self.budget.max_depth
        {
            self.failure = Some(BudgetFailure {
                tick: 0,
                root,
                depth,
                root_work: *work,
                tick_work: self.used,
                rule: None,
                cast: None,
            });
            self.fault = Some(Reject::Capacity);
            return Err(Reject::Capacity);
        }
        *work += 1;
        self.used += 1;
        Ok(())
    }
    pub fn account(
        &mut self,
        root: u64,
        depth: u16,
        tick: u32,
        rule: Option<u8>,
        cast: Option<u64>,
    ) -> Result<(), Reject> {
        let first = self.fault.is_none();
        let result = self.charge(root, depth);
        if first && let Some(failure) = &mut self.failure {
            failure.tick = tick;
            failure.rule = rule;
            failure.cast = cast;
        }
        result
    }
    pub fn post(&mut self, m: Message) {
        if self.fault.is_some() || !self.seen.insert((m.event, m.rule, m.operation, m.target())) {
            return;
        }
        if self
            .account(
                m.source.path.root,
                m.source.path.depth,
                m.tick,
                Some(m.rule),
                Some(m.cast),
            )
            .is_ok()
        {
            self.pending.push(m)
        }
    }
    pub fn take(&mut self, stage: Stage) -> Vec<Message> {
        if self.pending.is_empty() {
            return vec![];
        }
        let mut batch = std::mem::take(&mut self.pending);
        batch.retain(|m| {
            if m.stage == stage {
                true
            } else {
                self.pending.push(*m);
                false
            }
        });
        batch.sort_unstable_by_key(|m| {
            (
                m.tick,
                m.source.owner,
                m.source.owner_life,
                m.cast,
                m.rule,
                m.operation,
                m.target(),
                m.event,
            )
        });
        batch
    }
}

impl Path {
    pub(crate) fn child(self) -> Option<resolution::DamageCause> {
        (self.root != 0).then_some(resolution::DamageCause {
            root: self.root,
            parent: self.event,
            depth: self.depth.saturating_add(1),
        })
    }
}

impl World {
    pub fn last_budget_failure(&self) -> Option<BudgetFailure> {
        self.dispatch.failure
    }
    pub(crate) fn local_event(&mut self, mut inv: Invocation) -> Option<Invocation> {
        let Some(event) = self.s.event_serial.checked_add(1) else {
            self.dispatch.fault = Some(Reject::Capacity);
            return None;
        };
        let path = inv.path;
        let root = if path.root == 0 { event } else { path.root };
        let depth = if path.root == 0 {
            0
        } else {
            path.depth.saturating_add(1)
        };
        self.dispatch
            .account(root, depth, self.s.tick, inv.producer, Some(inv.cast))
            .ok()?;
        self.s.event_serial = event;
        inv.path = Path { root, event, depth };
        Some(inv)
    }

    /// The producer invokes this only after confirming a local fact. The
    /// compiled listener mask never includes siblings of a different source.
    pub(crate) fn route_ops(
        &mut self,
        inv: Invocation,
        trigger: Trigger,
        payload: Payload,
        reason: Option<EndReason>,
    ) {
        self.route_events(inv, &[trigger], payload, reason);
    }

    /// The graph unions listener masks before posting. A boundary and a
    /// pulse on the same contact must not post the same operation twice.
    pub(crate) fn route_events(
        &mut self,
        inv: Invocation,
        events: &[Trigger],
        payload: Payload,
        reason: Option<EndReason>,
    ) {
        let Some(inv) = self.local_event(inv) else {
            return;
        };
        let spell = inv.read(&self.rules);
        for rule in spell.listeners(inv.producer, events) {
            let trigger = if events.len() == 1 {
                events[0]
            } else {
                *events
                    .iter()
                    .find(|&&t| rule.listens(t))
                    .expect("compiled listener")
            };
            let kind = if let Payload::Contact { target, .. } = payload {
                Some(self.s.units[target].kind)
            } else {
                None
            };
            use definitions::Recipient;
            match payload {
                Payload::Contact { .. }
                    if !matches!(
                        rule.target,
                        Recipient::AreaEnemies | Recipient::HitTarget | Recipient::EnemyHero
                    ) =>
                {
                    continue;
                }
                Payload::Contact { .. }
                    if rule.target == Recipient::EnemyHero && kind != Some(Kind::Hero) =>
                {
                    continue;
                }
                Payload::Sight { .. } if rule.target != Recipient::Ground => continue,
                _ => {}
            }
            if !rule.conditions.iter().all(|cond| match cond {
                Condition::EndReasonIn(reasons) => reason.is_some_and(|r| reasons.contains(&r)),
                Condition::UnmarkedAtHit(name)=>matches!(payload,Payload::Contact{target,..}
                    if self.s.units.get(inv.owner).and_then(|u|u.seat).is_some_and(|i| !self.has_exclusive_mark(i as usize,target,name))),
                Condition::Exclude(blocked) => kind.is_some_and(|k| {
                    blocked.iter().all(|x| match x {
                        parameters::Exclusion::Monster => k != Kind::Monster,
                        parameters::Exclusion::Structure => !k.structure(),
                        parameters::Exclusion::Ward => k != Kind::Ward,
                        _ => false,
                    })
                }),
                _ => false,
            }) {
                continue;
            }
            let rule_id = spell.rule_id(rule);
            for (index, op) in rule.basic_effects.iter().enumerate() {
                let destination = op.system();
                let stage = match payload {
                    Payload::Launch => Stage::Launch,
                    Payload::Create { .. } => Stage::Fields,
                    Payload::Sight { .. } | Payload::Contact { .. } => Stage::Effects,
                };
                self.dispatch.post(Message {
                    tick: self.s.tick,
                    trigger,
                    event: inv.path.event,
                    destination,
                    cast: inv.cast,
                    stage,
                    source: inv,
                    rule: rule_id,
                    operation: index as u8,
                    payload,
                });
            }
        }
    }

    pub(crate) fn flush_ops(&mut self, stage: Stage, hits: &mut Vec<Impact>) -> Result<(), Reject> {
        loop {
            if let Some(err) = self.dispatch.fault {
                return Err(err);
            }
            let mut batch = self.dispatch.take(stage);
            if batch.is_empty() {
                break;
            }
            for m in batch.drain(..) {
                if !m.valid_target(self) {
                    continue;
                }
                let def = m.source.read(&self.rules);
                let Some(rule) = def.effects.get(m.rule as usize) else {
                    return Err(Reject::InvalidConfig);
                };
                let Some(op) = rule.basic_effects.get(m.operation as usize) else {
                    return Err(Reject::InvalidConfig);
                };
                if op.system() != m.destination {
                    return Err(Reject::InvalidConfig);
                }
                #[cfg(test)]
                self.dispatch.delivered.push(m);
                match m.payload {
                    Payload::Launch => self.execute_launch(m)?,
                    Payload::Create { .. } | Payload::Sight { .. } => self.execute_field(m)?,
                    Payload::Contact { .. } => self.execute_contact(m, hits)?,
                }
            }
            if self.dispatch.pending.is_empty() {
                self.dispatch.pending = batch;
                break;
            }
        }
        Ok(())
    }

    fn execute_launch(&mut self, m: Message) -> Result<(), Reject> {
        let mut inv = m.source;
        let def = inv.read(&self.rules);
        let rule = &def.effects[m.rule as usize];
        let op = &rule.basic_effects[m.operation as usize];
        match (m.payload, op) {
            (Payload::Launch, BasicEffect::EmpowerAttack { reset_attack, .. }) => {
                let Some(seat) = self.s.units[inv.owner].seat else {
                    return Err(Reject::InvalidTarget);
                };
                inv.producer = Some(m.rule);
                self.s.heroes[seat as usize].runtime.empowered =
                    Some((inv, m.tick + rule.duration_at(inv.key.rank)));
                if *reset_attack {
                    self.s.units[inv.owner].attacks_at = m.tick;
                }
            }
            (
                Payload::Launch,
                BasicEffect::ModifyStat {
                    stat: StatChange::DamageReduction,
                    scaling,
                    ..
                },
            ) => {
                let n = rule.stat(inv.key.rank)
                    + inv.ap * scaling.as_ref().and_then(|s| s.ap_ratio).unwrap_or(0.);
                self.s.effects.apply(
                    inv.owner,
                    &mut self.s.units[inv.owner],
                    inv.owner,
                    m.tick,
                    Status::Reduction,
                    m.tick + rule.duration_at(inv.key.rank),
                    n.min(1.),
                );
            }
            (
                Payload::Launch,
                BasicEffect::ModifyStat {
                    stat: StatChange::MoveSpeed,
                    scaling: Some(curve),
                    ..
                },
            ) => {
                let Some((span, to)) = curve.linear_decay_ms.zip(curve.decay_to) else {
                    return Err(Reject::InvalidConfig);
                };
                self.s.effects.linear(
                    inv.owner,
                    &mut self.s.units[inv.owner],
                    inv.owner,
                    Status::Haste,
                    m.tick,
                    m.tick + rule.duration_at(inv.key.rank),
                    rule.stat(inv.key.rank),
                    span,
                    to,
                );
            }
            (
                Payload::Launch,
                BasicEffect::ModifyStat {
                    stat: StatChange::AttackSpeed,
                    ..
                },
            ) => {
                let unit = &mut self.s.units[inv.owner];
                let Some(seat) = unit.seat else {
                    return Err(Reject::InvalidTarget);
                };
                self.s.effects.apply(
                    inv.owner,
                    unit,
                    inv.owner,
                    m.tick,
                    Status::AttackSpeed,
                    m.tick + rule.duration_at(inv.key.rank),
                    rule.stat(inv.key.rank),
                );
                let duration = rule.duration_at(inv.key.rank);
                if def
                    .listeners(Some(m.rule), &[Trigger::OnEffectEnd])
                    .next()
                    .is_some()
                {
                    self.defer_rule(inv, m.rule, Trigger::OnEffectEnd, duration)
                }
                self.refresh_stats(seat as usize);
            }
            (Payload::Launch, BasicEffect::SendProjectile(p)) => {
                inv.producer = Some(m.rule);
                if let Some(acquire) = p.acquire {
                    let Some(seat) = self.s.units[inv.owner].seat else {
                        return Err(Reject::InvalidTarget);
                    };
                    let r = &mut self.s.heroes[seat as usize].runtime;
                    r.pending = Some((inv, self.s.tick + ms(acquire.delay_ms)));
                    r.expires = self.s.tick + ms(acquire.deadline_ms);
                } else if p.mode == FlightMode::Fan {
                    self.launch_fan(inv)
                } else if p.mode == FlightMode::Ground {
                    self.launch(inv, None, 0.)
                } else if matches!(p.selection, Selection::Priority(_)) {
                    self.shoot_nearby(inv);
                } else if p.selection == Selection::CastTarget {
                    let Some((id, life)) = inv.selected else {
                        return Err(Reject::InvalidTarget);
                    };
                    if self
                        .s
                        .units
                        .get(id)
                        .is_some_and(|u| u.alive() && u.life == life && u.untargetable <= m.tick)
                    {
                        self.launch(inv, Some(id), inv.power(&self.rules));
                    }
                } else if p.selection == Selection::MarkedFirst {
                    self.launch_marked(inv)
                } else {
                    self.launch(inv, None, inv.power(&self.rules))
                }
            }
            (
                Payload::Launch,
                BasicEffect::Dash {
                    destination: Destination::CastPoint | Destination::CastDirection,
                    ..
                },
            ) => {
                inv.producer = Some(m.rule);
                let Some(seat) = self.s.units[inv.owner].seat else {
                    return Err(Reject::InvalidTarget);
                };
                self.start_data_dash(seat as usize, inv);
            }
            (
                Payload::Launch,
                BasicEffect::ModifyStat {
                    stat: StatChange::DecayingMoveSpeed,
                    ..
                },
            ) => {
                let t = self.tick();
                self.s.effects.decaying(
                    inv.owner,
                    &mut self.s.units[inv.owner],
                    inv.owner,
                    t,
                    Status::Haste,
                    rule.stat(inv.key.rank),
                    rule.duration_at(inv.key.rank),
                )
            }
            _ => return Err(Reject::InvalidConfig),
        }
        Ok(())
    }

    fn execute_field(&mut self, m: Message) -> Result<(), Reject> {
        let mut inv = m.source;
        let def = inv.read(&self.rules);
        let rule = &def.effects[m.rule as usize];
        let op = &rule.basic_effects[m.operation as usize];
        match (m.payload, op) {
            (Payload::Create { at, burst }, BasicEffect::CreateArea(zone)) => {
                inv.producer = Some(m.rule);
                let t = self.tick();
                let until = if burst { t } else { t + ms(zone.life_ms(def)) };
                self.s.magic.areas.push(Area {
                    spell: inv,
                    point: at,
                    start: t,
                    until,
                    pulses: zone.pulses(t, def),
                    manual: burst,
                });
                self.route_ops(
                    inv,
                    Trigger::OnAreaStart,
                    Payload::Sight { at, until },
                    None,
                );
            }
            (
                Payload::Sight { at, until },
                BasicEffect::Vision {
                    radius: Some(radius),
                    ..
                },
            ) => {
                self.s.zones.push(Zone {
                    area_cast: Some(inv.cast),
                    center: at,
                    until,
                    radius: *radius,
                    owner: inv.owner,
                    kind: ZoneKind::Sight,
                });
            }
            _ => return Err(Reject::InvalidConfig),
        }
        Ok(())
    }

    fn execute_contact(&mut self, m: Message, hits: &mut Vec<Impact>) -> Result<(), Reject> {
        let inv = m.source;
        let def = inv.read(&self.rules);
        let rule = &def.effects[m.rule as usize];
        let op = &rule.basic_effects[m.operation as usize];
        let mut scale = 1.;
        if let Payload::Contact { start, .. } = m.payload
            && let Some(id) = def.index.as_ref().unwrap().rules[m.rule as usize].ramp_from
            && let Some(ramp) = &def.ramp
        {
            debug_assert_eq!(Some(id), inv.producer);
            scale = ramp.min
                + (ramp.max - ramp.min)
                    * (f64::from(elapsed_ms(m.tick - start)) / f64::from(ramp.ramp_ms)).min(1.);
        }
        match (m.payload, op) {
            (
                Payload::Contact { target, .. },
                BasicEffect::ModifyStat {
                    stat: StatChange::ArmorReduction,
                    ..
                },
            ) => {
                let u = &mut self.s.units[target];
                self.s.effects.apply(
                    target,
                    u,
                    inv.owner,
                    m.tick,
                    Status::Shred,
                    m.tick + rule.duration_at(inv.key.rank),
                    rule.stat(inv.key.rank),
                );
            }
            (
                Payload::Contact { .. },
                BasicEffect::ModifyStat {
                    stat: StatChange::AttackSpeedReduction,
                    ..
                },
            ) => {
                // Apply on the resolved hit only if control was eligible.
            }
            (
                Payload::Contact { target, until, .. },
                BasicEffect::Control {
                    kind: ControlKind::Silence,
                    ..
                },
            ) if m.trigger == Trigger::WhileInsideArea => {
                let u = &mut self.s.units[target];
                if u.immune_until <= m.tick && u.magic_shield <= 0. {
                    self.s.effects.apply(
                        target,
                        u,
                        inv.owner,
                        m.tick,
                        Status::AreaSilence,
                        until,
                        0.,
                    );
                }
            }
            (
                Payload::Contact { target, .. },
                BasicEffect::RemoveShields {
                    before_damage: true,
                    ..
                },
            ) => {
                let u = &mut self.s.units[target];
                self.s
                    .effects
                    .clear(target, u, Status::Shield, None, m.tick);
                self.s
                    .effects
                    .clear(target, u, Status::MagicShield, None, m.tick);
                self.s
                    .effects
                    .clear(target, u, Status::MagicOnly, None, m.tick);
                u.overheal = 0.;
                u.stone = 0.;
            }
            (
                Payload::Contact { .. },
                BasicEffect::Control {
                    kind:
                        ControlKind::Stun
                        | ControlKind::KnockDown
                        | ControlKind::Root
                        | ControlKind::Silence
                        | ControlKind::KnockUp,
                    ..
                },
            ) => {
                // The matching damage contact applies these after block eligibility is known.
            }
            (
                Payload::Contact { target, .. },
                BasicEffect::ModifyStat {
                    stat: StatChange::Slow,
                    ..
                },
            ) => {
                let u = &mut self.s.units[target];
                if u.magic_until <= m.tick || u.magic_shield <= 0. {
                    self.s.effects.slow(
                        target,
                        u,
                        inv.owner,
                        m.tick,
                        rule.stat(inv.key.rank) * scale,
                        rule.duration_at(inv.key.rank),
                        SlowCurve::Constant,
                    );
                }
            }
            (Payload::Contact { target, .. }, BasicEffect::Displace(push)) => {
                let Some((distance, speed)) = push.distance.zip(push.speed) else {
                    return Err(Reject::InvalidConfig);
                };
                let start = self.s.units[target].pos;
                let dir = (start - inv.point).unit();
                self.push_unit(
                    inv.owner,
                    target,
                    start + dir * distance,
                    at(distance / speed),
                );
            }
            (Payload::Contact { target, .. }, BasicEffect::Damage { .. }) => {
                let u = &self.s.units[target];
                let mut amount = rule.damage(Inputs {
                    minion: u.kind.minion(),
                    max_hp: u.max_hp,
                    missing_fraction: 1. - u.hp / u.max_hp,
                    missing_hp: u.max_hp - u.hp,
                    counter: u32::from(inv.precast_stacks),
                    level: self.s.units[inv.owner]
                        .seat
                        .map_or(1, |i| self.s.heroes[i as usize].level),
                    monster: u.kind == Kind::Monster,
                    ..inv.inputs()
                });
                amount *= scale;
                if let BasicEffect::Damage {
                    policy: Some(p), ..
                } = op
                    && let Some(rate) = p.cap_per_second
                    && m.trigger == Trigger::OnAreaPulse
                    && let Some(zone) = inv.read(&self.rules).area()
                {
                    // Scale by authored time, never by rounded tick length.
                    amount = amount.min(rate * f64::from(zone.interval_ms) / 1000.);
                }
                if let BasicEffect::Damage {
                    policy: Some(policy),
                    ..
                } = op
                    && let Some(b) = &policy.bonus_per_stack
                {
                    amount += f64::from(inv.precast_stacks)
                        * (b.by_rank[inv.key.rank as usize - 1]
                            + b.ap * inv.ap
                            + b.max_mana * inv.max_mana)
                }
                let mut hit = inv.impact(target, amount, rule.damage_school().into());
                hit.contact_event = Some(m.trigger);
                hit.cause = inv.path.child();
                // A real end explosion and its last pulse are separate hits.
                // Each still has one claim per cast, tick and target life.
                let cast = inv.cast;
                let due = m.tick;
                hit.window = Some(if m.trigger == Trigger::OnAreaPulse {
                    hit.area = true;
                    hit_history::Window::AreaPulse { cast, due }
                } else {
                    hit_history::Window::Area { cast, due }
                });
                hits.push(hit);
            }
            _ => return Err(Reject::InvalidConfig),
        }
        Ok(())
    }

    pub(crate) fn flush_launch(&mut self) {
        if let Err(err) = self.flush_ops(Stage::Launch, &mut Vec::new()) {
            self.dispatch.fault = Some(err)
        }
    }
    pub(crate) fn dispatch_entry(
        &mut self,
        inv: Invocation,
        event: Trigger,
        hits: &mut Vec<Impact>,
    ) {
        #[cfg(test)]
        self.dispatch.entries.push(event);
        self.route_ops(
            Invocation {
                producer: None,
                ..inv
            },
            event,
            Payload::Launch,
            None,
        );
        if let Err(err) = self.flush_ops(Stage::Launch, hits) {
            self.dispatch.fault = Some(err)
        }
    }
}
