//! World-owned timed state. The target index owns the instances. Unit contains
//! only the derived values read on the hot path. Marks and periodic payloads
//! have separate columns so ticking damage never visits movement modifiers.
use crate::{periodic::Periodic, spellbook::Mark, state::Unit, *};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Status {
    Stun,
    Root,
    Silence,
    Slow,
    Reduction,
    Shield,
    MagicShield,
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

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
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
    pub boost_until: u32,
    pub fading: bool,
    origin: Option<Point>,
}

impl EffectInstance {
    fn magnitude(&self) -> f64 {
        self.amount * f64::from(self.shared.map_or(1, |s| s.count))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct EffectSystem {
    serial: u64,
    timed: BTreeMap<EntityId, Vec<EffectInstance>>,
    pub marks: BTreeMap<EntityId, Vec<Mark>>,
    pub periodic: Vec<Periodic>,
}

impl EffectSystem {
    pub fn allocate(&mut self) -> u64 {
        self.serial += 1;
        self.serial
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
    fn refresh(u: &mut Unit, list: &[EffectInstance], kind: Status) {
        let entries = list.iter().filter(|e| e.kind == kind && e.life == u.life);
        match kind {
            Root => u.root = entries.map(|e| e.until).max().unwrap_or(0),
            Silence => u.silence = entries.map(|e| e.until).max().unwrap_or(0),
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
            Wounds => u.wounds = entries.map(|e| e.until).max().unwrap_or(0),
            Shield | MagicShield => {
                let mut capacity = 0.;
                let mut end = 0;
                for e in entries {
                    capacity += e.amount;
                    end = end.max(e.until)
                }
                if kind == Shield {
                    u.shield = capacity;
                    u.shield_until = end
                } else {
                    u.magic_shield = capacity;
                    u.magic_until = end
                }
            }
            Slow | Reduction | Shred | Haste | Tenacity | Carve => {
                let strongest = entries.max_by(|a, b| {
                    a.magnitude()
                        .total_cmp(&b.magnitude())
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
                        u.slow_decay = strongest.map_or(0, |e| e.boost_until);
                        u.fading_slow = strongest
                            .filter(|e| e.fading)
                            .map(|e| (e.start, e.until, e.amount));
                    }
                    Haste => {
                        u.haste = value;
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
                id: 0,
                source,
                life: u.life,
                kind: rule.kind,
                start: t,
                until: t + rule.duration,
                amount: rule.per_stack,
                shared: Some(SharedStacks {
                    count: 1,
                    limit: rule.limit,
                }),
                decay: 0.,
                boost_until: 0,
                fading: false,
                origin: None,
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
            EffectInstance {
                id: 0,
                shared: None,
                source,
                life: u.life,
                kind,
                start: t,
                until,
                amount,
                decay: 0.,
                boost_until: 0,
                fading: false,
                origin: None,
            },
        )
    }
    fn add(&mut self, target: EntityId, u: &mut Unit, mut e: EffectInstance) {
        if e.until <= e.start || !u.alive() {
            return;
        }
        let list = self.timed.entry(target).or_default();
        let kind = e.kind;
        if let Some(old) = list.iter_mut().find(|v| {
            if v.life != e.life || v.kind != kind || v.until <= e.start {
                return false;
            }
            // The outer map already selects the target. A shared stack
            // matches even if the next application comes from another ally.
            match (v.shared, e.shared) {
                (Some(_), Some(_)) => true,
                (None, None) => match kind {
                    Root | Stun | Silence | Shield | Charm | Fear => false,
                    MagicShield => true,
                    Slow | Haste => {
                        v.source == e.source && v.amount == e.amount && v.decay == e.decay
                    }
                    _ => v.source == e.source,
                },
                _ => false,
            }
        }) {
            e.id = old.id;
            if let (Some(next), Some(previous)) = (&mut e.shared, old.shared) {
                next.count = previous.count.saturating_add(1).min(next.limit);
                e.start = old.start;
            }
            if matches!(kind, Slow | Haste | Immune | Wounds | SlowImmune) {
                e.until = e.until.max(old.until);
                e.boost_until = e.boost_until.max(old.boost_until);
            }
            *old = e;
        } else {
            self.serial += 1;
            e.id = self.serial;
            list.push(e);
        }
        Self::refresh(u, list, kind);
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
        boost_until: u32,
        fading: bool,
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
                id: 0,
                shared: None,
                source,
                life: u.life,
                kind: Slow,
                start: t,
                until: t + u.control(t, ticks),
                amount,
                decay: 0.,
                boost_until,
                fading,
                origin: None,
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
                id: 0,
                shared: None,
                source,
                life: u.life,
                kind: Fear,
                start: t,
                until,
                amount: 0.,
                decay: 0.,
                boost_until: 0,
                fading: false,
                origin: Some(center),
            },
        );
    }
    pub fn clear(
        &mut self,
        target: EntityId,
        u: &mut Unit,
        kind: Status,
        source: Option<EntityId>,
    ) {
        let list = self.timed.get_mut(&target);
        if let Some(list) = list {
            // A source-specific dispel cannot remove other holders' shared stacks.
            list.retain(|e| {
                e.kind != kind || source.is_some_and(|s| e.shared.is_some() || s != e.source)
            });
            Self::refresh(u, list, kind);
            if list.is_empty() {
                self.timed.remove(&target);
            }
        } else {
            Self::refresh(u, &[], kind);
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
                id: 0,
                shared: None,
                source,
                life: u.life,
                kind,
                start: t,
                until: t + ticks,
                amount,
                decay: amount / ticks.max(1) as f64,
                boost_until: 0,
                fading: false,
                origin: None,
            },
        )
    }
    // Spend the shortest remaining shield first. Other grants keep their own clocks.
    pub fn spend(&mut self, target: EntityId, u: &mut Unit, kind: Status, left: f64) {
        let Some(list) = self.timed.get_mut(&target) else {
            return;
        };
        let mut cost = if kind == Shield {
            u.shield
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
        list.retain(|e| e.kind != kind || e.amount > 0.);
        Self::refresh(u, list, kind);
    }
    pub fn upkeep(&mut self, t: u32, units: &mut Pool<Unit>) {
        self.timed.retain(|&target, list| {
            let Some(u) = units.get_mut(target) else {
                return false;
            };
            let mut dirty = 0u32;
            list.retain_mut(|e| {
                let mut keep = e.life == u.life && u.alive() && e.until > t;
                if keep && e.decay > 0. && t > e.start {
                    e.amount = (e.amount - e.decay).max(0.);
                    keep = e.amount > 0.;
                }
                if !keep || e.decay > 0. {
                    dirty |= 1 << e.kind as u8;
                }
                keep
            });
            if dirty != 0 {
                for kind in [
                    Stun,
                    Root,
                    Silence,
                    Slow,
                    Reduction,
                    Shield,
                    MagicShield,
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
                        Self::refresh(u, list, kind);
                    }
                }
            }
            !list.is_empty()
        });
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
        self.timed.values().flatten().all(|e| {
            valid(e.id, e.start, e.until)
                && e.shared.is_none_or(|s| s.count > 0 && s.count <= s.limit)
                && e.amount.is_finite()
                && e.decay.is_finite()
                && e.amount >= 0.
                && e.decay >= 0.
        }) && self.marks.iter().all(|(id, list)| {
            list.iter().all(|m| {
                m.target == *id
                    && valid(m.id, m.start, m.until)
                    && m.amount.is_finite()
                    && m.stacks > 0
            })
        }) && self
            .periodic
            .iter()
            .all(|p| p.valid() && valid(p.id, p.start, p.schedule.end()))
    }
}
