//! Equipment contracts shared by build.rs and the native/WASM pack reader.
//! Trigger and recipient identify a binding within an item. JSON order and
//! authoring keys never select game behavior. No string parsing in combat.
use crate::{
    catalog::{BLACK_CLEAVER, Item, School},
    clock::TICK_MS,
    definitions::*,
};

const SPECIAL: &[u16] = &[
    1043,
    1054,
    1056,
    1101,
    1102,
    1103,
    2003,
    2055,
    2420,
    2508,
    3036,
    3044,
    3047,
    3053,
    3057,
    3068,
    BLACK_CLEAVER,
    3072,
    3075,
    3076,
    3077,
    3078,
    3142,
    3145,
    3147,
    3153,
    3157,
    3190,
    4401,
    6631,
    6653,
    6655,
    6660,
    6672,
    6692,
];

fn positive(v: f64) -> bool {
    v.is_finite() && v > 0.
}
fn ratio(v: f64) -> bool {
    positive(v) && v <= 1.
}
fn time(t: u32) -> bool {
    (1..=MAX_MS).contains(&t)
}
fn interval(t: u32) -> bool {
    (TICK_MS..=MAX_MS).contains(&t)
}
fn curve(lo: f64, hi: f64, from: u8, to: u8) -> bool {
    positive(lo) && hi.is_finite() && hi >= lo && from >= 1 && to > from && to <= 18
}
fn values(v: &[f64], n: usize) -> bool {
    v.len() == n && v.iter().copied().all(positive)
}
fn fractions(v: &[f64], n: usize) -> bool {
    v.len() == n && v.iter().copied().all(ratio)
}
fn formula(f: &Formula, inputs: &[Operand]) -> bool {
    f.valid(1) && f.accepts(inputs)
}

fn header(
    e: &EffectDefinition,
    when: Timing,
    scope: Scope,
    mode: Reapply,
    cd: bool,
    area: bool,
) -> bool {
    e.conditions.is_empty()
        && e.triggers.len() == 1
        && e.from.is_none()
        && e.valid_header(1)
        && e.duration_by_rank_ms.is_empty()
        && e.timing == when
        && if cd {
            time(e.cooldown_ms)
        } else {
            e.cooldown_ms == 0
        }
        && if area {
            positive(e.radius)
        } else {
            e.radius == 0.
        }
        && e.stacking.is_none_or(|s| {
            s.scope == scope
                && s.on_reapply == mode
                && if mode == Reapply::AddStackAndRefresh {
                    s.max >= 2
                } else {
                    s.max == 1
                }
        })
}

fn valid_binding(id: u16, e: &EffectDefinition) -> bool {
    if e.triggers.len() != 1 || !e.conditions.is_empty() || e.from.is_some() {
        return false;
    }
    use crate::policies::{Adjustment as A, Curve, Regeneration};
    use BasicEffect::*;
    use ControlKind::{Ghost, Stasis};
    use Operand::*;
    use Recipient::*;
    use School::{Magic, Physical, True};
    use StatChange::*;
    use Trigger::*;
    let adjusted = match (id, e.triggers[0], &e.target) {
        (1103, OutOfCombat, _) => {
            matches!(e.adjustment,Some(A::Rearm{ms,initial_ms}) if time(ms)&&time(initial_ms))
        }
        (3157 | 2420, OnUse, _) => {
            matches!(e.adjustment,Some(A::Consumption{once}) if once==(id==2420))
        }
        (3053, OnLowHealth, _) => {
            matches!(e.adjustment,Some(A::CrossesHealth{fraction}) if ratio(fraction))
        }
        (3068 | 6660, OnCombat, _) => {
            matches!(e.adjustment,Some(A::Minion{ratio}) if positive(ratio))
        }
        (3077 | 6631, OnHit, AreaEnemies) | (6672 | 6692, OnMaxStacks, _) | (6692, OnProc, _) => {
            matches!(e.adjustment,Some(A::Ranged{ratio:r}) if ratio(r))
        }
        (3142, OutOfCombat, _) => matches!(e.adjustment,Some(A::CombatGrace{ms}) if time(ms)),
        (3142, OnUse, _) => matches!(e.adjustment,Some(A::DurationRanged{ms}) if time(ms)),
        (0, OnMonsterHit, _) => {
            matches!(e.adjustment,Some(A::MonsterCombat{outgoing,incoming}) if positive(outgoing)&&ratio(incoming))
        }
        _ => e.adjustment.is_none(),
    };
    if !adjusted
        || e.target_cap.is_some() != (id == 6655 && e.listens(OnAbilityDamage))
        || e.target_cap == Some(0)
        || e.enables.is_some()
        || e.inherit_duration
        || e.threshold.is_some()
        || e.apply_max_to.is_some()
    {
        return false;
    }
    let curve_only = |amount: &Formula| {
        *amount
            == Formula {
                curve: amount.curve,
                monster_multiplier: 1.,
                ..Default::default()
            }
    };
    let level_shield = |amount: &Formula| {
        curve_only(amount)
            && matches!(amount.curve,Some(Curve::Level{low,high,from_level,to_level,missing_hp_multiplier:0.}) if curve(low,high,from_level,to_level))
    };
    let plain = |c: &crate::parameters::CounterChange| {
        *c == crate::parameters::CounterChange {
            name: e.key.clone(),
            add: Some(1),
            ..Default::default()
        }
    };
    let once = |cd, area| header(e, Timing::Once, Scope::Target, Reapply::Refresh, cd, area);
    let timed = |cd, area| {
        header(
            e,
            Timing::Duration,
            if matches!(e.target, Owner | AllyHero) {
                Scope::Target
            } else {
                Scope::SourceTarget
            },
            Reapply::Refresh,
            cd,
            area,
        )
    };
    let counter = || {
        header(
            e,
            Timing::Duration,
            if e.target == Owner {
                Scope::Target
            } else {
                Scope::SourceTarget
            },
            Reapply::AddStackAndRefresh,
            false,
            false,
        )
    };
    let periodic = |scope| {
        header(e, Timing::Periodic, scope, Reapply::Refresh, false, true)
            && e.first_pulse_ms() == e.interval_ms
    };
    match (
        id,
        e.triggers[0],
        e.target.clone(),
        e.basic_effects.as_slice(),
    ) {
        (2003, OnUse, Owner, _)
        | (BLACK_CLEAVER, OnPhysicalDamage, EnemyHero, _)
        | (2508 | 6653, OnAbilityDamage, HitTarget, _) => {
            e.cooldown_ms == 0 && e.radius == 0. && e.valid_standard_item()
        }
        (
            1043,
            OnHit,
            HitTarget,
            [
                Damage {
                    policy: None,
                    damage_type: Physical,
                    amount,
                },
            ],
        )
        | (
            1054 | 1056,
            OnHit,
            Minion,
            [
                Damage {
                    policy: None,
                    damage_type: Physical,
                    amount,
                },
            ],
        ) => once(false, false) && formula(amount, &[]),
        (
            1054,
            OnRegenPulse,
            Owner,
            [
                ResourceRegen(Regeneration::Health {
                    hp5,
                    interval_ms,
                    melee,
                    ranged,
                }),
            ],
        ) => {
            timed(false, false)
                && positive(*hp5)
                && positive(*melee)
                && positive(*ranged)
                && interval(*interval_ms)
        }
        (
            1056,
            OnRegenPulse,
            Owner,
            [
                ResourceRegen(Regeneration::Mana {
                    mana,
                    in_combat,
                    no_mana_ratio,
                    interval_ms,
                }),
            ],
        ) => {
            timed(false, false)
                && positive(*mana)
                && positive(*in_combat)
                && ratio(*no_mana_ratio)
                && interval(*interval_ms)
        }
        (1101..=1103, OnPurchase, Owner, [BindCompanion {}]) => once(false, false),
        (1101, OnRegenPulse, Owner, [UpdateCounter(c)]) => {
            once(false, false)
                && matches!(c.pulse,Some(crate::policies::CounterPulse{amount,limit,interval_ms}) if amount>0&&amount<=limit&&interval(interval_ms))
                && *c
                    == crate::parameters::CounterChange {
                        name: e.key.clone(),
                        pulse: c.pulse,
                        ..Default::default()
                    }
        }
        (
            1101,
            OnChargedHit,
            AreaEnemies,
            [
                Damage {
                    policy: None,
                    damage_type: True,
                    amount,
                },
            ],
        ) => periodic(Scope::SourceTarget) && formula(amount, &[MaxHp]),
        (
            1101,
            OnProc,
            AreaEnemies,
            [
                ModifyStat {
                    scaling: None,
                    stat: Slow,
                    values: v,
                },
            ],
        ) => timed(false, false) && fractions(v, 1),
        (
            1102,
            InBrush,
            Owner,
            [
                ModifyStat {
                    scaling: None,
                    stat: MoveSpeed,
                    values: v,
                },
            ],
        ) => timed(false, false) && values(v, 1),
        (
            1103,
            OutOfCombat,
            Owner,
            [
                Shield {
                    kind: ShieldKind::All,
                    amount,
                },
            ],
        ) => once(false, false) && level_shield(amount),
        (
            2055,
            OnUse,
            Ground,
            [
                PlaceWard(w),
                Vision {
                    radius: Some(radius),
                    lifetime: None,
                    detection: Detection::Standard,
                    occlusion: None,
                },
            ],
        ) => {
            once(true, false)
                && positive(w.health)
                && w.health.fract() == 0.
                && positive(w.range)
                && positive(w.bounty)
                && interval(w.regen_delay_ms)
                && interval(w.regen_interval_ms)
                && positive(*radius)
        }
        (
            2420 | 3157,
            OnUse,
            Owner,
            [
                Control {
                    policy: None,
                    kind: Stasis,
                },
            ],
        ) => timed(id == 3157, false),
        (
            3036,
            OnDamage,
            EnemyHero,
            [
                ModifyStat {
                    stat: DamagePerBonusHealth,
                    values: v,
                    scaling: None,
                },
            ],
        ) => once(false, false) && fractions(v, 2),
        (
            3044 | 3078,
            OnHit,
            Owner,
            [
                ModifyStat {
                    scaling: None,
                    stat: FlatMoveSpeed,
                    values: v,
                },
            ],
        )
        | (
            BLACK_CLEAVER,
            OnPhysicalDamage,
            Owner,
            [
                ModifyStat {
                    scaling: None,
                    stat: FlatMoveSpeed,
                    values: v,
                },
            ],
        ) => timed(false, false) && values(v, 2),
        (
            3047,
            OnHitReceived,
            Owner,
            [
                ModifyStat {
                    scaling: None,
                    stat: DamageReduction,
                    values: v,
                },
            ],
        ) => once(false, false) && fractions(v, 1),
        (
            3053,
            OnStats,
            Owner,
            [
                ModifyStat {
                    scaling: None,
                    stat: BaseAttackDamageRatio,
                    values: v,
                },
            ],
        ) => once(false, false) && values(v, 1),
        (
            3053,
            OnLowHealth,
            Owner,
            [
                Shield {
                    kind: ShieldKind::All,
                    amount,
                },
            ],
        ) => timed(true, false) && formula(amount, &[BonusHp]),
        (
            3057 | 3078,
            OnCast,
            Owner,
            [
                Damage {
                    policy: None,
                    damage_type: Physical,
                    amount,
                },
            ],
        ) => timed(true, false) && formula(amount, &[BaseAd]) && amount.by_rank.is_empty(),
        (
            3068 | 6660,
            OnCombat,
            AreaEnemies,
            [
                Damage {
                    policy: None,
                    damage_type: Magic,
                    amount,
                },
            ],
        ) => periodic(Scope::Target) && formula(amount, &[BonusHp, Operand::Monster]),
        (
            3072,
            OnLifesteal,
            Owner,
            [
                Shield {
                    kind: ShieldKind::Overheal,
                    amount,
                },
            ],
        ) => once(false, false) && level_shield(amount),
        (
            3075 | 3076,
            OnHitReceived,
            Attacker,
            [
                Damage {
                    policy: None,
                    damage_type: Magic,
                    amount,
                },
                ModifyStat {
                    scaling: None,
                    stat: HealingReduction,
                    values: v,
                },
            ],
        ) => timed(false, false) && fractions(v, 1) && formula(amount, &[BonusArmor]),
        (
            3077 | 6631,
            OnHit,
            AreaEnemies,
            [
                Damage {
                    policy: None,
                    damage_type: Physical,
                    amount,
                },
            ],
        ) => once(false, true) && formula(amount, &[Ad]),
        (
            3077,
            OnUse,
            AreaEnemies,
            [
                Damage {
                    policy: None,
                    damage_type: Physical,
                    amount,
                },
            ],
        ) => once(true, true) && formula(amount, &[Ad]),
        (
            3142,
            OutOfCombat,
            Owner,
            [
                ModifyStat {
                    scaling: None,
                    stat: FlatMoveSpeed,
                    values: v,
                },
            ],
        ) => once(false, false) && values(v, 2),
        (
            3142,
            OnUse,
            Owner,
            [
                ModifyStat {
                    scaling: None,
                    stat: MoveSpeed,
                    values: v,
                },
                Control {
                    policy: None,
                    kind: Ghost,
                },
            ],
        ) => timed(true, false) && values(v, 2),
        (
            3145,
            OnDamage,
            EnemyHero,
            [
                Damage {
                    policy: None,
                    damage_type: Magic,
                    amount,
                },
            ],
        ) => once(true, false) && formula(amount, &[]),
        (
            3147 | 6653,
            WhileInCombat,
            Owner,
            [
                ModifyStat {
                    stat: DamageMultiplier,
                    scaling: Some(s),
                    values: v,
                },
            ],
        ) => {
            once(false, false)
                && fractions(v, 1)
                && s.interval_ms.is_some_and(interval)
                && s.stack_limit.is_some_and(|n| n > 0)
        }
        (
            3153,
            OnHit,
            HitTarget,
            [
                Damage {
                    policy: None,
                    damage_type: Physical,
                    amount,
                },
            ],
        ) => {
            once(false, false)
                && curve_only(amount)
                && matches!(amount.curve,Some(Curve::CurrentHealth{melee,ranged,non_hero_cap})if ratio(melee)&&ratio(ranged)&&positive(non_hero_cap))
        }
        (3153, OnHit, EnemyHero, [UpdateCounter(c)]) | (6672, OnHit, Owner, [UpdateCounter(c)]) => {
            counter() && plain(c)
        }
        (
            3153,
            OnMaxStacks,
            EnemyHero,
            [
                ModifyStat {
                    scaling: None,
                    stat: Slow,
                    values: v,
                },
            ],
        ) => timed(true, false) && fractions(v, 1),
        (
            3190,
            OnUse,
            AllyHero,
            [
                Shield {
                    kind: ShieldKind::All,
                    amount,
                },
            ],
        ) => timed(true, true) && level_shield(amount),
        (4401, OnDamageReceived, Owner, [UpdateCounter(c)]) => {
            counter()
                && matches!(c.contact,Some(crate::policies::ContactCharge{magic,control,magic_lockout_ms}) if magic>0&&control>0&&time(magic_lockout_ms))
                && *c
                    == crate::parameters::CounterChange {
                        name: e.key.clone(),
                        contact: c.contact,
                        ..Default::default()
                    }
        }
        (
            4401,
            OnMaxStacks,
            Owner,
            [
                ModifyStat {
                    scaling: None,
                    stat: MagicResist,
                    values: a,
                },
                ModifyStat {
                    scaling: None,
                    stat: MoveSpeed,
                    values: b,
                },
            ],
        ) => once(false, false) && values(a, 1) && values(b, 1),
        (
            6631,
            OnUse,
            AreaEnemies,
            [
                Damage {
                    policy: None,
                    damage_type: Physical,
                    amount,
                },
                ModifyStat {
                    scaling: None,
                    stat: Slow,
                    values: v,
                },
            ],
        ) => timed(true, true) && formula(amount, &[Ad]) && fractions(v, 1),
        (
            6631,
            OnChampionHit,
            Owner,
            [
                ModifyStat {
                    scaling: None,
                    stat: MoveSpeed,
                    values: v,
                },
            ],
        ) => timed(false, false) && values(v, 1),
        (
            6655,
            OnAbilityDamage,
            AreaEnemies,
            [
                Damage {
                    policy: None,
                    damage_type: Magic,
                    amount,
                },
                Bounce {
                    unused_bonus,
                    delay_ms,
                },
            ],
        ) => {
            once(true, true) && formula(amount, &[Ap]) && positive(*unused_bonus) && time(*delay_ms)
        }
        (
            6672,
            OnMaxStacks,
            HitTarget,
            [
                Damage {
                    policy: None,
                    damage_type: Physical,
                    amount,
                },
            ],
        ) => {
            once(false, false)
                && curve_only(amount)
                && matches!(amount.curve,Some(Curve::Level{low,high,from_level,to_level,missing_hp_multiplier}) if curve(low,high,from_level,to_level)&&positive(missing_hp_multiplier))
        }
        (6692, OnDamage, EnemyHero, [UpdateCounter(c)]) => counter() && plain(c),
        (
            6692,
            OnMaxStacks,
            EnemyHero,
            [
                Damage {
                    policy: None,
                    damage_type: Physical,
                    amount,
                },
            ],
        ) => {
            once(true, false)
                && formula(amount, &[MaxHp])
                && amount.by_rank.is_empty()
                && ratio(amount.target_max_hp)
        }
        (
            6692,
            OnProc,
            Owner,
            [
                Shield {
                    kind: ShieldKind::All,
                    amount,
                },
            ],
        ) => timed(false, false) && formula(amount, &[BonusAd]),

        // One definition for all three companions. The evolved effects stay on
        // their originating item, including after it has left the inventory.
        (0, OnPurchase, Owner, [CompanionProgress(c)]) => {
            once(false, false)
                && time(c.first_ms)
                && interval(c.interval_ms)
                && interval(c.evolved_ms)
                && c.upgrade > 0
                && c.evolve > c.upgrade
                && c.final_cost > 0
                && positive(c.bonus_gold)
        }
        (0, OnMonsterHit, Recipient::Monster, [CompanionStrike(c)]) => {
            header(
                e,
                Timing::Periodic,
                Scope::Target,
                Reapply::Refresh,
                false,
                true,
            ) && c.damage_type == True
                && [
                    c.base,
                    c.growth,
                    c.bonus_ad,
                    c.ap,
                    c.bonus_resist,
                    c.bonus_hp,
                    c.heal,
                    c.heal_growth,
                ]
                .into_iter()
                .all(positive)
        }
        (0, OnCampKill, Owner, [CampReward(c)]) => {
            once(false, false)
                && time(c.delay_ms)
                && (1..=18).contains(&c.hp_max_level)
                && [
                    c.xp,
                    c.first_xp,
                    c.hp,
                    c.hp_per_level,
                    c.mana,
                    c.mana_per_level,
                    c.missing_multiplier,
                ]
                .into_iter()
                .all(positive)
        }
        (
            0,
            OnSmite,
            HitTarget,
            [
                SmiteUpgrade(c),
                ModifyStat {
                    scaling: None,
                    stat: Slow,
                    values: v,
                },
            ],
        ) => {
            timed(false, false)
                && fractions(v, 1)
                && positive(c.champion_damage)
                && positive(c.upgraded_damage)
                && positive(c.evolved_damage)
        }
        _ => false,
    }
}

fn valid_set(id: u16, effects: &[EffectDefinition], expected: usize) -> bool {
    effects.len() == expected
        && effects.iter().enumerate().all(|(n, e)| {
            !effects[..n].iter().any(|prev| {
                prev.key == e.key || (prev.triggers == e.triggers && prev.target == e.target)
            }) && valid_binding(id, e)
        })
}

pub(crate) fn valid_item(item: &Item) -> bool {
    let expected = match item.id {
        1101 => 4,
        3153 | 6631 | 6692 => 3,
        1054 | 1056 | 1102 | 1103 | 3053 | BLACK_CLEAVER | 3077 | 3078 | 3142 | 4401 | 6653
        | 6672 => 2,
        id if SPECIAL.contains(&id) => 1,
        _ => 0,
    };
    let companion = matches!(item.id, 1101..=1103);
    if companion != item.stats.contains_key("jungle") {
        return false;
    }
    valid_set(item.id, &item.effects, expected)
        && item.stats.iter().all(|(k, &v)| {
            v.is_finite()
                && v >= 0.
                && match k.as_str() {
                    "jungle" => v == 1.,
                    "hp" | "mana" | "ad" | "ap" | "armor" | "mr" | "crit" | "attack_speed"
                    | "haste" | "lifesteal" | "omnivamp" | "crit_bonus" | "ghost" | "ap_ratio"
                    | "armor_pen" | "lethality" | "magic_pen" | "mana_regen" | "ms"
                    | "ms_percent" | "pct_magic_pen" | "summoner_haste" | "tenacity" => true,
                    _ => false,
                }
        })
}
pub(crate) fn valid(items: &[Item], companion: &[EffectDefinition]) -> bool {
    SPECIAL.iter().all(|&id| items.iter().any(|i| i.id == id))
        && items.iter().all(valid_item)
        && valid_set(0, companion, 4)
}
