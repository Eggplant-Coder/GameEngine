//! Contracts for the triggers consumed by each execution path. Values live in
//! JSON. A pack with a missing, unused or ambiguous effect is rejected before play.
use crate::{
    catalog::{Ability, Aim, Applies, Route, School},
    definitions::*,
};

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Op {
    Damage(School),
    Heal,
    Shield(ShieldKind),
    Stat(StatChange),
    Control(ControlKind),
    Sight,
    UnitSight,
    LinkedSight,
    Counter,
    CritSlow,
    DistanceStun,
    Resists,
    Refund,
    RefundPercent,
    Extension,
    GrantRecast,
    Convert,
    Mana,
    ManaRatio,
    RefreshMark,
    Grant,
}

fn positive(v: f64) -> bool {
    v.is_finite() && v > 0.
}
fn fraction(v: f64) -> bool {
    positive(v) && v <= 1.
}

fn op_kind(op: &BasicEffect, ranks: usize, def: &EffectDefinition) -> Option<Op> {
    use BasicEffect::*;
    let k = match op {
        // The same primitive is also used by items and by unregistered kits.
        // Never certify extra policy fields which this execution path ignores.
        UpdateCounter(c)
            if c.name.is_empty()
                || *c
                    != (crate::parameters::CounterChange {
                        name: c.name.clone(),
                        add: c.add,
                        permanent: c.permanent,
                        max: c.max,
                        hero_large_minion_or_large_monster_add: c
                            .hero_large_minion_or_large_monster_add,
                        ..Default::default()
                    }) =>
        {
            return None;
        }
        Control {
            policy: Some(p), ..
        } if *p
            != (crate::parameters::ControlPolicy {
                distance: p.distance,
                ..Default::default()
            }) =>
        {
            return None;
        }
        ModifyStat {
            scaling: Some(s), ..
        } if **s
            != (crate::parameters::Scaling {
                per_stack: s.per_stack.clone(),
                ..Default::default()
            }) =>
        {
            return None;
        }

        Damage {
            damage_type: School::True,
            amount,
            policy: None,
        } if amount.reference.is_some() => Op::Convert,
        ModifyStat {
            stat: StatChange::CriticalSlowMultiplier,
            values,
            scaling: None,
        } if values.len() == 1 && values[0].is_finite() && values[0] >= 1. => Op::CritSlow,
        Damage {
            policy: None,
            damage_type,
            amount,
        } if amount.valid(ranks) => Op::Damage(*damage_type),
        Heal {
            policy: None,
            amount,
        } if amount.valid(ranks) => Op::Heal,
        Shield { kind, amount } if amount.valid(ranks) => Op::Shield(*kind),
        ModifyStat {
            scaling: None,
            stat,
            values,
        } => {
            let size = if def.triggers.as_slice() == [Trigger::OnHit] && *stat == StatChange::Slow {
                2
            } else {
                ranks
            };
            if !valid_values(values, size) {
                return None;
            }
            if matches!(
                stat,
                StatChange::Slow
                    | StatChange::DamageReduction
                    | StatChange::InitialReduction
                    | StatChange::ArmorReduction
                    | StatChange::ArmorPenetration
                    | StatChange::Tenacity
                    | StatChange::ReductionLimit
                    | StatChange::TurretScale
            ) && !values.iter().all(|&v| v <= 1.)
            {
                return None;
            }
            Op::Stat(*stat)
        }
        Control { policy: None, kind } => Op::Control(*kind),
        Vision {
            radius: None,
            lifetime: None,
            occlusion: None,
            ..
        } if def.timing == Timing::Duration || def.listens(Trigger::WhileTethered) => Op::UnitSight,
        Vision {
            radius: None,
            lifetime: Some(Lifetime::SourceDash),
            occlusion: None,
            ..
        } => Op::LinkedSight,
        Vision {
            radius: Some(radius),
            lifetime,
            ..
        } if positive(*radius)
            && *lifetime
                == def
                    .listens(Trigger::OnAreaStart)
                    .then_some(Lifetime::SourceArea) =>
        {
            Op::Sight
        }
        UpdateCounter(c)
            if c.add == Some(1)
                && c.name == def.key
                && c.permanent == Some(true)
                && c.hero_large_minion_or_large_monster_add.is_none()
                && c.max.is_some_and(|m| m > 0) =>
        {
            Op::Resists
        }
        UpdateCounter(c)
            if c.max.is_none()
                && c.add.is_some_and(|v| v > 0)
                && c.permanent == Some(true)
                && c.hero_large_minion_or_large_monster_add
                    .is_none_or(|n| n > 0 && def.listens(Trigger::OnKill)) =>
        {
            Op::Grant
        }
        UpdateCounter(c)
            if c.add == Some(1)
                && c.name == def.key
                && c.permanent.is_none()
                && c.max.is_none()
                && c.hero_large_minion_or_large_monster_add.is_none() =>
        {
            Op::Counter
        }
        Control {
            kind: ControlKind::Stun,
            policy: Some(p),
        } if p.distance.is_some_and(|d| {
            d.min_ms > 0 && d.min_ms <= def.duration_ms && positive(d.ms_per_unit)
        }) =>
        {
            Op::DistanceStun
        }
        ModifyStat {
            scaling: Some(s),
            stat,
            values,
        } if s.per_stack.as_deref() == Some(def.key.as_str())
            && matches!(
                stat,
                StatChange::FlatArmor | StatChange::FlatMagicResistance
            )
            && values.len() == 1
            && positive(values[0]) =>
        {
            Op::Stat(*stat)
        }
        CooldownRefund {
            exclude_spell: None,
            once_per_cast: false,
            flat_ms: 0,
            fraction: n,
        } if fraction(*n) => Op::RefundPercent,
        CooldownRefund {
            exclude_spell: None,
            once_per_cast: false,
            flat_ms,
            fraction: 0.0,
        } if *flat_ms > 0 => Op::Refund,
        ExtendDuration {
            ms,
            scope,
            mode,
            by_cast_time,
        } if by_cast_time.is_empty()
            && (1..=MAX_MS).contains(ms)
            && scope.is_some() == mode.is_some()
            && scope.is_some() == def.conditions.contains(&Condition::RecastWindowActive) =>
        {
            Op::Extension
        }
        GrantRecast { amount } if *amount > 0 => Op::GrantRecast,
        RestoreMana(crate::policies::Mana::Flat {
            amount,
            refund_cost: true,
        }) if amount.is_finite() && *amount >= 0. => Op::Mana,
        RestoreMana(crate::policies::Mana::PaidFraction { fraction: n }) if fraction(*n) => {
            Op::ManaRatio
        }
        Mark {
            mode: crate::policies::MarkMode::Preserve,
            radius: Some(r),
            enables: None,
            end: None,
            ..
        } if positive(*r) => Op::RefreshMark,
        _ => return None,
    };
    Some(k)
}

// Each settlement path supplies a specific subset of Inputs. Check authored
// coefficients against those paths, so an unsupported term never reads a zero
// just because it had a default value in the runtime context.
fn formula_inputs(f: &Formula, trigger: Trigger, op: Op, champ: &str) -> bool {
    use Operand::*;
    use Trigger::*;
    let allowed: &[Operand] = match (op, trigger) {
        (Op::Heal, OnAbilityDamage) => &[DamageDealt],
        (Op::Heal, OnMinionOrMonsterKill | OnTakedown) => &[Level, Ap],
        (Op::Heal, OnOuterHit) => &[MissingHp],
        (Op::Heal, OnChannel) => &[Ad, BonusAd, Ap, MissingFraction],
        (Op::Shield(_), OnSpellHit) => &[Level, OwnerHp],
        (Op::Shield(_), OnRelease) if champ == "garen" => &[BonusHp],
        (Op::Damage(_), OnBleedHit) => &[
            Level,
            Ad,
            BonusAd,
            Ap,
            MaxHp,
            MissingFraction,
            Monster,
            Stacks,
        ],
        (Op::Damage(_), OnAreaPulse | OnAreaEnd) => {
            &[Ad, BonusAd, Ap, MaxHp, MissingFraction, Monster]
        }
        (Op::Damage(_), OnAreaHit) if champ == "ashe" => &[Ap],
        (Op::Damage(_), OnEmpoweredHit) => return f.only_attack_ratio(),
        (Op::Damage(_), OnSpinHit) => &[Ad],
        (Op::Damage(_), OnNextAttack) if champ == "garen" => &[Ad],
        (Op::Damage(_), OnMaxStacks) if champ == "vi" => &[BonusAd, MaxHp, NonHero],
        (Op::Damage(_), OnMaxStacks) => &[Ad],
        (Op::Damage(_), OnMarkDetonate) => &[Ad, BonusAd, Ap, Monster],
        (Op::Damage(_), OnRelease) if champ == "garen" => &[MissingHp],
        (Op::Damage(_), OnMark) if champ == "ezreal" => &[BonusAd, Ap],
        (Op::Damage(_), OnMark) => &[Level, Ap],
        (Op::Damage(_), OnHit) => &[BonusAd],
        // A normal invocation captures the caster's three combat stats.
        (Op::Damage(_) | Op::Shield(_), _) => &[Ad, BonusAd, Ap],
        _ => return false,
    };
    f.accepts(allowed)
}

fn matches_rule(e: &EffectDefinition, ranks: usize, expected: &[Op], champ: &str) -> bool {
    e.basic_effects.len() == expected.len()
        && e.basic_effects.iter().zip(expected).all(|(op, want)| {
            let Some(kind) = op_kind(op, ranks, e) else {
                return false;
            };
            if kind != *want {
                return false;
            }
            if kind == Op::Convert {
                return true;
            }
            match op {
                BasicEffect::Damage { amount, .. }
                | BasicEffect::Heal {
                    policy: None,
                    amount,
                }
                | BasicEffect::Shield { amount, .. } => {
                    e.events().all(|t| formula_inputs(amount, t, kind, champ))
                }
                _ => true,
            }
        })
}

struct Bindings<'a> {
    champ: &'a str,
    effects: &'a [EffectDefinition],
    ranks: usize,
    used: u32,
}
impl Bindings<'_> {
    fn check(&mut self, trigger: Trigger, target: Recipient, timing: Timing, ops: &[Op]) -> bool {
        for (i, e) in self.effects.iter().enumerate() {
            if e.listens(trigger)
                && e.target == target
                && e.timing == timing
                && self.used & (1 << i) == 0
                && matches_rule(e, self.ranks, ops, self.champ)
            {
                self.used |= 1 << i;
                return true;
            }
        }
        false
    }
}

enum Contract {
    Composed,
    Legacy,
}

// Pick one contract. A partially bound program cannot fall through to a
// legacy handler, even if its aim or trigger happens to match one.
fn valid_route(
    a: &Ability,
    champ: &str,
    slot: usize,
    ranks: usize,
    plan: Option<&crate::composition::Plan>,
) -> Result<Contract, String> {
    if let Some(plan) = plan {
        use crate::roster::Champion;
        // R002 handlers can implicitly consume a slot. Freeze specifically
        // that append-only ID prefix, not future registrations or seat count.
        if Champion::from_key(champ).is_some_and(|c| c as u8 <= Champion::Morgana as u8) {
            return Err("cannot replace an unmigrated registered slot".into());
        }
        plan.validate_slot(slot, ranks)?;
        return Ok(Contract::Composed);
    }
    if !valid_legacy_route(a, champ, slot) {
        let entry = a
            .effects
            .iter()
            .find(|e| e.is_action())
            .unwrap_or(&a.effects[0]);
        return Err(format!(
            "{}: no {:?} execution route for {:?} with {:?} targeting {:?}",
            entry.key,
            a.route(),
            a.aim(),
            entry.triggers,
            entry.target
        ));
    }
    Ok(Contract::Legacy)
}

// The semantic rules below describe which payloads a handler consumes. The
// transport is checked separately to prevent a custom release from receiving a
// different program with the same stats (e.g. a passive with a projectile).
fn valid_legacy_route(a: &Ability, champ: &str, slot: usize) -> bool {
    use Aim::*;
    use Route::*;
    let d = a.route();
    let native = match (champ, slot) {
        ("ashe", 3) => Some(NativeHandler::Hawk),
        ("ashe", 4) => Some(NativeHandler::Crystal),
        ("vi", 1) => Some(NativeHandler::ChargedDash),
        ("vi", 4) => Some(NativeHandler::TargetDash),
        ("leona", 2) => Some(NativeHandler::GuardBurst),
        ("darius", 1) => Some(NativeHandler::Spin),
        _ => None,
    };
    let handler = a
        .effects
        .iter()
        .find_map(|e| match e.basic_effects.first() {
            Some(BasicEffect::NativeAction { handler }) => Some(*handler),
            _ => None,
        });
    if handler != native {
        return false;
    }
    let required = match (champ, slot) {
        (_, 0) | ("vi", 2) => Some((Custom, Passive)),
        ("ashe", 1)
        | ("garen", 1..=3)
        | ("masteryi", 2..=4)
        | ("leona", 2)
        | ("darius", 1)
        | ("morgana", 4) => Some((Custom, SelfCast)),
        ("ashe", 3) => Some((Custom, Ground)),
        ("ashe", 4) | ("darius", 3) | ("vi", 1) => Some((Custom, Direction)),
        ("garen" | "darius" | "vi", 4) | ("masteryi", 1) => Some((Custom, Enemy)),
        ("leona", 1) | ("darius", 2) | ("vi", 3) => Some((Empower, SelfCast)),
        ("ezreal", 2) => Some((Projectile, Direction)),
        ("morgana", 2) | ("veigar", 3) => Some((Instant, Ground)),
        (_, 2) if a.acquires_targets() => Some((Custom, SelfCast)),
        (_, 4) if a.recast.is_some() => Some((Custom, Ground)),
        _ => None,
    };
    if let Some(route) = required {
        if route != (d, a.aim()) {
            return false;
        }
    } else {
        let aim = match d {
            Projectile if a.area().is_some() => Ground,
            Projectile | Fan | Return | Ray => Direction,
            Circle | Blink => Ground,
            Barrier => Ally,
            Custom | Empower | Instant => return false,
        };
        if aim != a.aim() {
            return false;
        }
    }
    let flux = (champ, slot) == ("ezreal", 2);
    let cone = (champ, slot) == ("vi", 3);
    let field = d == Projectile && a.area().is_some();
    if a.cone() != cone || a.recastable() != field || a.mode(FlightMode::Ground) != field {
        return false;
    }
    // The compiler owns this mapping. No action can be silently ignored by a
    // champion-specific branch and no event may launch the same action twice.
    let mut seen = Vec::new();
    for e in a.effects.iter().filter(|e| e.is_action()) {
        let entry = if e.listens(Trigger::OnRelease) {
            Trigger::OnRelease
        } else {
            e.triggers[0]
        };
        if e.timing != Timing::Once || e.basic_effects.len() != 1 || seen.contains(&entry) {
            return false;
        }
        seen.push(entry);
        use BasicEffect as B;
        use Recipient as R;
        use Trigger as T;
        let valid = match (&e.basic_effects[0], entry, &e.target) {
            (B::NativeAction { .. }, T::OnRelease, R::Owner) => native.is_some(),
            (B::SendProjectile(p), T::OnRelease, R::Owner) if p.acquire.is_some() => {
                d == Custom && slot == 2 && matches!(p.selection, Selection::Priority(_))
            }
            (B::SendProjectile(p), T::OnRelease, R::Owner) => {
                p.trajectory == Trajectory::Linear
                    && p.selection == Selection::Collision
                    && (!p.on_hit || d == Projectile && !field && !flux)
                    && (!p.once_per_cast || !field && !flux && p.mode != FlightMode::ReturnShield)
                    && p.travel_ms.is_none_or(|ms| {
                        field && (1..=MAX_MS).contains(&ms) && !a.stats.contains_key("speed")
                    })
            }
            (B::SendProjectile(p), T::OnArrival, R::Owner) => {
                p.trajectory == Trajectory::Homing
                    && matches!(
                        (d, &p.selection),
                        (Blink, Selection::MarkedFirst) | (Custom, Selection::Priority(_))
                    )
                    && (d == Blink || a.recast.is_some())
                    && p.mode == FlightMode::Direct
                    && !p.on_hit
                    && !p.once_per_cast
                    && p.travel_ms.is_none()
            }
            (B::CreateArea(_), T::OnProjectileArrival, R::Ground) => field,
            (B::CreateArea(_), T::OnRelease, R::Ground) => d == Instant,
            (B::EndArea { .. }, T::OnRecast, R::Ref(_)) => field,
            (
                B::Dash {
                    destination: Destination::CastPoint,
                    ..
                },
                T::OnRelease,
                R::Owner,
            ) => a.recast.is_some(),
            (
                B::Dash {
                    destination: Destination::HitTarget,
                    ..
                },
                T::OnProjectileHit,
                R::Owner,
            ) => {
                d == Projectile
                    && a.mode(FlightMode::Direct)
                    && !flux
                    && a.stats
                        .get("contacts")
                        .is_some_and(|n| n.as_slice() == [1.])
            }
            (
                B::Dash {
                    destination: Destination::LastChampion,
                    ..
                },
                T::OnLastChampionHit,
                R::Owner,
            ) => d == Projectile && !field && !flux,
            (B::Blink {}, T::OnRelease, R::Owner) => d == Blink,
            (
                B::QueryArea {
                    shape: Shape::Line,
                    delay_from: DelayFrom::Release,
                    delay_ms: 0,
                    travel: None,
                },
                T::OnRelease,
                R::Owner,
            ) => d == Ray,
            (B::EmpowerAttack { .. }, T::OnRelease, R::Owner) => d == Empower,
            (
                B::QueryArea {
                    travel: None,
                    shape: Shape::Circle,
                    delay_ms,
                    delay_from: DelayFrom::Release,
                },
                T::OnRelease,
                R::Ground,
            ) => d == Circle && !a.cast_query() && *delay_ms <= MAX_MS,
            (
                B::QueryArea {
                    travel: None,
                    shape: Shape::Circle,
                    delay_ms,
                    delay_from: DelayFrom::CastStart,
                },
                T::OnCast,
                R::Ground,
            ) => d == Circle && *delay_ms <= MAX_MS && a.action(T::OnRelease).is_none(),
            _ => false,
        };
        if !valid {
            return false;
        }
    }
    let homing = d == Blink || a.recast.is_some();
    (!homing || seen.contains(&Trigger::OnArrival) && seen.contains(&Trigger::OnRelease))
        && (a.follows_last() == ((champ, slot) == ("leona", 3)))
        && a.flux() == flux
        && (!a.mode(FlightMode::ReturnShield) || d == Return)
        && (!a.once_per_cast() || matches!(d, Fan | Projectile | Return))
        && (!a.can_move_during_cast || a.cast > 0.)
}

/// Spell geometry and special sequence parameters. Only accept parameters
/// consumed by the delivery, its modifiers, or an explicit presentation hint.
/// In particular, a stale stats.base or stats.stun can never shadow effects.
fn validate_parameters(a: &Ability, champ: &str, slot: usize, ranks: usize) -> Result<(), String> {
    use Route::*;
    let d = a.route();
    let common: &[&str] = match d {
        Custom => &[],
        Fan => &[
            "range",
            "speed",
            "width",
            "count",
            "angle",
            "origin",
            "origin_width",
        ],
        Projectile if a.area().is_some() => &[],
        Projectile | Return | Blink => &["range", "speed", "radius"],
        Instant | Barrier => &["range"],
        Circle if a.cast_query() => &["range", "radius"],
        Circle => &["range", "radius", "inner"],
        Ray => &["range", "radius"],
        Empower => &["range_bonus"],
    };
    let special: &[&str] = match d {
        Projectile if a.follow_contact() => &["dash_speed", "follow_limit_estimate"],
        Projectile if a.follows_last() => &["offset", "dash_estimate", "follow_limit"],
        Return if !a.mode(FlightMode::ReturnShield) => {
            &["return_min", "return_max", "return_accel"]
        }
        Empower if a.cone() => &["radius", "angle_estimate", "charges", "recharge"],
        Custom => match (champ, slot) {
            ("ashe", 1) => &["arrows", "falloff"],
            ("ashe", 3) => &["charges", "recharge", "trail_step", "speed"],
            ("ashe", 4) => &["speed", "max_speed", "acceleration", "width", "radius"],
            ("garen", 1) => &["attack_period", "attack_speed_reduction", "windup_ratio"],
            ("garen", 3) => &[
                "duration",
                "recast",
                "radius",
                "per_spin",
                "crit_scale",
                "bonus",
                "spins",
                "refresh_hit",
                "threshold",
            ],
            ("garen", 4) => &["range"],
            ("masteryi", 0) => &["radius", "delay_estimate"],
            ("masteryi", 1) => &[
                "range",
                "radius",
                "crit_scale",
                "interval",
                "offset",
                "lock",
                "repeat",
                "on_hit",
                "bounces",
            ],
            ("masteryi", 2) => &["mana_pct"],
            (_, 0) if a.collects_fragments() => &["window"],
            ("leona", 2) => &["radius"],
            ("darius", 1) => &["radius", "inner", "delay", "handle"],
            ("darius", 3) => &["angle", "radius", "rebound", "lock", "pull_estimate"],
            ("darius", 4) => &[
                "range",
                "per_stack",
                "threshold",
                "window",
                "fear_radius_estimate",
                "lock",
            ],
            ("vi", 1) => &[
                "range",
                "minimum",
                "radius",
                "speed",
                "speed_up",
                "interrupt",
                "mult",
                "offset_estimate",
            ],
            ("vi", 4) => &[
                "range",
                "speed",
                "distance",
                "grab",
                "delay",
                "aside",
                "displace",
                "follow_limit_estimate",
            ],
            ("morgana", 4) => &["radius", "tether", "require"],
            _ => &[],
        },
        _ => &[],
    };
    for &k in common.iter().chain(special) {
        if !a.stats.contains_key(k) {
            return Err(format!("stats.{k}: required by {d:?}"));
        }
    }
    for (name, values) in &a.stats {
        let key = name.as_str();
        let optional = match key {
            "contacts" => d == Projectile && a.area().is_none(),
            "queue" => true,

            "edge_range" => d == Projectile,
            "forgiveness_radius" => a.target_filter.is_some(),
            _ => false,
        };
        if !optional && !common.contains(&key) && !special.contains(&key) {
            return Err(format!("stats.{key}: unused by {d:?}"));
        }
        let ranked = d == Fan || key == "recharge";
        if values.len() != 1 && (!ranked || values.len() != ranks) {
            return Err(format!("stats.{key}: invalid rank count"));
        }
        if !values.iter().all(|&n| {
            if !positive(n) {
                return false;
            }
            match key {
                "period" | "recharge" | "interval" => crate::catalog::valid_period(n),
                "count" if d == Fan => n.fract() == 0. && (2.0..=256.0).contains(&n),
                "count" | "arrows" | "charges" | "bounces" | "spins" | "limit" | "contacts"
                | "refresh_hit" => n.fract() == 0. && n <= 255.,
                "threshold" if champ == "garen" => n.fract() == 0. && (2.0..=255.).contains(&n),
                _ => true,
            }
        }) {
            return Err(format!("stats.{key}: invalid value"));
        }
    }
    Ok(())
}

pub(crate) fn validate_spell(
    a: &Ability,
    champ: &str,
    slot: usize,
    ranks: usize,
    plan: Option<&crate::composition::Plan>,
) -> Result<(), String> {
    use ControlKind::*;
    use Op::*;
    use Recipient::*;
    use School::{Magic, Physical};
    use StatChange::*;
    use Timing::*;
    use Trigger::*;
    // Validate parallel direct shots as independent contracts, keeping one
    // cast's geometry. An orphan payload must not fall back to a sibling.
    let launches: Vec<_> = a
        .effects
        .iter()
        .filter(|e| e.is_action() && e.listens(OnRelease))
        .collect();
    if launches.len() > 1 {
        if !a.effects.iter().all(|e| {
            if e.is_action() {
                matches!(e.basic_effects.first(),Some(BasicEffect::SendProjectile(p))
                    if p.mode==FlightMode::Direct && p.trajectory==Trajectory::Linear &&
                       !p.on_hit && !p.once_per_cast && e.listens(OnRelease))
            } else {
                e.from.is_some()
                    && e.events()
                        .all(|event| matches!(event, OnProjectileHit | OnSpellHit))
            }
        }) {
            return Err(
                "effects: parallel releases require independent linear projectile bindings".into(),
            );
        }
        for source in launches {
            let mut single = a.clone();
            single.index = None;
            single
                .effects
                .retain(|e| e.key == source.key || e.from.as_ref() == Some(&source.key));
            single
                .validate(champ, slot)
                .map_err(|err| format!("from {}: {err}", source.key))?;
        }
        return Ok(());
    }
    let defs = &a.effects;
    let d = a.route();
    if defs.is_empty() {
        return Err("effects: empty".into());
    }
    // These programs validate every listener (including its conditions,
    // timing, origin and target) in the operation-specific binder.
    if matches!(plan, Some(crate::composition::Plan::Reactive(_))) {
        valid_route(a, champ, slot, ranks, plan)?;
        return Ok(());
    }
    for (i, e) in defs.iter().enumerate() {
        let error = |field: &str| format!("effects[{i}] {}: {field}", e.key);
        if e.threshold
            .is_some_and(|n| n == 0 || !e.listens(OnMinionOrMonsterKill))
            || e.target_cap
                .is_some_and(|n| n == 0 || !e.listens(OnOuterHit))
            || (e.listens(OnOuterHit) && e.target_cap.is_none())
            || (e.apply_max_to.is_some() && !e.listens(OnFullBleedOrExecution))
        {
            return Err(error("incompatible stack gate, threshold or target cap"));
        }
        if !e.valid_selector() {
            return Err(error(&format!(
                "no selector for {:?}, conditions {:?} and target {:?}",
                e.triggers, e.conditions, e.target
            )));
        }
        if e.adjustment.is_some()
            || e.cooldown_ms != 0
            || e.radius != 0.
            || !e.valid_header_with_parent(ranks, a.duration_ms)
            || (e.triggers.len() > 1 && e.listens(Trigger::OnHit) && !a.on_hit())
            || (!e.is_action() && e.basic_effects.iter().any(BasicEffect::world_action))
            || ((!e.conditions.is_empty() || e.triggers.len() > 1)
                && !e.listens(OnAreaEnd)
                && !e.listens(OnTakedown)
                && !e.listens(OnRecast)
                && !(e.direct_kill_selector()
                    && matches!(plan, Some(crate::composition::Plan::StackingStrike(_))))
                && (!matches!(a.route(), Route::Projectile | Route::Return | Route::Blink)
                    || a.area().is_some()
                    || a.flux()))
        {
            return Err(error("unsupported timing, selector or operation header"));
        }
        // Passive refreshes and autonomous hawk/arrow payloads have no
        // rank snapshot. Reject rank durations on those execution paths.
        if !e.duration_by_rank_ms.is_empty() && (slot == 0 || champ == "ashe" && slot >= 3) {
            return Err(error("duration_by_rank_ms: missing rank snapshot"));
        }
        let Some(s) = e.stacking else {
            if e.timing != Once {
                return Err(error("stacking: required for a timed effect"));
            }
            continue;
        };
        let stacks = e.listens(OnBleedHit)
            || e.listens(OnShieldPass)
            || matches!(e.basic_effects.first(), Some(BasicEffect::UpdateCounter(c)) if c.permanent.is_none())
            || (e.listens(OnSpellHit) && e.target == Owner && champ == "ezreal" && slot == 0);
        let independent = e.basic_effects.iter().any(|op| {
            matches!(
                op,
                BasicEffect::Control {
                    policy: None,
                    kind: Root | Stun | Charm | Silence | Ghost | KnockUp
                } | BasicEffect::Control {
                    kind: Stun,
                    policy: Some(_)
                }
            )
        });
        let scope = if independent {
            Scope::Independent
        } else if e.target == Owner {
            Scope::Target
        } else {
            Scope::SourceTarget
        };
        let mode = if stacks {
            Reapply::AddStackAndRefresh
        } else if independent {
            Reapply::NewInstance
        } else {
            Reapply::Refresh
        };
        if !(s.scope == scope
            && s.on_reapply == mode
            && s.max > 0
            && (stacks || s.max == 1)
            && (!e.listens(OnShieldPass) || s.max == 2)
            && ((champ, slot) != ("vi", 2) || !e.listens(OnHit) || s.max >= 2))
        {
            return Err(error(
                "stacking: incompatible scope, reapply policy or stack limit",
            ));
        }
    }
    if matches!(
        valid_route(a, champ, slot, ranks, plan)?,
        Contract::Composed
    ) {
        // The compiled plan already accounted for every parameter and op.
        return Ok(());
    }
    validate_parameters(a, champ, slot, ranks)?;
    let mut rules = Bindings {
        champ,
        effects: defs,
        ranks,
        used: defs
            .iter()
            .enumerate()
            .fold(0, |m, (i, e)| if e.is_action() { m | (1 << i) } else { m }),
    };
    let mut req = |tr, to, when, ops: &[Op]| rules.check(tr, to, when, ops);
    if a.area().is_some() && !matches!(d, Route::Instant | Route::Projectile) {
        return Err(format!("CreateArea: incompatible {d:?}"));
    }
    if a.recastable() && a.area().is_none() {
        return Err("OnRecast: no area to end".into());
    }
    let ok = match d {
        Route::Fan => {
            req(OnProjectileHit, HitTarget, Once, &[Damage(Physical)])
                || req(OnProjectileHit, HitTarget, Once, &[Damage(Magic)])
        }
        Route::Instant | Route::Projectile if a.area().is_some() => {
            let zone = a.area().unwrap();
            if a.aim() != Aim::Ground || a.applies() != Applies::Enemies || a.once_per_cast() {
                return Err("area requires a ground cast and enemies".into());
            }
            if let Shape::Ring {
                inner_radius,
                delay_ms,
                target_rehit_lock_ms,
                credit_radius,
            } = zone.shape
            {
                d == Route::Instant
                    && zone.valid(false)
                    && positive(inner_radius)
                    && inner_radius < zone.radius
                    && credit_radius.is_finite()
                    && (0.0..=zone.radius).contains(&credit_radius)
                    && delay_ms <= MAX_MS
                    && (1..=MAX_MS).contains(&target_rehit_lock_ms)
                    && req(OnAreaHit, HitTarget, Once, &[Control(KnockDown)])
                    && req(OnAreaHit, HitTarget, Duration, &[Control(Stun)])
            } else if d == Route::Instant {
                zone.valid(true)
                    && !a.recastable()
                    && req(OnAreaPulse, AreaEnemies, Once, &[Damage(Magic)])
                    && req(OnSiphon, Owner, Once, &[RefundPercent])
            } else {
                zone.valid(false)
                    && a.recastable()
                    && req(OnAreaStart, Ground, Once, &[Sight])
                    && req(WhileInsideArea, AreaEnemies, Duration, &[Stat(Slow)])
                    && req(OnAreaEnd, AreaEnemies, Once, &[Damage(Magic)])
            }
        }
        Route::Instant => false,
        Route::Projectile if a.flux() => {
            req(OnMark, HitTarget, Duration, &[Damage(Magic)])
                && req(OnSpellDetonate, Owner, Once, &[Mana])
        }
        Route::Projectile => {
            if a.aim() != Aim::Direction || a.mode(FlightMode::ReturnShield) {
                return Err("projectile requires direction and damage mode".into());
            }
            if !(req(OnProjectileHit, HitTarget, Once, &[Damage(Physical)])
                || req(OnProjectileHit, HitTarget, Once, &[Damage(Magic)]))
            {
                return Err("OnProjectileHit: missing valid damage binding".into());
            }
            if a.follow_contact() && !req(OnProjectileHit, HitTarget, Once, &[LinkedSight]) {
                return Err("OnProjectileHit: missing Vision bound to SourceDash".into());
            }
            req(OnKill, Owner, Once, &[Grant]);
            // Effects on a direct hit are composable. Each type may appear once.
            req(OnProjectileHit, HitTarget, Duration, &[Control(Root)]);
            req(OnProjectileHit, HitTarget, Duration, &[Control(Stun)]);
            req(
                OnSpellHit,
                HitTarget,
                Duration,
                &[Stat(Slow), Control(Charm)],
            );
            req(OnSpellHit, Owner, Once, &[Refund]);
            (!a.follows_last() || req(OnLastChampionHit, EnemyHero, Duration, &[Control(Root)]))
                && (!a.sight_trail()
                    || (req(OnMinorHit, HitTarget, Once, &[Damage(Magic)])
                        && req(OnTrail, Ground, Duration, &[Sight])))
        }
        Route::Barrier => req(
            OnRelease,
            AllyHero,
            Duration,
            &[Shield(ShieldKind::Magic), Control(ControlImmunity)],
        ),
        Route::Return if a.mode(FlightMode::ReturnShield) => {
            req(OnShieldPass, AllyHero, Duration, &[Shield(ShieldKind::All)])
        }
        Route::Return => {
            req(OnProjectileHit, HitTarget, Once, &[Damage(Magic)])
                && req(OnReturnHit, HitTarget, Once, &[Convert])
        }
        Route::Blink => {
            req(OnProjectileHit, HitTarget, Once, &[Damage(Magic)])
                && req(OnSpellHit, HitTarget, Duration, &[UnitSight])
        }
        Route::Ray => {
            req(OnAreaHit, AreaEnemies, Once, &[Damage(Magic)])
                && req(OnSpellHit, HitTarget, Duration, &[UnitSight])
        }
        Route::Circle if a.cast_query() => {
            // Ground warnings may have one independent cast-time sight
            // listener. Leave duplicates or unmatched rules unconsumed.
            let warning = defs.iter().any(|e| !e.is_action() && e.listens(OnCast));
            req(OnImpact, AreaEnemies, Once, &[Damage(Magic)])
                && (!warning || req(OnCast, Ground, Duration, &[Sight]))
        }
        Route::Circle => {
            req(OnAreaHit, AreaEnemies, Once, &[Damage(Magic)])
                && req(OnSpellHit, HitTarget, Duration, &[Stat(Slow)])
                && req(OnCenterHit, HitTarget, Duration, &[Control(Stun)])
                && req(OnRelease, Ground, Duration, &[Sight])
        }
        Route::Empower => match champ {
            "leona" => {
                req(OnNextAttack, HitTarget, Duration, &[Damage(Magic)])
                    && req(OnSpellHit, HitTarget, Duration, &[Control(Stun)])
            }
            "vi" => req(OnNextAttack, HitTarget, Duration, &[Damage(Physical)]),
            "darius" => {
                req(OnNextAttack, HitTarget, Duration, &[Damage(Physical)])
                    && req(OnSpellHit, HitTarget, Duration, &[Stat(Slow)])
                    && req(OnKill, Owner, Once, &[RefundPercent, Mana])
            }
            _ => false,
        },
        Route::Custom => check_custom(a, champ, slot, &mut rules),
    };
    if let Some((i, rule)) = defs
        .iter()
        .enumerate()
        .find(|(i, _)| rules.used & (1 << i) == 0)
    {
        return Err(format!(
            "effects[{i}] {}: no matching {d:?} consumer for {:?} targeting {:?} ({:?})",
            rule.key, rule.triggers, rule.target, rule.timing
        ));
    }
    if !ok {
        return Err(format!("{d:?}: missing required binding for {:?}", a.aim()));
    }
    Ok(())
}

fn valid_bleed_reference(defs: &[EffectDefinition]) -> bool {
    let bleed = defs.iter().find(|e| e.listens(Trigger::OnBleedHit));
    defs.iter().any(|e| {
        e.listens(Trigger::OnFullBleedOrExecution)
            && bleed.is_some_and(|b| e.apply_max_to.as_ref() == Some(&b.key))
    })
}

fn check_custom(a: &Ability, champ: &str, slot: usize, rules: &mut Bindings<'_>) -> bool {
    use ControlKind::*;
    use Op::*;
    use Recipient::*;
    use School::{Magic, Physical, True};
    use StatChange::*;
    use Timing::*;
    use Trigger::*;
    let defs = &a.effects;
    let mut req = |tr, to, when, ops: &[Op]| rules.check(tr, to, when, ops);
    match (champ, slot) {
        ("veigar", 0) => {
            req(OnSpellHit, Owner, Once, &[Grant])
                && req(OnTakedown, Owner, Once, &[Grant])
                && req(OnStats, Owner, Once, &[Stat(AbilityPower)])
        }
        ("ashe", 0) => {
            req(OnHit, HitTarget, Duration, &[Stat(Slow)])
                && req(OnCriticalHit, HitTarget, Duration, &[CritSlow])
        }
        ("ashe", 1) => {
            req(OnBasicAttack, Owner, Duration, &[Counter])
                && req(OnRelease, Owner, Duration, &[Stat(AttackSpeed)])
                && req(OnEmpoweredHit, HitTarget, Once, &[Damage(Physical)])
        }
        ("ashe", 3) => {
            req(OnTrail, Ground, Duration, &[Sight])
                && req(OnProjectileArrival, Ground, Duration, &[Sight])
        }
        ("ashe", 4) => {
            req(OnAreaHit, AreaEnemies, Once, &[Damage(Magic)])
                && req(OnProjectileHit, EnemyHero, Duration, &[DistanceStun])
                && req(OnImpact, Ground, Duration, &[Sight])
        }
        ("garen", 0) => {
            a.cd.iter().all(|&x| positive(x))
                && req(
                    OnRegenPulse,
                    Owner,
                    Once,
                    &[Stat(MaxHealthRegenPercentPer5)],
                )
        }
        ("garen", 1) => {
            req(
                OnRelease,
                Owner,
                Duration,
                &[Stat(MoveSpeed), Control(CleanseSlow)],
            ) && req(OnNextAttack, HitTarget, Duration, &[Damage(Physical)])
                && req(OnEmpoweredHit, HitTarget, Duration, &[Control(Silence)])
        }
        ("garen", 2) => {
            req(
                OnKill,
                Owner,
                Once,
                &[Resists, Stat(FlatArmor), Stat(FlatMagicResistance)],
            ) && req(
                OnRelease,
                Owner,
                Duration,
                &[Shield(ShieldKind::All), Stat(Tenacity)],
            ) && req(OnRelease, Owner, Duration, &[Stat(DamageReduction)])
        }
        ("garen", 3) => {
            req(
                OnSpinThreshold,
                EnemyHero,
                Duration,
                &[Stat(ArmorReduction)],
            ) && req(OnSpinHit, AreaEnemies, Once, &[Damage(Physical)])
        }
        ("garen", 4) => {
            req(OnRelease, EnemyHero, Once, &[Damage(True)])
                && req(OnCast, EnemyHero, Duration, &[UnitSight])
        }
        ("masteryi", 0) => {
            req(OnBasicAttack, Owner, Duration, &[Counter])
                && req(OnMaxStacks, HitTarget, Once, &[Damage(Physical)])
        }
        ("masteryi", 1) => {
            req(OnMarkDetonate, HitTarget, Once, &[Damage(Physical)])
                && req(OnBasicAttack, Owner, Once, &[Refund])
        }
        ("masteryi", 2) => {
            req(OnChannel, Owner, Periodic, &[Heal])
                && req(
                    WhileChanneling,
                    Owner,
                    Duration,
                    &[
                        Stat(DamageReduction),
                        Stat(InitialReduction),
                        Stat(TurretScale),
                    ],
                )
        }
        ("masteryi", 3) => req(OnHit, HitTarget, Duration, &[Damage(True)]),
        ("masteryi", 4) => {
            req(
                OnRelease,
                Owner,
                Duration,
                &[Stat(MoveSpeed), Stat(AttackSpeed), Control(SlowImmunity)],
            ) && req(OnTakedown, Owner, Once, &[RefundPercent, Extension])
        }
        (_, 0) if a.collects_fragments() => {
            req(OnMinionOrMonsterKill, Owner, Once, &[Heal])
                && req(OnTakedown, Owner, Once, &[Heal])
        }
        (_, 2) if a.acquires_targets() => {
            req(OnProjectileHit, HitTarget, Once, &[Damage(Magic)])
                && req(OnRelease, Owner, Duration, &[Stat(DecayingMoveSpeed)])
        }
        (_, 4) if a.recast.is_some() => {
            req(OnProjectileHit, HitTarget, Once, &[Damage(Magic)])
                && req(OnTakedown, Owner, Once, &[Extension, GrantRecast])
        }
        ("leona", 0) => req(OnMark, HitTarget, Duration, &[Damage(Magic)]),
        ("leona", 2) => {
            req(
                OnRelease,
                Owner,
                Duration,
                &[
                    Stat(Resistances),
                    Stat(BonusResistRatio),
                    Stat(FlatReduction),
                    Stat(ReductionLimit),
                ],
            ) && req(OnAreaHit, AreaEnemies, Once, &[Damage(Magic)])
                && req(OnHit, Owner, Once, &[Extension])
        }
        ("ezreal", 0) => req(OnSpellHit, Owner, Duration, &[Stat(AttackSpeed)]),
        ("darius", 0) => {
            req(OnBleedHit, HitTarget, Periodic, &[Damage(Physical)])
                && req(
                    OnFullBleedOrExecution,
                    Owner,
                    Duration,
                    &[Stat(AttackDamageBonus)],
                )
                && valid_bleed_reference(defs)
        }
        ("darius", 1) => {
            req(OnAreaHit, AreaEnemies, Once, &[Damage(Physical)])
                && req(OnOuterHit, Owner, Once, &[Heal])
                && req(OnRelease, Owner, Duration, &[Control(Ghost)])
        }
        ("darius", 3) => {
            req(OnStats, Owner, Once, &[Stat(ArmorPenetration)])
                && req(OnPull, HitTarget, Duration, &[Stat(Slow)])
                && req(OnRelease, Ground, Duration, &[Sight])
        }
        ("darius", 4) => {
            req(OnRelease, EnemyHero, Once, &[Damage(True)])
                && req(OnCast, EnemyHero, Duration, &[Control(Reveal)])
                && req(
                    OnExecution,
                    AreaEnemies,
                    Duration,
                    &[Control(Fear), Stat(Slow)],
                )
        }
        ("vi", 0) => {
            a.cd.iter().all(|&x| positive(x))
                && req(OnSpellHit, Owner, Duration, &[Shield(ShieldKind::All)])
                && req(OnMaxStacks, Owner, Once, &[Refund])
        }
        ("vi", 1) => {
            req(OnDashHit, HitTarget, Once, &[Damage(Physical)])
                && req(OnChannel, Owner, Duration, &[Stat(Slow)])
                && req(OnDashHit, HitTarget, Duration, &[Control(KnockUp)])
                && req(OnInterrupted, Owner, Once, &[ManaRatio])
        }
        ("vi", 2) => {
            req(OnHit, HitTarget, Duration, &[Counter])
                && req(OnMaxStacks, HitTarget, Once, &[Damage(Physical)])
                && req(OnMaxStacks, HitTarget, Duration, &[Stat(ArmorReduction)])
                && req(OnMaxStacks, Owner, Duration, &[Stat(AttackSpeed)])
        }
        ("vi", 4) => {
            req(OnDashHit, HitTarget, Once, &[Damage(Physical)])
                && req(OnArrival, EnemyHero, Duration, &[Control(KnockUp)])
                && req(OnPathHit, HitTarget, Duration, &[Control(Stun)])
        }
        ("lux", 0) => {
            req(OnMark, HitTarget, Duration, &[Damage(Magic)])
                && req(OnBeamCast, HitTarget, Duration, &[RefreshMark])
        }
        ("morgana", 0) => req(OnAbilityDamage, Owner, Once, &[Heal]),
        ("morgana", 4) => {
            req(OnTetherHit, AreaEnemies, Once, &[Damage(Magic)])
                && req(OnRelease, Owner, Duration, &[Stat(MoveSpeed)])
                && req(WhileTethered, HitTarget, Once, &[Stat(Slow), UnitSight])
                && req(OnTetherEnd, HitTarget, Duration, &[Control(Stun)])
        }
        _ => false,
    }
}
