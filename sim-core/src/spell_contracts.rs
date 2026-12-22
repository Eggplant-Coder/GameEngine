//! Contracts for the triggers consumed by each execution path. Values live in
//! JSON. A pack with a missing, unused or ambiguous effect is rejected before play.
use crate::{
    catalog::{Ability, Aim, Applies, Delivery, Modifier, School},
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
    Counter,
    MaxStacks,
    Threshold,
    Cap,
    CritSlow,
    DistanceStun,
    Resists,
    Refund,
    RefundPercent,
    Extension,
    Convert,
    Mana,
    ManaRatio,
    RefreshMark,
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
        Damage {
            damage_type,
            amount,
        } if amount.valid(ranks) => Op::Damage(*damage_type),
        Heal { amount } if amount.valid(ranks) => Op::Heal,
        Shield { kind, amount } if amount.valid(ranks) => Op::Shield(*kind),
        ModifyStat { stat, values } => {
            let size = if def.trigger == Trigger::OnHit && *stat == StatChange::Slow {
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
        Control { kind } => Op::Control(*kind),
        Vision { radius } if positive(*radius) => Op::Sight,
        Counter {} => Op::Counter,
        Threshold { hits } if *hits > 0 => Op::Threshold,
        TargetCap { max } if *max > 0 => Op::Cap,
        AmplifySlow { multiplier } if multiplier.is_finite() && *multiplier >= 1. => Op::CritSlow,
        DistanceStun {
            min_ms,
            ms_per_unit,
        } if *min_ms > 0 && *min_ms <= def.duration_ms && positive(*ms_per_unit) => {
            Op::DistanceStun
        }
        GainResists { limit, per_stack } if *limit > 0 && positive(*per_stack) => Op::Resists,
        CooldownRefund {
            flat_ms: 0,
            fraction: n,
        } if fraction(*n) => Op::RefundPercent,
        CooldownRefund {
            flat_ms,
            fraction: 0.0,
        } if *flat_ms > 0 => Op::Refund,
        ExtendDuration { ms } if *ms > 0 => Op::Extension,
        ConvertDamage {
            damage_type: School::True,
        } => Op::Convert,
        RestoreMana {
            amount,
            refund_cost: true,
        } if amount.is_finite() && *amount >= 0. => Op::Mana,
        RefundManaFraction { fraction: n } if fraction(*n) => Op::ManaRatio,
        RefreshMark { radius } if positive(*radius) => Op::RefreshMark,
        ApplyMaxStacks { effect_ref } if !effect_ref.is_empty() => Op::MaxStacks,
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
            match op {
                BasicEffect::Damage { amount, .. }
                | BasicEffect::Heal { amount }
                | BasicEffect::Shield { amount, .. } => {
                    formula_inputs(amount, e.trigger, kind, champ)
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
            if e.trigger == trigger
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

// The semantic rules below describe which payloads a handler consumes. The
// transport is checked separately to prevent a custom release from receiving a
// different program with the same stats (e.g. a passive with a projectile).
fn valid_route(a: &Ability, champ: &str, slot: usize) -> bool {
    use Aim::*;
    use Delivery::*;
    let d = a.program.delivery;
    if matches!(a.target, Enemy | Ally | Any) == a.target_kinds.is_empty() {
        return false;
    }
    let required = match (champ, slot) {
        (_, 0) | ("vi", 2) => Some((Custom, Passive)),
        ("ashe", 1)
        | ("garen", 1..=3)
        | ("masteryi", 2..=4)
        | ("ahri" | "leona", 2)
        | ("darius", 1)
        | ("morgana", 4) => Some((Custom, SelfCast)),
        ("ashe", 3) | ("ahri", 4) => Some((Custom, Ground)),
        ("ashe", 4) | ("darius", 3) | ("vi", 1) => Some((Custom, Direction)),
        ("garen" | "darius" | "vi", 4) | ("masteryi", 1) => Some((Custom, Enemy)),
        ("leona", 1) | ("darius", 2) | ("vi", 3) => Some((Empower, SelfCast)),
        ("ezreal", 2) => Some((Projectile, Direction)),
        ("morgana", 2) => Some((Instant, Ground)),
        _ => None,
    };
    if let Some(route) = required {
        if route != (d, a.target) {
            return false;
        }
    } else {
        let aim = match d {
            Projectile if a.area.is_some() => Ground,
            Projectile | Fan | Return | Ray => Direction,
            Circle | Blink => Ground,
            Barrier => Ally,
            Custom | Empower | Instant => return false,
        };
        if aim != a.target {
            return false;
        }
    }
    let flux = (champ, slot) == ("ezreal", 2);
    let cone = (champ, slot) == ("vi", 3);
    let field = d == Projectile && a.area.is_some();
    if a.has(Modifier::Flux) != flux
        || a.has(Modifier::Cone) != cone
        || a.has(Modifier::Recast) != field
        || a.has(Modifier::Vision) != (field || d == Circle)
    {
        return false;
    }
    let recipients = if flux {
        Applies::Major
    } else if d == Barrier || a.has(Modifier::Shield) {
        Applies::Allies
    } else {
        Applies::Enemies
    };
    a.program.applies == recipients
        && a.program.effects.iter().enumerate().all(|(i, flag)| {
            if a.program.effects[..i].contains(flag) {
                return false;
            }
            match flag {
                Modifier::Shield => d == Return,
                Modifier::FollowLast | Modifier::SightTrail | Modifier::OnHit => {
                    d == Projectile && !field && !flux
                }
                Modifier::OncePerCast => {
                    matches!(d, Fan | Projectile | Return)
                        && !a.has(Modifier::Shield)
                        && !field
                        && !flux
                }
                _ => true,
            }
        })
}

/// Spell geometry and special sequence parameters. Only accept parameters
/// consumed by the delivery, its modifiers, or an explicit presentation hint.
/// In particular, a stale stats.base or stats.stun can never shadow effects.
fn valid_parameters(a: &Ability, champ: &str, slot: usize, ranks: usize) -> bool {
    use Delivery::*;
    let d = a.program.delivery;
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
        Projectile if a.area.is_some() => &["range", "speed", "sight"],
        Projectile | Return | Blink => &["range", "speed", "radius"],
        Instant | Barrier => &["range"],
        Circle => &["range", "radius", "inner", "delay"],
        Ray => &["range", "radius"],
        Empower => &["range_bonus"],
    };
    let special: &[&str] = match d {
        Projectile if a.has(Modifier::FollowLast) => &["offset", "dash_estimate"],
        Return if !a.has(Modifier::Shield) => {
            &["return_min", "return_max", "return_accel_estimate"]
        }
        Empower if a.has(Modifier::Cone) => &["radius", "angle_estimate", "charges", "recharge"],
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
            ("ahri", 0) => &["window"],
            ("ahri", 2) => &[
                "orbit",
                "delay",
                "radius",
                "priority_range",
                "speed",
                "repeat",
                "minion_hp",
                "minion_multiplier",
                "count",
            ],
            ("ahri", 4) => &[
                "range", "radius", "dash", "speed", "window", "period", "count", "charges", "limit",
            ],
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
                "charge",
                "interrupt",
                "mult",
                "offset_estimate",
            ],
            ("vi", 4) => &[
                "range", "speed", "distance", "grab", "delay", "aside", "displace",
            ],
            ("morgana", 4) => &["radius", "tether", "require"],
            _ => &[],
        },
        _ => &[],
    };
    if !common
        .iter()
        .chain(special)
        .all(|&k| a.stats.contains_key(k))
    {
        return false;
    }
    a.stats.iter().all(|(name, values)| {
        let key = name.as_str();
        let optional = match key {
            "contacts" => d == Projectile && a.area.is_none(),
            "queue" => true,
            "center_range" => d == Projectile,
            "origin" | "attack_window" | "fallback" => (champ, slot) == ("ahri", 2),
            _ => false,
        };
        if !optional && !common.contains(&key) && !special.contains(&key) {
            return false;
        }
        let ranked = d == Fan || key == "recharge";
        if values.len() != 1 && (!ranked || values.len() != ranks) {
            return false;
        }
        values.iter().all(|&n| {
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
        })
    })
}

pub(crate) fn valid_spell(a: &Ability, champ: &str, slot: usize, ranks: usize) -> bool {
    use ControlKind::*;
    use Op::*;
    use Recipient::*;
    use School::{Magic, Physical};
    use StatChange::*;
    use Timing::*;
    use Trigger::*;
    if !valid_route(a, champ, slot) {
        return false;
    }
    if !valid_parameters(a, champ, slot, ranks) {
        return false;
    }
    let defs = &a.effects;
    if defs.is_empty()
        || defs.len() > 31
        || !defs.iter().enumerate().all(|(i, e)| {
            if e.cooldown_ms != 0
                || e.radius != 0.
                || !e.valid_header(ranks)
                || defs[..i].iter().any(|x| x.key == e.key)
            {
                return false;
            }
            // Passive refreshes and autonomous hawk/arrow payloads have no
            // rank snapshot. Reject rank durations on those execution paths.
            if !e.duration_by_rank_ms.is_empty() && (slot == 0 || champ == "ashe" && slot >= 3) {
                return false;
            }
            let Some(s) = e.stacking else {
                return e.timing == Once;
            };
            let stacks = e.trigger == OnBleedHit
                || e.trigger == OnShieldPass
                || matches!(e.basic_effects.first(), Some(BasicEffect::Counter {}))
                || (e.trigger == OnSpellHit && e.target == Owner && champ == "ezreal" && slot == 0);
            let independent = e.basic_effects.iter().any(|op| {
                matches!(
                    op,
                    BasicEffect::Control {
                        kind: Root | Stun | Charm | Silence | Ghost | KnockUp
                    } | BasicEffect::DistanceStun { .. }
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
            s.scope == scope
                && s.on_reapply == mode
                && s.max > 0
                && (stacks || s.max == 1)
                && (e.trigger != OnShieldPass || s.max == 2)
                && ((champ, slot) != ("vi", 2) || e.trigger != OnHit || s.max >= 2)
        })
    {
        return false;
    }
    let mut rules = Bindings {
        champ,
        effects: defs,
        ranks,
        used: 0,
    };
    let mut req = |tr, to, when, ops: &[Op]| rules.check(tr, to, when, ops);
    let d = a.program.delivery;
    if a.area.is_some() && !matches!(d, Delivery::Instant | Delivery::Projectile) {
        return false;
    }
    if a.has(Modifier::Recast) && a.area.is_none() {
        return false;
    }
    let ok = match d {
        Delivery::Fan => {
            req(OnProjectileHit, HitTarget, Once, &[Damage(Physical)])
                || req(OnProjectileHit, HitTarget, Once, &[Damage(Magic)])
        }
        Delivery::Instant | Delivery::Projectile if a.area.is_some() => {
            let zone = a.area.as_ref().unwrap();
            if a.target != Aim::Ground
                || a.program.applies != Applies::Enemies
                || a.has(Modifier::OncePerCast)
            {
                return false;
            }
            if d == Delivery::Instant {
                zone.valid(true)
                    && !a.has(Modifier::Recast)
                    && req(OnAreaPulse, AreaEnemies, Once, &[Damage(Magic)])
                    && req(OnSiphon, Owner, Once, &[RefundPercent])
            } else {
                zone.valid(false)
                    && a.has(Modifier::Recast)
                    && req(WhileInsideArea, AreaEnemies, Duration, &[Stat(Slow)])
                    && req(OnAreaEnd, AreaEnemies, Once, &[Damage(Magic)])
            }
        }
        Delivery::Instant => false,
        Delivery::Projectile if a.has(Modifier::Flux) => {
            req(OnMark, HitTarget, Duration, &[Damage(Magic)])
                && req(OnSpellDetonate, Owner, Once, &[Mana])
        }
        Delivery::Projectile => {
            if a.target != Aim::Direction || a.has(Modifier::Shield) {
                return false;
            }
            if !(req(OnProjectileHit, HitTarget, Once, &[Damage(Physical)])
                || req(OnProjectileHit, HitTarget, Once, &[Damage(Magic)]))
            {
                return false;
            }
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
            (!a.has(Modifier::FollowLast)
                || req(OnLastChampionHit, EnemyHero, Duration, &[Control(Root)]))
                && (!a.has(Modifier::SightTrail)
                    || (req(OnMinorHit, HitTarget, Once, &[Damage(Magic)])
                        && req(OnTrail, Ground, Duration, &[Sight])))
        }
        Delivery::Barrier => req(
            OnRelease,
            AllyHero,
            Duration,
            &[Shield(ShieldKind::Magic), Control(ControlImmunity)],
        ),
        Delivery::Return if a.has(Modifier::Shield) => {
            req(OnShieldPass, AllyHero, Duration, &[Shield(ShieldKind::All)])
        }
        Delivery::Return => {
            req(OnProjectileHit, HitTarget, Once, &[Damage(Magic)])
                && req(OnReturnHit, HitTarget, Once, &[Convert])
        }
        Delivery::Blink => {
            req(OnProjectileHit, HitTarget, Once, &[Damage(Magic)])
                && req(OnSpellHit, HitTarget, Duration, &[Control(Reveal)])
        }
        Delivery::Ray => {
            req(OnAreaHit, AreaEnemies, Once, &[Damage(Magic)])
                && req(OnSpellHit, HitTarget, Duration, &[Control(Reveal)])
        }
        Delivery::Circle => {
            req(OnAreaHit, AreaEnemies, Once, &[Damage(Magic)])
                && req(OnSpellHit, HitTarget, Duration, &[Stat(Slow)])
                && req(OnCenterHit, HitTarget, Duration, &[Control(Stun)])
                && req(OnRelease, Ground, Duration, &[Sight])
        }
        Delivery::Empower => match champ {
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
        Delivery::Custom => check_custom(a, champ, slot, &mut rules),
    };
    ok && rules.used.count_ones() as usize == defs.len()
}

fn valid_bleed_reference(defs: &[EffectDefinition]) -> bool {
    let bleed = defs.iter().find(|e| e.trigger == Trigger::OnBleedHit);
    defs.iter().flat_map(|e|&e.basic_effects).any(|op| {
        matches!(op,BasicEffect::ApplyMaxStacks{effect_ref} if bleed.is_some_and(|d|d.key==*effect_ref))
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
            req(OnTrail, Ground, Duration, &[Sight]) && req(OnArrival, Ground, Duration, &[Sight])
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
            req(OnKill, Owner, Once, &[Resists])
                && req(
                    OnRelease,
                    Owner,
                    Duration,
                    &[Shield(ShieldKind::All), Stat(Tenacity)],
                )
                && req(OnRelease, Owner, Duration, &[Stat(DamageReduction)])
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
                && req(OnCast, EnemyHero, Duration, &[Control(Reveal)])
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
        ("ahri", 0) => {
            req(OnMinionOrMonsterKill, Owner, Once, &[Heal, Threshold])
                && req(OnTakedown, Owner, Once, &[Heal])
        }
        ("ahri", 2) => {
            req(OnProjectileHit, HitTarget, Once, &[Damage(Magic)])
                && req(OnRelease, Owner, Duration, &[Stat(DecayingMoveSpeed)])
        }
        ("ahri", 4) => {
            req(OnProjectileHit, HitTarget, Once, &[Damage(Magic)])
                && req(OnTakedown, Owner, Once, &[Extension])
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
                    &[Stat(AttackDamageBonus), MaxStacks],
                )
                && valid_bleed_reference(defs)
        }
        ("darius", 1) => {
            req(OnAreaHit, AreaEnemies, Once, &[Damage(Physical)])
                && req(OnOuterHit, Owner, Once, &[Heal, Cap])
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
                && req(
                    WhileTethered,
                    HitTarget,
                    Once,
                    &[Stat(Slow), Control(Reveal)],
                )
                && req(OnTetherEnd, HitTarget, Duration, &[Control(Stun)])
        }
        _ => false,
    }
}
