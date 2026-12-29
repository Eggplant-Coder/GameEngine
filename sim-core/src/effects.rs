//! World-owned timed state. The target index owns the instances. Unit contains
//! only the derived values read on the hot path. Marks and periodic payloads
//! have separate columns so ticking damage never visits movement modifiers.
use crate::{
    definitions::{EndReason, Reapply},
    periodic::Periodic,
    spellbook::{Invocation, Mark},
    state::Unit,
    *,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Status {
    Stun,
    Root,
    Silence,
    AreaSilence,
    AttackSpeed,
    Cripple,
    StolenSpeed,
    Slow,
    Reduction,
    Shield,
    MagicShield,
    MagicOnly,
    Shred,
    Haste,
    Tenacity,
    Immune,
    SlowImmune,
    Untargetable,
    Wounds,
    Charm,
    Fear,
    Carve,
}
use Status::*;

/// One contribution refreshes the deadline of the whole target stack.
/// The caller controls eligibility and any per-source trigger cooldown.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SharedStackRule {
    pub kind: Status,
    pub limit: u8,
    pub duration: u32,
    pub per_stack: f64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct SharedStacks {
    count: u8,
    limit: u8,
}

/// How a slow changes between application and expiry. The unit caches the
/// current winner. EffectSystem retains the other sources for later fallback.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub(crate) enum SlowCurve {
    #[default]
    Constant,
    Linear {
        start: u32,
        span: u32,
        to: f64,
    },
    Fading {
        start: u32,
    },
    Amplified {
        until: u32,
        ticks: u32,
        multiplier: f64,
    },
}
impl SlowCurve {
    pub(crate) fn strength(self, amount: f64, now: u32, end: u32) -> f64 {
        match self {
            Self::Constant => amount,
            Self::Linear { start, span, to } => {
                let passed = elapsed_ms(now.saturating_sub(start));
                if passed >= span {
                    to
                } else {
                    amount + (to - amount) * f64::from(passed) / f64::from(span)
                }
            }
            Self::Fading { start } => {
                amount * f64::from(end.saturating_sub(now))
                    / f64::from(end.saturating_sub(start).max(1))
            }
            Self::Amplified {
                until,
                ticks,
                multiplier,
            } => {
                let remaining = f64::from(until.saturating_sub(now).min(ticks)) / f64::from(ticks);
                (amount * (1. + (multiplier - 1.) * remaining)).min(1.)
            }
        }
    }

    fn boosted_until(self) -> u32 {
        if let Self::Amplified { until, .. } = self {
            until
        } else {
            0
        }
    }

    pub(crate) fn valid(self, now: u32) -> bool {
        match self {
            Self::Constant => true,
            Self::Linear { start, span, to } => {
                start <= now && span > 0 && to.is_finite() && to >= 0.
            }
            Self::Fading { start } => start <= now,
            Self::Amplified {
                until,
                ticks,
                multiplier,
            } => {
                ticks > 0
                    && until >= ticks
                    && until - ticks <= now
                    && multiplier.is_finite()
                    && multiplier >= 1.
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct EffectInstance {
    pub id: u64,
    // For shared stacks this identifies the last contributor, not an owner.
    pub source: EntityId,
    shared: Option<SharedStacks>,
    pub life: u32,
    pub kind: Status,
    pub start: u32,
    pub until: u32,
    pub amount: f64,
    pub decay: f64,
    curve: SlowCurve,
    origin: Option<Point>,
    // Only the two passes of this particular returning shield may refresh each other.
    flight: Option<EntityId>,
    // Only producers with an actual end listener retain their cast snapshot.
    pub(crate) on_end: Option<Box<Invocation>>,
}

/// An observed termination awaiting dispatch, never a second deadline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct EffectEnd {
    pub id: u64,
    pub target: EntityId,
    pub life: u32,
    pub kind: Status,
    pub reason: EndReason,
    pub inv: Invocation,
}

impl EffectInstance {
    // Serial allocation and refresh belong to add(), after eligibility checks.
    fn new(source: EntityId, life: u32, kind: Status, start: u32, until: u32, amount: f64) -> Self {
        Self {
            id: 0,
            source,
            life,
            kind,
            start,
            until,
            amount,
            shared: None,
            flight: None,
            origin: None,
            decay: 0.,
            curve: SlowCurve::Constant,
            on_end: None,
        }
    }

    fn finish(&mut self, target: EntityId, reason: EndReason, out: &mut Vec<EffectEnd>) {
        if let Some(inv) = self.on_end.take() {
            out.push(EffectEnd {
                id: self.id,
                target,
                life: self.life,
                kind: self.kind,
                reason,
                inv: *inv,
            });
        }
    }
    fn same_binding(&self, other: &Self) -> bool {
        match (&self.on_end, &other.on_end) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a.owner == b.owner
                    && a.owner_life == b.owner_life
                    && a.key.champion == b.key.champion
                    && a.key.slot == b.key.slot
                    && a.producer == b.producer
            }
            _ => false,
        }
    }
    fn magnitude(&self) -> f64 {
        self.amount * f64::from(self.shared.map_or(1, |s| s.count))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct EffectSystem {
    pub(crate) serial: u64,
    pub(crate) area_silence: bool,
    pub(crate) timed: BTreeMap<EntityId, Vec<EffectInstance>>,
    pub marks: BTreeMap<EntityId, Vec<Mark>>,
    pub periodic: Vec<Periodic>,
    pub(crate) ended: Vec<EffectEnd>,
    // At most one queued potion timeline per hero. Indexing by seat avoids
    // allocating or scanning an entity map during upkeep.
    pub potions: [Option<PulseSchedule>; SEATS],
}

impl EffectSystem {
    pub fn use_regeneration(&mut self, seat: usize, t: u32, def: &EffectDefinition) {
        if let Some(clock) = &mut self.potions[seat] {
            clock.extend_ms(def.duration_ms);
        } else {
            self.potions[seat] = Some(PulseSchedule::from_ms(
                t,
                def.first_pulse_ms(),
                def.interval_ms,
                def.duration_ms,
            ));
        }
    }
    pub fn allocate(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }
    pub fn personal_shield(&self, id: EntityId, u: &Unit, t: u32) -> bool {
        self.timed.get(&id).is_some_and(|list| {
            list.iter().any(|e| {
                e.kind == Shield
                    && e.source == id
                    && e.life == u.life
                    && e.amount > 0.
                    && e.until > t
                    && e.until == u32::MAX
            })
        })
    }
    pub fn marks_on(&self, id: EntityId) -> &[Mark] {
        self.marks.get(&id).map_or(&[], Vec::as_slice)
    }
    pub fn take_mark(&mut self, id: EntityId, index: usize) -> Mark {
        let list = self.marks.get_mut(&id).unwrap();
        let m = list.remove(index);
        if list.is_empty() {
            self.marks.remove(&id);
        }
        m
    }
    pub fn write_mark(&mut self, mut value: Mark, index: Option<usize>) {
        if let Some(i) = index {
            let old = &mut self.marks.get_mut(&value.target).unwrap()[i];
            value.id = old.id;
            value.start = old.start;
            *old = value;
        } else {
            value.id = self.allocate();
            self.marks.entry(value.target).or_default().push(value);
        }
    }
    fn refresh(u: &mut Unit, list: &[EffectInstance], kind: Status, t: u32) {
        let entries = list.iter().filter(|e| e.kind == kind && e.life == u.life);
        match kind {
            Root => u.root = entries.map(|e| e.until).max().unwrap_or(0),
            Silence | AreaSilence => {
                u.silence = list
                    .iter()
                    .filter(|e| matches!(e.kind, Silence | AreaSilence) && e.life == u.life)
                    .map(|e| e.until)
                    .max()
                    .unwrap_or(0)
            }
            AttackSpeed => u.bonus_attack_speed = entries.map(|e| e.amount).fold(0., f64::max),
            StolenSpeed => u.stolen_speed = entries.map(|e| e.amount).fold(0., f64::max),
            Cripple => {
                let next = entries
                    .map(|e| e.curve.strength(e.amount, t, e.until))
                    .fold(0., f64::max);
                let ratio = (1. - next) / (1. - u.cripple);
                u.attack_speed *= ratio;
                u.windup /= ratio;
                u.cripple = next;
            }
            Stun | Charm | Fear => {
                u.stunned = list
                    .iter()
                    .filter(|e| e.life == u.life && matches!(e.kind, Stun | Charm | Fear))
                    .map(|e| e.until)
                    .max()
                    .unwrap_or(0);
                if kind == Charm {
                    u.charm = entries.max_by_key(|e| e.id).map(|e| (e.source, e.until));
                } else if kind == Fear {
                    u.fear = entries
                        .max_by_key(|e| e.id)
                        .and_then(|e| Some((e.origin?, e.until)));
                }
            }
            Immune => u.immune_until = entries.map(|e| e.until).max().unwrap_or(0),
            Untargetable => u.untargetable = entries.map(|e| e.until).max().unwrap_or(0),
            SlowImmune => u.slow_immune = entries.map(|e| e.until).max().unwrap_or(0),
            Wounds => {
                let strongest = entries
                    .max_by(|a, b| a.amount.total_cmp(&b.amount).then(a.until.cmp(&b.until)));
                u.wounds = strongest.map_or(0, |e| e.until);
                u.healing_reduction = strongest.map_or(0., |e| e.amount);
            }
            Shield | MagicShield | MagicOnly => {
                let mut capacity = 0.;
                let mut end = 0;
                for e in entries {
                    capacity += e.amount;
                    end = end.max(e.until)
                }
                if kind == Shield {
                    u.shield = capacity;
                    u.shield_until = end
                } else if kind == MagicOnly {
                    u.magic_only = capacity;
                    u.magic_only_until = end;
                } else {
                    u.magic_shield = capacity;
                    u.magic_until = end
                }
            }
            Slow | Reduction | Shred | Haste | Tenacity | Carve => {
                let strength = |e: &EffectInstance| e.curve.strength(e.magnitude(), t, e.until);
                let strongest = entries.max_by(|a, b| {
                    strength(a)
                        .total_cmp(&strength(b))
                        .then(a.until.cmp(&b.until))
                });
                let (value, end) = strongest.map_or((0., 0), |e| (e.magnitude(), e.until));
                match kind {
                    Carve => {
                        u.carve_reduction = value;
                        u.carve_until = end;
                    }
                    Slow => {
                        u.slow = value;
                        u.slow_until = end;
                        u.slow_curve = strongest.map_or(SlowCurve::Constant, |e| e.curve);
                    }
                    Haste => {
                        u.haste = strongest.map_or(0., strength);
                        u.haste_until = end;
                    }
                    Tenacity => {
                        u.tenacity = value;
                        u.tenacity_until = end;
                    }
                    Reduction => {
                        u.reduction = value;
                        u.reduced_until = end
                    }
                    _ => {
                        u.shred = value;
                        u.shred_until = end
                    }
                }
            }
        }
    }
    pub fn stack_on_target(
        &mut self,
        target: EntityId,
        u: &mut Unit,
        source: EntityId,
        t: u32,
        rule: SharedStackRule,
    ) {
        debug_assert!(rule.limit > 0);
        self.add(
            target,
            u,
            EffectInstance {
                shared: Some(SharedStacks {
                    count: 1,
                    limit: rule.limit,
                }),
                ..EffectInstance::new(
                    source,
                    u.life,
                    rule.kind,
                    t,
                    t + rule.duration,
                    rule.per_stack,
                )
            },
        );
    }
    // Independent control windows. Other per-source modifiers refresh in place.
    #[allow(clippy::too_many_arguments)]
    pub fn apply(
        &mut self,
        target: EntityId,
        u: &mut Unit,
        source: EntityId,
        t: u32,
        kind: Status,
        until: u32,
        amount: f64,
    ) {
        self.add(
            target,
            u,
            EffectInstance::new(source, u.life, kind, t, until, amount),
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn linear(
        &mut self,
        id: EntityId,
        u: &mut Unit,
        source: EntityId,
        kind: Status,
        start: u32,
        until: u32,
        amount: f64,
        span: u32,
        to: f64,
    ) {
        self.add(
            id,
            u,
            EffectInstance {
                curve: SlowCurve::Linear { start, span, to },
                ..EffectInstance::new(source, u.life, kind, start, until, amount)
            },
        );
    }
    pub fn grant_flying_shield(
        &mut self,
        target: EntityId,
        u: &mut Unit,
        t: u32,
        hit: &crate::combat::Impact,
    ) {
        let until = t + hit.shield_ticks;
        let flight = match hit.window {
            Some(crate::hit_history::Window::Flight { projectile, .. }) => Some(projectile),
            _ => None,
        };
        if let Some(id) = flight
            && let Some(list) = self.timed.get_mut(&target)
        {
            for prior in list.iter_mut().filter(|e| {
                e.kind == Shield
                    && e.source == hit.owner
                    && e.flight == Some(id)
                    && e.life == u.life
                    && e.until > t
            }) {
                prior.until = prior.until.max(until);
            }
        }
        self.add(
            target,
            u,
            EffectInstance {
                flight,
                ..EffectInstance::new(hit.owner, u.life, Shield, t, until, hit.damage)
            },
        );
    }
    /// Synchronize timed rows and their cache when a skill extends its own buffs.
    pub fn extend_self(
        &mut self,
        id: EntityId,
        u: &mut Unit,
        until: u32,
        kinds: &[Status],
        t: u32,
    ) {
        let Some(list) = self.timed.get_mut(&id) else {
            return;
        };
        for &kind in kinds {
            for e in list
                .iter_mut()
                .filter(|e| e.kind == kind && e.source == id && e.life == u.life)
            {
                e.until = e.until.max(until);
            }
            Self::refresh(u, list, kind, t);
        }
    }
    // Both the live executor and snapshot validator resolve the authored stat.
    pub(crate) fn owner_modifier(stat: StatChange) -> Option<Status> {
        match stat {
            StatChange::AttackSpeed => Some(AttackSpeed),
            StatChange::DamageReduction => Some(Reduction),
            StatChange::MoveSpeed | StatChange::DecayingMoveSpeed => Some(Haste),
            _ => None,
        }
    }
    pub(crate) fn apply_modifier(
        &mut self,
        u: &mut Unit,
        inv: Invocation,
        def: &Ability,
        t: u32,
    ) -> Result<Status, Reject> {
        let rule = &def.effects[inv.producer.ok_or(Reject::InvalidConfig)? as usize];
        let Some(BasicEffect::ModifyStat { stat, scaling, .. }) = rule.basic_effects.first() else {
            return Err(Reject::InvalidConfig);
        };
        let kind = Self::owner_modifier(*stat).ok_or(Reject::InvalidConfig)?;
        let duration = rule.duration_at(inv.key.rank);
        let mut e = EffectInstance::new(
            inv.owner,
            u.life,
            kind,
            t,
            t + duration,
            rule.stat(inv.key.rank),
        );
        match stat {
            StatChange::DamageReduction => {
                e.amount = (e.amount
                    + inv.ap * scaling.as_ref().and_then(|s| s.ap_ratio).unwrap_or(0.))
                .min(1.);
            }
            StatChange::MoveSpeed => {
                let (span, to) = scaling
                    .as_ref()
                    .and_then(|s| s.linear_decay_ms.zip(s.decay_to))
                    .ok_or(Reject::InvalidConfig)?;
                e.curve = SlowCurve::Linear { start: t, span, to };
            }
            StatChange::DecayingMoveSpeed => e.decay = e.amount / duration.max(1) as f64,
            _ => {}
        }
        if def
            .listeners(inv.producer, &[Trigger::OnEffectEnd])
            .next()
            .is_some()
        {
            e.on_end = Some(Box::new(inv));
            self.insert(
                inv.owner,
                u,
                e,
                Some(rule.stacking.ok_or(Reject::InvalidConfig)?),
            );
        } else {
            self.add(inv.owner, u, e);
        }
        Ok(kind)
    }

    fn add(&mut self, target: EntityId, u: &mut Unit, e: EffectInstance) {
        self.insert(target, u, e, None);
    }
    fn insert(
        &mut self,
        target: EntityId,
        u: &mut Unit,
        mut e: EffectInstance,
        policy: Option<definitions::Stacking>,
    ) {
        if e.until <= e.start || !u.alive() {
            return;
        }
        self.area_silence |= e.kind == AreaSilence;
        let list = self.timed.entry(target).or_default();
        let kind = e.kind;
        let t = e.start;
        let reapply = policy.map_or(Reapply::Refresh, |p| p.on_reapply);
        if let Some(old) = list.iter_mut().find(|v| {
            if v.life != e.life || v.kind != kind || v.until <= e.start || !v.same_binding(&e) {
                return false;
            }
            if let Some(p) = policy {
                return p.scope != definitions::Scope::Independent;
            }
            // The outer map already selects the target. A shared stack
            // matches even if the next application comes from another ally.
            match (v.shared, e.shared) {
                (Some(_), Some(_)) => true,
                (None, None) => match kind {
                    Root | Stun | Silence | Shield | Charm | Fear => false,
                    MagicShield => true,
                    Slow | Haste if matches!(e.curve, SlowCurve::Linear { .. }) => {
                        v.source == e.source
                    }
                    Slow | Haste => {
                        v.source == e.source && v.amount == e.amount && v.decay == e.decay
                    }
                    _ => v.source == e.source,
                },
                _ => false,
            }
        }) {
            if reapply == Reapply::Ignore {
                return;
            }
            if reapply == Reapply::NewInstance {
                // Single-instance policy: the old binding is retired before
                // installing the new one. Its notification owns the old cast.
                old.finish(target, EndReason::Replaced, &mut self.ended);
                self.serial += 1;
                e.id = self.serial;
                *old = e;
                Self::refresh(u, list, kind, t);
                return;
            }
            e.id = old.id;
            if let (Some(next), Some(previous)) = (&mut e.shared, old.shared) {
                next.count = previous.count.saturating_add(1).min(next.limit);
                e.start = old.start;
            }
            if matches!(kind, Slow | Haste | Immune | Wounds | SlowImmune) {
                e.until = e.until.max(old.until);
                if old.curve.boosted_until() > t
                    && old.curve.boosted_until() > e.curve.boosted_until()
                {
                    e.curve = old.curve;
                }
            }
            *old = e;
        } else {
            self.serial += 1;
            e.id = self.serial;
            list.push(e);
        }
        Self::refresh(u, list, kind, t);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn slow(
        &mut self,
        target: EntityId,
        u: &mut Unit,
        source: EntityId,
        t: u32,
        amount: f64,
        ticks: u32,
        curve: SlowCurve,
    ) {
        if amount <= 0.
            || u.slow_immune > t
            || u.immune_until > t
            || u.monster.is_some_and(|m| m.epic())
        {
            return;
        }
        self.add(
            target,
            u,
            EffectInstance {
                curve,
                ..EffectInstance::new(source, u.life, Slow, t, t + u.control(t, ticks), amount)
            },
        )
    }
    pub fn fear(
        &mut self,
        target: EntityId,
        u: &mut Unit,
        source: EntityId,
        t: u32,
        until: u32,
        center: Point,
    ) {
        self.add(
            target,
            u,
            EffectInstance {
                origin: Some(center),
                ..EffectInstance::new(source, u.life, Fear, t, until, 0.)
            },
        );
    }
    pub fn clear(
        &mut self,
        target: EntityId,
        u: &mut Unit,
        kind: Status,
        source: Option<EntityId>,
        t: u32,
    ) {
        let list = self.timed.get_mut(&target);
        if let Some(list) = list {
            // A source-specific dispel cannot remove other holders' shared stacks.
            list.retain_mut(|e| {
                let keep =
                    e.kind != kind || source.is_some_and(|s| e.shared.is_some() || s != e.source);
                if !keep {
                    e.finish(target, EndReason::Dispelled, &mut self.ended);
                }
                keep
            });
            Self::refresh(u, list, kind, t);
            if list.is_empty() {
                self.timed.remove(&target);
            }
        } else {
            Self::refresh(u, &[], kind, t);
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn decaying(
        &mut self,
        target: EntityId,
        u: &mut Unit,
        source: EntityId,
        t: u32,
        kind: Status,
        amount: f64,
        ticks: u32,
    ) {
        self.add(
            target,
            u,
            EffectInstance {
                decay: amount / ticks.max(1) as f64,
                ..EffectInstance::new(source, u.life, kind, t, t + ticks, amount)
            },
        )
    }
    // Spend the shortest remaining shield first. Other grants keep their own clocks.
    pub fn spend(&mut self, target: EntityId, u: &mut Unit, kind: Status, left: f64, t: u32) {
        let Some(list) = self.timed.get_mut(&target) else {
            return;
        };
        let mut cost = if kind == Shield {
            u.shield
        } else if kind == MagicOnly {
            u.magic_only
        } else {
            u.magic_shield
        } - left;
        if cost <= 0. {
            return;
        }
        while cost > 0. {
            let Some(e) = list
                .iter_mut()
                .filter(|e| e.kind == kind && e.amount > 0. && e.life == u.life)
                .min_by_key(|e| (e.until, e.id))
            else {
                break;
            };
            let debit = cost.min(e.amount);
            e.amount -= debit;
            cost -= debit;
        }
        list.retain_mut(|e| {
            let keep = e.kind != kind || e.amount > 0.;
            if !keep {
                e.finish(target, EndReason::Consumed, &mut self.ended);
            }
            keep
        });
        Self::refresh(u, list, kind, t);
        if list.is_empty() {
            self.timed.remove(&target);
        }
    }
    /// Remove the previous scan's area contributions without clearing
    /// ordinary silences. A fresh scan renews only actual occupants.
    pub fn begin_area_scan(&mut self, units: &mut Pool<Unit>, t: u32) {
        if !self.area_silence {
            return;
        }
        self.area_silence = false;
        self.timed.retain(|&id, list| {
            let before = list.len();
            list.retain(|e| e.kind != AreaSilence);
            if list.len() != before
                && let Some(u) = units.get_mut(id)
            {
                Self::refresh(u, list, AreaSilence, t)
            }
            !list.is_empty()
        });
    }
    pub fn upkeep(&mut self, t: u32, units: &mut Pool<Unit>) -> u16 {
        let mut stats_dirty = 0;
        self.timed.retain(|&target, list| {
            let Some(u) = units.get_mut(target) else {
                for e in list {
                    e.finish(target, EndReason::Death, &mut self.ended);
                }
                return false;
            };
            let mut dirty = 0u32;
            let mut slows = 0;
            let mut changing = false;
            list.retain_mut(|e| {
                let dead = e.life != u.life || !u.alive();
                let mut keep = !dead && e.until > t;
                if keep && e.decay > 0. && t > e.start {
                    e.amount = (e.amount - e.decay).max(0.);
                    keep = e.amount > 0.;
                }
                if !keep {
                    let reason = if dead {
                        EndReason::Death
                    } else if t >= e.until {
                        EndReason::Expired
                    } else {
                        EndReason::Consumed
                    };
                    e.finish(target, reason, &mut self.ended);
                }
                if keep && e.kind == Slow {
                    slows += 1;
                    changing |= match e.curve {
                        SlowCurve::Constant => false,
                        SlowCurve::Fading { .. } | SlowCurve::Linear { .. } => true,
                        SlowCurve::Amplified { until, .. } => t <= until,
                    };
                }
                if !keep
                    || e.decay > 0.
                    || (matches!(e.kind, Haste | Cripple)
                        && matches!(e.curve, SlowCurve::Linear { .. }))
                {
                    dirty |= 1 << e.kind as u8;
                }
                keep
            });
            // A fading slow can become weaker than another active source.
            if changing && slows > 1 {
                dirty |= 1 << Slow as u8;
            }
            if dirty != 0 {
                for kind in [
                    Stun,
                    Root,
                    Silence,
                    AreaSilence,
                    AttackSpeed,
                    Cripple,
                    StolenSpeed,
                    Slow,
                    Reduction,
                    Shield,
                    MagicShield,
                    MagicOnly,
                    Shred,
                    Haste,
                    Tenacity,
                    Immune,
                    SlowImmune,
                    Untargetable,
                    Wounds,
                    Charm,
                    Fear,
                    Carve,
                ] {
                    if dirty & (1 << kind as u8) != 0 {
                        Self::refresh(u, list, kind, t);
                        if kind == AttackSpeed
                            && let Some(i) = u.seat
                        {
                            stats_dirty |= 1u16 << i;
                        }
                    }
                }
            }
            !list.is_empty()
        });
        stats_dirty
    }
    // Validate a derived cache only on trusted snapshot import. At the
    // boundary t == until, the next upkeep has not retired the old row yet.
    pub fn valid_carve(&self, id: EntityId, u: &Unit, rule: SharedStackRule) -> bool {
        let mut active = self
            .timed
            .get(&id)
            .into_iter()
            .flatten()
            .filter(|effect| effect.kind == Carve && effect.life == u.life);
        let Some(effect) = active.next() else {
            return u.carve_until == 0 && u.carve_reduction == 0.;
        };
        active.next().is_none()
            && effect.shared.is_some_and(|s| s.limit == rule.limit)
            && effect.amount == rule.per_stack
            && u.carve_reduction == effect.magnitude()
            && u.carve_until == effect.until
    }
    pub fn valid(&self, t: u32) -> bool {
        let mut ids = std::collections::BTreeSet::new();
        let mut valid = |id, start, end| {
            id > 0 && id <= self.serial && ids.insert(id) && start <= t && start <= end
        };
        self.potions
            .iter()
            .flatten()
            .all(|p| p.valid() && p.repeating() && p.end() >= t)
            && self.ended.iter().all(|e| valid(e.id, t, t))
            && self.timed.values().flatten().all(|e| {
                valid(e.id, e.start, e.until)
                    && e.shared.is_none_or(|s| s.count > 0 && s.count <= s.limit)
                    && e.curve.valid(t)
                    && (e.kind == Slow
                        || e.curve == SlowCurve::Constant
                        || (matches!(e.kind, Haste | Cripple)
                            && matches!(e.curve, SlowCurve::Linear { .. })))
                    && (e.kind != Wounds || e.amount <= 1.)
                    && e.amount.is_finite()
                    && e.decay.is_finite()
                    && e.amount >= 0.
                    && e.decay >= 0.
            })
            && self.marks.iter().all(|(id, list)| {
                list.iter().all(|m| {
                    m.target == *id
                        && valid(m.id, m.start, m.until)
                        && m.amount.is_finite()
                        // An attached charge starts empty. State::consistent
                        // checks its caster, target and detonation policy.
                        && (m.stacks > 0 || matches!(m.kind, spellbook::MarkKind::Attached { .. }))
                })
            })
            && self
                .periodic
                .iter()
                .all(|p| p.valid() && valid(p.id, p.start, p.schedule.end()))
    }
}
