//! Typed authoring gate for submitted kits not registered on the wire.
//! This stage certifies data and graph integrity, not playable status.
//! Every live slot must additionally pass its execution contract.
use crate::{
    catalog::{Catalog, Kit, TargetType},
    clock::TICK_MS,
    definitions::*,
    graph::EventIndex,
};
use std::collections::BTreeSet;

fn levels_ok(levels: &[u8]) -> bool {
    levels.first() == Some(&1)
        && levels.last().is_some_and(|level| *level <= 18)
        && levels.windows(2).all(|pair| pair[0] < pair[1])
}

fn valid_scale(f: &Formula, ranks: usize, levels: &[u8]) -> bool {
    if levels.is_empty() {
        return f.valid(ranks);
    }
    levels_ok(levels)
        && f.valid(levels.len())
        && [&f.ad_by_rank, &f.ap_by_rank, &f.max_hp_by_rank, &f.by_rank]
            .iter()
            .all(|v| v.is_empty() || v.len() == levels.len())
}

fn valid_projectile(p: &ProjectileSpec) -> bool {
    let FlightMode::Piercing(ref spec) = p.mode else {
        return true;
    };
    let samples = &spec.width_by_bonus_size;
    p.trajectory == Trajectory::Linear
        && p.speed.is_some()
        && p.range.is_some()
        && spec.width.is_some() == samples.is_empty()
        && spec.width.is_none_or(|n| n > 0.)
        && spec.origin_offset.is_none_or(|n| n >= 0.)
        && spec.close_radius.is_none_or(|n| n > 0.)
        && samples
            .windows(2)
            .all(|pair| pair[0].bonus_size < pair[1].bonus_size)
        && samples
            .iter()
            .all(|s| s.width > 0. && s.bonus_size >= 0. && s.tolerance.is_none_or(|x| x >= 0.))
}

pub fn validate(kits: &[Kit], live: &Catalog) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for k in kits {
        if !seen.insert(&k.key)
            || live.kits.iter().any(|p| p.key == k.key)
            || !k.source.verified()
            || !live.champions.iter().any(|s| {
                s.key == k.key
                    && s.source.page_id == k.source.page_id
                    && s.source.revision == k.source.revision
            })
        {
            return Err(format!("reserve key/source conflict: {}", k.key));
        }
        let has_spell = |name: &str| k.spells.iter().any(|a| a.name == name);
        let mut marks = BTreeSet::new();
        let mut counters = BTreeSet::new();
        for op in k
            .spells
            .iter()
            .flat_map(|s| &s.effects)
            .flat_map(|d| &d.basic_effects)
        {
            match op {
                BasicEffect::SetExclusiveMark { name, .. } | BasicEffect::Mark { name } => {
                    marks.insert(name.as_str());
                }
                BasicEffect::UpdateCounter(c) if c.add.is_some() => {
                    counters.insert(c.name.as_str());
                }
                _ => {}
            }
        }
        let has_effect = |name: &str| {
            k.spells
                .iter()
                .any(|s| s.effects.iter().any(|d| d.key == name))
        };
        for (i, s) in k.spells.iter().enumerate() {
            let fail =
                |key: &str| format!("reserve {}.{} {key}", k.key, ["P", "Q", "W", "E", "R"][i]);
            let ranks = match i {
                0 => 18,
                4 => 3,
                _ => 5,
            };
            let valid = |v: &[f64]| !v.is_empty() && v.iter().all(|n| n.is_finite() && *n >= 0.);
            if s.name.is_empty()
                || s.effects.is_empty()
                || !s.cast.is_finite()
                || s.cast < 0.
                || !valid(&s.cost)
                || !valid(&s.cd)
                || s.cost.len() > ranks
                || s.cd.len() > ranks
                || s.stats.values().any(|v| !valid(v))
                || (s.target_type == TargetType::Unit) != s.target_filter.is_some()
                || s.target_filter.is_some_and(|f| f.kinds.is_empty())
                || (i == 0) != (s.target_type == TargetType::Passive)
            {
                return Err(fail("invalid targeting, timing or cost"));
            }
            EventIndex::compile(&s.effects).map_err(|msg| fail(&msg))?;
            let local = |name: &str| s.effects.iter().any(|e| e.key == name);
            for e in &s.effects {
                let life = (1..=MAX_MS).contains(&e.duration_ms)
                    || e.duration_ms == 0
                        && e.duration_by_rank_ms.len() == ranks
                        && e.duration_by_rank_ms
                            .iter()
                            .all(|n| (1..=MAX_MS).contains(n));
                let timing = match e.timing {
                    Timing::Once => {
                        e.duration_ms == 0
                            && e.duration_by_rank_ms.is_empty()
                            && e.stacking.is_none()
                    }
                    Timing::Duration => life && e.stacking.is_some(),
                    Timing::Periodic => {
                        (life
                            || e.listens(Trigger::WhileToggled)
                            || e.listens(Trigger::OnMarkPulse))
                            && (TICK_MS..=MAX_MS).contains(&e.interval_ms)
                            && (e.duration_ms == 0 || e.first_pulse_ms <= e.duration_ms)
                    }
                };
                if !timing
                    || e.stacking.is_some_and(|x| x.max == 0)
                    || e.timing != Timing::Periodic && (e.interval_ms != 0 || e.first_pulse_ms != 0)
                {
                    return Err(fail(&format!("{} timing", e.key)));
                }
                let producer = e
                    .from
                    .as_ref()
                    .and_then(|key| s.effects.iter().find(|other| &other.key == key));
                for cond in &e.conditions {
                    let ok = match cond {
                        // A local OnSpellHit must bind its producer with from.
                        // FromSpell selects a hit from another slot of this kit.
                        Condition::FromSpell(n) => {
                            has_spell(n)
                                && (!e.listens(Trigger::OnSpellHit)
                                    || (producer.is_none() && *n != s.name))
                        }
                        Condition::KillingSpell(n) => *n == s.name,
                        Condition::Counter(n) | Condition::CounterReady(n) => {
                            counters.contains(n.as_str())
                        }
                        Condition::UnmarkedAtHit(n) => marks.contains(n.as_str()),
                        Condition::AppliedControl {
                            delay_from_impact_ms,
                            ..
                        } => producer.is_some_and(|other| {
                            matches!(
                                other.basic_effects.first(),
                                Some(BasicEffect::Control { .. })
                            ) && other.duration_ms == *delay_from_impact_ms
                                && *delay_from_impact_ms > 0
                        }),
                        Condition::AttackNumber(n) => {
                            matches!(
                                producer.and_then(|r| r.basic_effects.first()),
                                Some(BasicEffect::EmpowerAttack { permissions: Some(p), .. })
                                    if *n > 0 && p.charges.is_some_and(|count| *n <= count)
                            )
                        }
                        Condition::TargetKinds(kinds) => !kinds.is_empty(),
                        Condition::MinChampionsHit(n) => *n > 0,
                        Condition::PerPhase { phases, .. } => !phases.is_empty(),
                        Condition::ActiveEffect(n) | Condition::InactiveEffect(n) => local(n),
                        Condition::CrossesHealthThreshold(n) => (0.0..=1.).contains(n),
                        Condition::MinCount { stacks, .. } => *stacks > 0,
                        Condition::MovingTowardLowAlly { below, radius } => {
                            *radius > 0. && (0.0..=1.).contains(below)
                        }
                        Condition::EndReasonIn(v) => !v.is_empty(),
                        _ => true,
                    };
                    if !ok {
                        return Err(fail(&format!("{} condition {cond:?}", e.key)));
                    }
                }
                for op in &e.basic_effects {
                    use BasicEffect::*;
                    let ok = match op {
                        Damage {
                            amount,
                            policy: Some(p),
                            ..
                        } => {
                            valid_scale(amount, ranks, &p.levels)
                                && p.counter
                                    .as_ref()
                                    .is_none_or(|n| counters.contains(n.as_str()))
                                && p.target_max_hp_per_stack
                                    .is_none_or(|n| n >= 0. && p.counter.is_some())
                                && p.target_current_hp.is_none_or(|n| n >= 0.)
                                && p.spell_shield_blocks_sources.iter().all(|n| has_spell(n))
                                && (p.minion_multiplier_by_level.is_empty()
                                    || (p.minion_multiplier_by_level.len() == 18
                                        && valid(&p.minion_multiplier_by_level)))
                                && p.max_multiplier.is_none_or(|x| {
                                    x >= 1.
                                        && p.counter.is_some()
                                        && p.multiplier_per_stack.is_some_and(|n| n >= 0.)
                                })
                        }
                        Heal {
                            amount,
                            policy: Some(p),
                        } => valid_scale(amount, ranks, &p.levels),
                        Shield { amount, .. }
                        | Damage { amount, .. }
                        | Heal { amount, .. }
                        | ReduceDamage { amount, .. } => amount.valid(ranks),
                        RestoreManaByLevel { by_level } => by_level.len() == 18 && valid(by_level),
                        SetExclusiveMark {
                            name,
                            max_targets_per_caster,
                            replace_previous,
                        } => !name.is_empty() && *max_targets_per_caster == 1 && *replace_previous,
                        ExtendByCastTime { effects } => {
                            !effects.is_empty()
                                && effects.iter().all(|r| {
                                    ["P", "Q", "W", "E", "R"]
                                        .iter()
                                        .position(|slot| *slot == r.slot)
                                        .is_some_and(|slot| {
                                            k.spells[slot].effects.iter().any(|d| {
                                                d.key == r.key && d.timing == Timing::Duration
                                            })
                                        })
                                })
                        }
                        RefundOtherCooldowns {
                            exclude_spell,
                            flat_ms,
                        } => *exclude_spell == s.name && *flat_ms > 0,
                        QuerySequence {
                            count,
                            first_pulse_ms,
                            interval_ms,
                            window_ms,
                            cone_radius,
                            cone_angle,
                            close_radius,
                            ..
                        } => {
                            // Count absolute deadlines within the inclusive window.
                            // Rounding the interval first would lose the last slash.
                            (TICK_MS..=MAX_MS).contains(interval_ms)
                                && *window_ms <= MAX_MS
                                && first_pulse_ms <= window_ms
                                && 1 + (*window_ms - *first_pulse_ms) / *interval_ms
                                    == u32::from(*count)
                                && *cone_radius > 0.
                                && *close_radius >= 0.
                                && *cone_angle > 0.
                                && *cone_angle <= 360.
                        }
                        RandomCatch {
                            idle_ms,
                            average_interval_ms,
                            rare_probability,
                            ..
                        } => {
                            *idle_ms > 0
                                && *average_interval_ms > 0
                                && (0.0..=1.).contains(rare_probability)
                        }
                        Dodge { sources } => !sources.is_empty() && e.timing == Timing::Duration,
                        EndEffect { mana_cost, .. } => {
                            *mana_cost >= 0. && e.triggers.as_slice() == [Trigger::OnRecast]
                        }
                        EmpowerAttack {
                            permissions: Some(p),
                            ..
                        } => {
                            p.charges != Some(0)
                                && p.eligible_sources
                                    .iter()
                                    .all(|name| name == "BasicAttack" || has_spell(name))
                        }
                        ModifyStat {
                            values, scaling, ..
                        } => {
                            valid(values)
                                && scaling.as_ref().is_none_or(|x| {
                                    (x.levels.is_empty()
                                        || x.levels.len() == values.len() && levels_ok(&x.levels))
                                        && x.shield.as_ref().is_none_or(|n| has_effect(n))
                                        && x.spell.as_ref().is_none_or(|n| has_spell(n))
                                        && x.per_stack
                                            .as_ref()
                                            .is_none_or(|n| counters.contains(n.as_str()))
                                        && (x.per_additional_champion_by_rank.is_empty()
                                            || x.per_additional_champion_by_rank.len() == ranks)
                                        && x.divisor.is_none_or(|n| n > 0.)
                                        && (x.max_by_rank.is_empty()
                                            || x.max_by_rank.len() == ranks)
                                        && x.max_by_rank.len() == x.ramp_per_second_by_rank.len()
                                })
                        }
                        Aura {
                            duration_ms,
                            interval_ms,
                            radius,
                            ..
                        } => *interval_ms >= TICK_MS && interval_ms <= duration_ms && *radius > 0.,
                        CreateArea(area) => area.valid(area.interval_ms != 0),
                        RampMultiplier {
                            ramp_ms,
                            min,
                            max,
                            affects,
                        } => *ramp_ms > 0 && max >= min && affects.iter().all(|a| local(a)),
                        CopyEffect { spell, effect, .. } => k.spells.iter().any(|s| {
                            &s.name == spell && s.effects.iter().any(|e| &e.key == effect)
                        }),
                        ReturnEffect { effect, .. } | EnableEffect { effect } => local(effect),
                        StealMovementSpeed { source_effect, .. } => local(source_effect),
                        ModifyCooldown { spell, multiplier } => {
                            has_spell(spell) && *multiplier > 0.
                        }
                        SpendHealth {
                            reduction_if_effect,
                            reduction_by_rank,
                            ..
                        } => has_effect(reduction_if_effect) && reduction_by_rank.len() == ranks,
                        DetonateMark {
                            delay_for_spell, ..
                        } => has_spell(delay_for_spell),
                        UpdateCounter(c) => {
                            c.add.is_some() != c.consume.is_some()
                                && c.add.or(c.consume).is_some_and(|x| x > 0)
                                && (!c.name.is_empty() && counters.contains(c.name.as_str()))
                                && c.max.is_none_or(|n| n > 0)
                                && c.limited_source_cap.is_none() == c.limited_sources.is_empty()
                                && c.limited_source_cap != Some(0)
                                && c.consume_on_next_hit_under_buff
                                    .as_ref()
                                    .is_none_or(|b| local(&b.effect) && b.threshold > 0)
                        }
                        QueryArea {
                            travel: Some(travel),
                            delay_ms,
                            ..
                        } => {
                            *delay_ms == 0
                                && travel.clamp
                                && travel.distance_points[0] < travel.distance_points[1]
                        }
                        Dash {
                            permissions: Some(p),
                            ..
                        } => {
                            p.allowed_spells.iter().all(|n| has_spell(n))
                                && p.range_override.as_ref().is_none_or(|r| {
                                    r.range > 0. && marks.contains(r.required_mark.as_str())
                                })
                        }
                        SendProjectile(p) => {
                            valid_projectile(p)
                                && p.speed.is_none_or(|n| n > 0.)
                                && p.range.is_none_or(|n| n > 0.)
                                && (p.selection != Selection::CastTarget
                                    || s.target_type == TargetType::Unit)
                        }
                        _ => true,
                    };
                    if !ok {
                        return Err(fail(&format!("{} invalid operation {op:?}", e.key)));
                    }
                }
            }
        }
    }
    Ok(())
}
