//! Strict combinations for listeners that use more than one dispatch phase.
//! Match the producer edges and every operand; authored keys can be renamed.
//! World dispatch still uses the precompiled EventIndex.
use super::*;
use crate::parameters::{AttackPermissions, CounterChange, DamagePolicy, Exclusion};
use crate::phases::CooldownStartPolicy;
use crate::policies::MarkMode;
use BasicEffect::*;
use Condition::*;
use Recipient::{AreaEnemies, HitTarget, Owner};
use Trigger::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Contract {
    Curse,
    Aura,
    Retaliation,
    StunningPulse,
    GhostResistance,
    InterruptShot,
    AcceleratingExecute,
    EmpoweredMana,
    ReactiveCone,
    StackedBlink,
    ThresholdShield,
    Hook,
    HasteWindow,
    Uppercut,
    PulseCharges,
}

impl Contract {
    pub fn validate(self, slot: usize, ranks: usize) -> Result<(), String> {
        let expected = match self {
            Self::Curse | Self::GhostResistance | Self::ThresholdShield => 18,
            Self::Aura
            | Self::Retaliation
            | Self::InterruptShot
            | Self::EmpoweredMana
            | Self::ReactiveCone
            | Self::Hook
            | Self::HasteWindow
            | Self::Uppercut => 5,
            Self::StunningPulse
            | Self::StackedBlink
            | Self::PulseCharges
            | Self::AcceleratingExecute => 3,
        };
        if ranks != expected || (slot == 0) != (expected == 18) {
            return Err(format!("{self:?} needs {expected} ranks"));
        }
        Ok(())
    }
}

pub(super) fn check_references(kit: &Kit) -> Result<(), String> {
    if bind(&kit.spells[0]) == Some(Contract::Curse) {
        for rule in &kit.spells[0].effects {
            for c in &rule.conditions {
                if let FromSpell(name) = c {
                    let mut sources = kit.spells[1..].iter().filter(|s| s.name == *name);
                    let want = if rule.conditions.contains(&AfterDamage) {
                        Contract::StunningPulse
                    } else {
                        Contract::Aura
                    };
                    if sources.next().and_then(bind) != Some(want) || sources.next().is_some() {
                        return Err(format!("{}: invalid mark source {name}", kit.key));
                    }
                }
            }
        }
    }
    Ok(())
}

fn numbers(v: &[f64], n: usize) -> bool {
    v.len() == n && v.iter().all(|x| x.is_finite() && *x >= 0.)
}
fn stats(a: &Ability, names: &[&str]) -> bool {
    a.stats.len() == names.len()
        && names.iter().all(|key| {
            a.stats
                .get(*key)
                .is_some_and(|v| numbers(v, 1) && v[0] > 0.)
        })
}
fn simple(f: &Formula, n: usize) -> bool {
    f.valid(n)
        && numbers(&f.by_rank, n)
        && *f
            == Formula {
                by_rank: f.by_rank.clone(),
                ap: f.ap,
                monster_multiplier: 1.,
                ..Default::default()
            }
}
fn refund(op: &BasicEffect) -> bool {
    matches!(op,CooldownRefund{exclude_spell:None,once_per_cast:false,flat_ms,fraction:0.} if (1..=MAX_MS).contains(flat_ms))
}
fn mark(r: &EffectDefinition, mode: MarkMode) -> Option<&str> {
    match r.basic_effects.as_slice() {
        [
            Mark {
                name,
                mode: m,
                radius: None,
                enables: None,
                end: None,
            },
        ] if *m == mode && !name.is_empty() => Some(name),
        _ => None,
    }
}

// One-to-one matching. Reject extra listeners and duplicate bindings.
struct Rules<'a>(Vec<&'a EffectDefinition>);
impl<'a> Rules<'a> {
    fn take(
        &mut self,
        from: Option<&EffectDefinition>,
        event: Trigger,
        target: Recipient,
        when: Timing,
        cond: impl Fn(&[Condition]) -> bool,
    ) -> Option<&'a EffectDefinition> {
        let i = self.0.iter().position(|r| {
            r.from.as_ref() == from.map(|f| &f.key)
                && r.triggers == [event]
                && r.target == target
                && r.timing == when
                && cond(&r.conditions)
        })?;
        Some(self.0.swap_remove(i))
    }
    fn once(
        &mut self,
        from: Option<&EffectDefinition>,
        event: Trigger,
        target: Recipient,
    ) -> Option<&'a EffectDefinition> {
        self.take(from, event, target, Timing::Once, <[Condition]>::is_empty)
    }
}

fn charged_mana(a: &Ability, r: &mut Rules<'_>) -> Option<Contract> {
    let arm = r.take(
        None,
        OnRelease,
        Owner,
        Timing::Duration,
        <[Condition]>::is_empty,
    )?;
    let [
        EmpowerAttack {
            reset_attack: true,
            permissions: Some(p),
            cone: false,
        },
    ] = arm.basic_effects.as_slice()
    else {
        return None;
    };
    let range = a.stats["range_bonus"][0];
    if *p
        != (AttackPermissions {
            uncancellable_windup: Some(true),
            bonus_range: Some(range),
            ..Default::default()
        })
    {
        return None;
    }
    let passive = r.take(
        None,
        OnHit,
        HitTarget,
        Timing::Once,
        |c| matches!(c,[InactiveEffect(k)] if k==&arm.key),
    )?;
    let no_buildings = |c: &[Condition]| matches!(c,[Exclude(v)] if v==&[Exclusion::Structure]);
    let hit = r.take(
        Some(arm),
        OnEmpoweredHit,
        HitTarget,
        Timing::Once,
        no_buildings,
    )?;
    let gain = r.take(Some(arm), OnEmpoweredHit, Owner, Timing::Once, no_buildings)?;
    let [
        RestoreMana(crate::policies::Mana::Missing {
            missing_mana_by_rank,
            vs_champion_multiplier,
        }),
    ] = gain.basic_effects.as_slice()
    else {
        return None;
    };
    (numbers(missing_mana_by_rank, 5)
        && *vs_champion_multiplier > 0.
        && vs_champion_multiplier.is_finite()
        && [(passive, 1), (hit, 5)].into_iter().all(|(rule, n)| {
            matches!(rule.basic_effects.as_slice(),
           [Damage{damage_type:School::Magic,amount,policy:None}] if simple(amount,n))
        }))
    .then_some(Contract::EmpoweredMana)
}

fn blink(a: &Ability, r: &mut Rules<'_>) -> Option<Contract> {
    let cost = a.cost.by_stack.as_ref()?;
    let movement = r.once(None, OnRelease, Owner)?;
    let hit = r.once(Some(movement), OnArrival, AreaEnemies)?;
    let charge = r.take(
        Some(movement),
        OnArrival,
        Owner,
        Timing::Duration,
        <[Condition]>::is_empty,
    )?;
    let [UpdateCounter(c)] = charge.basic_effects.as_slice() else {
        return None;
    };
    let [
        Damage {
            damage_type: School::Magic,
            amount: f,
            policy: Some(policy),
        },
    ] = hit.basic_effects.as_slice()
    else {
        return None;
    };
    let extra = policy.bonus_per_stack.as_ref()?;
    let limit = charge.stacking?.max;
    (matches!(movement.basic_effects.as_slice(), [Blink {}])
        && limit > 0
        && cost.replaces_base_cost
        && !cost.counter.is_empty()
        && numbers(&cost.cost_by_stack, usize::from(limit) + 1)
        && a.cost.mana == [cost.cost_by_stack[0]]
        && cost.counter == extra.counter
        && *c
            == CounterChange {
                name: cost.counter.clone(),
                after_damage: Some(true),
                add: Some(1),
                ..Default::default()
            }
        && extra.use_precast_stacks
        && numbers(&extra.by_rank, 3)
        && extra.ap >= 0.
        && extra.max_mana >= 0.
        && **policy
            == DamagePolicy {
                bonus_per_stack: Some(extra.clone()),
                ..Default::default()
            }
        && numbers(&f.by_rank, 3)
        && f.valid(3)
        && *f
            == Formula {
                by_rank: f.by_rank.clone(),
                ap: f.ap,
                max_mana: f.max_mana,
                monster_multiplier: 1.,
                ..Default::default()
            })
    .then_some(Contract::StackedBlink)
}

fn cone(a: &Ability, r: &mut Rules<'_>) -> Option<Contract> {
    let search = r.once(None, OnRelease, Owner)?;
    let hit = r.once(Some(search), OnAreaHit, AreaEnemies)?;
    let slow = r.take(
        Some(search),
        OnAreaHit,
        AreaEnemies,
        Timing::Duration,
        <[Condition]>::is_empty,
    )?;
    let trigger=r.take(None,OnCast,Owner,Timing::Once,|c|matches!(c,
        [NearbyCast{radius,champion_only:true,includes_caster:true,exclude}] if
         *radius==a.stats["cast_detection_radius"][0] && exclude.len()==3 &&
         [Exclusion::Untargetable,Exclusion::Toggle,Exclusion::Transformation].iter().all(|x|exclude.contains(x))))?;
    (a.stats["angle"][0]<=360. &&
     matches!(search.basic_effects.as_slice(),[QueryArea{shape:Shape::Cone,travel:None,delay_ms:0,delay_from:DelayFrom::Release}]) &&
     matches!(trigger.basic_effects.as_slice(),[op] if refund(op)) &&
     matches!(hit.basic_effects.as_slice(),[Damage{damage_type:School::Magic,amount,policy:None}] if simple(amount,5)) &&
     matches!(slow.basic_effects.as_slice(),[ModifyStat{stat:StatChange::Slow,scaling:None,values}] if numbers(values,5)&&values.iter().all(|v| *v<=1.))
    ).then_some(Contract::ReactiveCone)
}

fn accelerating(a: &Ability, r: &mut Rules<'_>) -> Option<Contract> {
    let filter = a.target_filter?;
    let launch = r.once(None, OnRelease, Owner)?;
    let [SendProjectile(p)] = launch.basic_effects.as_slice() else {
        return None;
    };
    let hit = r.once(Some(launch), OnProjectileHit, Recipient::EnemyHero)?;
    let [
        Damage {
            damage_type: School::Magic,
            amount: f,
            policy: None,
        },
    ] = hit.basic_effects.as_slice()
    else {
        return None;
    };
    (filter.team == TargetTeam::Enemy
        && filter.kinds == [Kind::Hero].into_iter().collect()
        && p.speed
            .is_some_and(|v| v > 0. && v <= a.stats["max_speed"][0])
        && *p
            == ProjectileSpec {
                speed: p.speed,
                trajectory: Trajectory::Homing,
                selection: Selection::CastTarget,
                ..Default::default()
            }
        && f.valid(3)
        && numbers(&f.by_rank, 3)
        && numbers(&f.ap_by_rank, 3)
        && f.missing_hp_cap.is_some()
        && *f
            == Formula {
                by_rank: f.by_rank.clone(),
                ap_by_rank: f.ap_by_rank.clone(),
                missing_hp_multiplier: f.missing_hp_multiplier,
                missing_hp_cap: f.missing_hp_cap,
                monster_multiplier: 1.,
                ..Default::default()
            })
    .then_some(Contract::AcceleratingExecute)
}

fn targeted(a: &Ability, r: &mut Rules<'_>) -> Option<Contract> {
    let filter = a.target_filter?;
    if filter.team != TargetTeam::Enemy
        || !filter.kinds.contains(Kind::Hero)
        || Kind::ALL.iter().any(|&k| {
            filter.kinds.contains(k)
                != !matches!(
                    k.group(),
                    crate::catalog::UnitGroup::Structure | crate::catalog::UnitGroup::Ward
                )
        })
    {
        return None;
    }
    let launch = r.once(None, OnRelease, Owner)?;
    let [SendProjectile(p)] = launch.basic_effects.as_slice() else {
        return None;
    };
    let shield = r.take(
        None,
        OnCast,
        Owner,
        Timing::Duration,
        <[Condition]>::is_empty,
    )?;
    let hit = r.once(Some(launch), OnProjectileHit, HitTarget)?;
    (p.speed.is_some_and(|v|v>0. && v.is_finite()) &&
        *p==ProjectileSpec{speed:p.speed,trajectory:Trajectory::Homing,selection:Selection::CastTarget,..Default::default()} &&
        matches!(shield.basic_effects.as_slice(),[Shield{kind:ShieldKind::Magic,amount}] if simple(amount,5)) &&
        matches!(hit.basic_effects.as_slice(),[Damage{damage_type:School::Magic,amount,policy:None},Control{kind:ControlKind::InterruptChannel,policy:None}] if simple(amount,5))
    ).then_some(Contract::InterruptShot)
}

fn uppercut(r: &mut Rules<'_>) -> Option<Contract> {
    let arm = r.take(
        None,
        OnRelease,
        Owner,
        Timing::Duration,
        <[Condition]>::is_empty,
    )?;
    let [
        EmpowerAttack {
            reset_attack: true,
            permissions: Some(p),
            cone: false,
        },
    ] = arm.basic_effects.as_slice()
    else {
        return None;
    };
    let dmg = r.once(Some(arm), OnEmpoweredHit, HitTarget)?;
    let [
        Damage {
            policy: Some(policy),
            amount,
            damage_type: School::Physical,
        },
    ] = dmg.basic_effects.as_slice()
    else {
        return None;
    };
    let lift=r.take(Some(arm),OnEmpoweredHit,HitTarget,Timing::Duration,|c|matches!(c,[Exclude(v)] if v.len()==3 && [Exclusion::Structure,Exclusion::JunglePlant,Exclusion::Ward].iter().all(|x|v.contains(x))))?;
    (*p == AttackPermissions {
        uncancellable_windup: Some(true),
        consume_only_if: Some(crate::parameters::ContactRequirement::KnockUpApplied),
        ..Default::default()
    } && **policy
        == DamagePolicy {
            can_crit: Some(true),
            ..Default::default()
        }
        && amount.valid(5)
        && *amount
            == Formula {
                ad: amount.ad,
                ap: amount.ap,
                monster_multiplier: 1.,
                ..Default::default()
            }
        && matches!(
            lift.basic_effects.as_slice(),
            [Control {
                kind: ControlKind::KnockUp,
                policy: None
            }]
        ))
    .then_some(Contract::Uppercut)
}

fn hook(a: &Ability, r: &mut Rules<'_>) -> Option<Contract> {
    use crate::parameters::{Action, Anchor, ControlPolicy, End, Movement};
    let launch = r.once(None, OnRelease, Owner)?;
    let [SendProjectile(p)] = launch.basic_effects.as_slice() else {
        return None;
    };
    let lock = p.owner_lockout.as_ref()?;
    let dmg = r.once(Some(launch), OnProjectileHit, HitTarget)?;
    let stun = r.take(
        Some(launch),
        OnProjectileHit,
        HitTarget,
        Timing::Duration,
        <[Condition]>::is_empty,
    )?;
    let post = r.take(
        Some(launch),
        OnProjectileHit,
        Owner,
        Timing::Duration,
        <[Condition]>::is_empty,
    )?;
    let pull = r.take(
        Some(launch),
        OnProjectileHit,
        HitTarget,
        Timing::Once,
        |c| c == [TargetAlive],
    )?;
    let [
        Displace(move_to),
        Control {
            kind: ControlKind::Reveal,
            policy: Some(reveal),
        },
    ] = pull.basic_effects.as_slice()
    else {
        return None;
    };
    let v = |k: &str| a.stats[k][0];
    (lock.actions.len()==2 && lock.actions.contains(&Action::Move)&&lock.actions.contains(&Action::Attack)
        && *p==ProjectileSpec{owner_lockout:Some(lock.clone()),once_per_cast:true,..Default::default()}
        && v("edge_range")<v("missile_range") && v("missile_range")<v("range") && v("contacts")==1.
        && v("end_rectangle_width")<=2.*v("radius")
        && matches!(dmg.basic_effects.as_slice(),[Damage{amount,damage_type:School::Magic,policy:None}] if simple(amount,5))
        && matches!(stun.basic_effects.as_slice(),[Control{kind:ControlKind::Stun,policy:None}])
        && matches!(post.basic_effects.as_slice(),[Lockout(post)] if post==lock)
        && *reveal==ControlPolicy{until:Some(End::Pull),..Default::default()}
        && move_to.kind==Movement::Pull && move_to.caster_position_at==Some(Anchor::CastStart)
        && move_to.distance.is_none() && move_to.max_distance.is_none() && move_to.distance_by_rank.is_empty()
        && move_to.secondary_direction.is_none() && move_to.origin.is_none() && move_to.through_terrain.is_none()
        && move_to.speed==Some(v("pull_speed")) && move_to.max_airborne_ms.is_some_and(|n|n>0&&n<=MAX_MS)
        && move_to.offset_in_front_of_caster.is_some_and(|n|n>=0. && n<v("range"))).then_some(Contract::Hook)
}

fn haste(r: &mut Rules<'_>) -> Option<Contract> {
    let mut attack = None;
    let mut movement = None;
    for _ in 0..2 {
        let rule = r.take(
            None,
            OnRelease,
            Owner,
            Timing::Duration,
            <[Condition]>::is_empty,
        )?;
        match rule.basic_effects.as_slice() {
            [
                ModifyStat {
                    stat: StatChange::AttackSpeed,
                    values,
                    scaling: None,
                },
            ] if numbers(values, 5) => attack = Some(rule),
            [
                ModifyStat {
                    stat: StatChange::MoveSpeed,
                    values,
                    scaling: Some(s),
                },
            ] if numbers(values, 5)
                && s.linear_decay_ms
                    .is_some_and(|n| n > 0 && n <= rule.duration_ms)
                && s.decay_to
                    .is_some_and(|n| n >= 0. && values.iter().all(|v| *v >= n))
                && **s
                    == Scaling {
                        linear_decay_ms: s.linear_decay_ms,
                        decay_to: s.decay_to,
                        ..Default::default()
                    } =>
            {
                movement = Some(rule)
            }
            _ => return None,
        }
    }
    let attack = attack?;
    let slow = r.take(
        Some(attack),
        OnEffectEnd,
        Owner,
        Timing::Duration,
        |c| matches!(c,[EndReasonIn(reasons)] if reasons==&[EndReason::Expired]),
    )?;
    (attack.duration_ms==movement?.duration_ms && matches!(slow.basic_effects.as_slice(),[ModifyStat{stat:StatChange::Slow,values,scaling:None}] if numbers(values,1)&&values[0]<=1.)).then_some(Contract::HasteWindow)
}

fn charges(r: &mut Rules<'_>) -> Option<Contract> {
    let search = r.once(None, OnRelease, Owner)?;
    let stack = r.take(None, OnHit, HitTarget, Timing::Once, |c| {
        c.len() == 2 && c.contains(&BasicAttack) && c.contains(&CooldownReady)
    })?;
    let [UpdateCounter(add)] = stack.basic_effects.as_slice() else {
        return None;
    };
    let pulse = r.take(
        Some(stack),
        OnMarkPulse,
        HitTarget,
        Timing::Periodic,
        |c| matches!(c,[MinCount{counter,stacks:1}] if counter==&add.name),
    )?;
    let [
        UpdateCounter(take),
        Damage {
            damage_type: School::Magic,
            amount: f,
            policy: None,
        },
    ] = pulse.basic_effects.as_slice()
    else {
        return None;
    };
    let remove = r.take(
        Some(search),
        OnAreaHit,
        AreaEnemies,
        Timing::Once,
        |c| matches!(c,[Exclude(v)] if v==&[Exclusion::Monster]),
    )?;
    let hit = r.once(Some(search), OnAreaHit, AreaEnemies)?;
    let cc = r.take(
        Some(search),
        OnAreaHit,
        AreaEnemies,
        Timing::Duration,
        <[Condition]>::is_empty,
    )?;
    (matches!(search.basic_effects.as_slice(),[QueryArea{shape:Shape::Circle,travel:None,delay_ms:0,delay_from:DelayFrom::Release}])
        && !add.name.is_empty() && *add==CounterChange{name:add.name.clone(),add:Some(1),accumulate:Some(true),..Default::default()}
        && *take==CounterChange{name:add.name.clone(),consume:Some(1),..Default::default()}
        && numbers(&f.by_rank,3)&&numbers(&f.ap_by_rank,3)&&f.valid(3)
        && *f==Formula{by_rank:f.by_rank.clone(),ap_by_rank:f.ap_by_rank.clone(),max_mana:f.max_mana,monster_multiplier:1.,..Default::default()}
        && matches!(remove.basic_effects.as_slice(),[RemoveShields{damage_mitigating_only:true,before_damage:true,ignores_spell_shield:true}])
        && matches!(hit.basic_effects.as_slice(),[Damage{damage_type:School::Magic,amount,policy:None}] if simple(amount,3))
        && matches!(cc.basic_effects.as_slice(),[Control{kind:ControlKind::Silence,policy:None}])).then_some(Contract::PulseCharges)
}

// Count-limited pulses end when the final charge is consumed.
fn valid_clock(r: &EffectDefinition) -> bool {
    if r.triggers == [OnMarkPulse] {
        return r.timing == Timing::Periodic
            && r.stacking.is_none()
            && r.duration_ms == 0
            && (crate::clock::TICK_MS..=MAX_MS).contains(&r.interval_ms)
            && r.first_pulse_ms == Some(r.interval_ms);
    }
    r.first_pulse_ms.is_none() && r.interval_ms == 0 && r.valid_timing(1, 0)
}

pub(super) fn bind(a: &Ability) -> Option<Contract> {
    use Contract::*;
    if a.channel.is_some()
        || a.charge.is_some()
        || a.recast.is_some()
        || a.ammo.is_some()
        || a.windup_multiplier.is_some()
        || a.duration_ms != 0
        || a.cooldown_scale.is_some()
        || a.cooldown_modifier.is_some()
        || a.can_move_during_cast
        || a.lethal_indicator.is_some()
        || a.ramp.is_some()
        || a.cost.health.is_some()
        || a.effects.is_empty()
    {
        return None;
    }
    if a.effects.iter().any(|r| {
        !r.valid_arrays()
            || r.area_query.is_some()
            || r.threshold.is_some()
            || r.adjustment.is_some()
            || r.target_cap.is_some()
            || r.apply_max_to.is_some()
            || r.enables.is_some()
            || r.cooldown_ms != 0
            || r.radius != 0.
            || !r.duration_by_rank_ms.is_empty()
            || r.inherit_duration
            || !valid_clock(r)
            || r.stacking.is_some_and(|s| {
                if r.triggers == [OnArrival]
                    && matches!(r.basic_effects.as_slice(), [UpdateCounter(_)])
                {
                    (s.scope, s.on_reapply) != (Scope::Target, Reapply::AddStackAndRefresh)
                } else if s.max != 1 {
                    true
                } else if r
                    .basic_effects
                    .iter()
                    .any(|op| matches!(op, Control { .. } | Lockout(_)))
                {
                    (s.scope, s.on_reapply) != (Scope::Independent, Reapply::NewInstance)
                } else {
                    (s.scope, s.on_reapply)
                        != (
                            if r.target == Owner {
                                Scope::Target
                            } else {
                                Scope::SourceTarget
                            },
                            Reapply::Refresh,
                        )
                }
            })
    }) {
        return None;
    }
    let mut rules = Rules(a.effects.iter().collect());
    let result = match a.target_type {
        TargetType::Passive
            if stats(a, &["static_cd"])
                && a.stats["static_cd"] == [1.]
                && a.cast == 0.
                && a.cd.len() == 1
                && a.cd[0] > 0.
                && a.cost.mana == [0.] =>
        {
            let shield = rules.take(None, BeforeDamage, Owner, Timing::Duration, |c| {
                c.len() == 2
                    && c.contains(&CooldownReady)
                    && c.iter()
                        .any(|v| matches!(v,CrossesHealthThreshold(n) if *n>0. && *n<1.))
            })?;
            matches!(shield.basic_effects.as_slice(),[Shield{kind:ShieldKind::All,amount}] if amount.max_mana>0. &&
                *amount==Formula{max_mana:amount.max_mana,monster_multiplier:1.,..Default::default()}).then_some(ThresholdShield)?
        }
        TargetType::Direction
            if stats(
                a,
                &[
                    "range",
                    "edge_range",
                    "missile_range",
                    "radius",
                    "end_rectangle_width",
                    "speed",
                    "pull_speed",
                    "contacts",
                ],
            ) =>
        {
            hook(a, &mut rules)?
        }
        TargetType::SelfCast
            if stats(a, &[])
                && a.cast == 0.
                && a.cooldown_start == CooldownStartPolicy::EffectEnd =>
        {
            uppercut(&mut rules)?
        }
        TargetType::SelfCast if stats(a, &[]) && a.cast == 0. => haste(&mut rules)?,
        TargetType::SelfCast
            if stats(a, &["radius"]) && a.effects.iter().any(|r| r.listens(OnMarkPulse)) =>
        {
            charges(&mut rules)?
        }
        TargetType::Unit if stats(a, &["range"]) => targeted(a, &mut rules)?,
        TargetType::Unit if stats(a, &["range", "acceleration", "max_speed"]) => {
            accelerating(a, &mut rules)?
        }
        TargetType::Direction if stats(a, &["radius", "angle", "cast_detection_radius"]) => {
            cone(a, &mut rules)?
        }
        TargetType::SelfCast if stats(a, &["range_bonus"]) && a.cast == 0. => {
            charged_mana(a, &mut rules)?
        }
        TargetType::Ground if stats(a, &["range", "radius"]) && a.cost.by_stack.is_some() => {
            blink(a, &mut rules)?
        }
        TargetType::Passive
            if a.cast == 0.
                && a.cost.mana == [0.]
                && a.cd == [0.]
                && stats(a, &[])
                && a.effects.len() == 1 =>
        {
            let rule = rules.once(None, OnStats, Owner)?;
            matches!(rule.basic_effects.as_slice(),[ModifyStat{stat:StatChange::MagicDamageReduction,scaling:None,values},
               Control{kind:ControlKind::Ghost,policy:None}] if numbers(values,1)&&values[0]<=1.).then_some(GhostResistance)?
        }
        TargetType::Passive
            if a.cast == 0. && a.cost.mana == [0.] && a.cd == [0.] && stats(a, &[]) =>
        {
            let initial = rules.take(None, OnHit, HitTarget, Timing::Duration, |c| {
                c.len() == 2 && c.contains(&BasicAttack) && c.contains(&BeforeOnHit)
            })?;
            let name = mark(initial, MarkMode::Apply)?;
            let after = rules.take(None, OnAbilityDamage, HitTarget, Timing::Duration, |c| {
                c.len() == 2
                    && c.contains(&AfterDamage)
                    && c.iter().any(|v| matches!(v, FromSpell(_)))
            })?;
            let has = HasMark(name.to_owned());
            let refresh = rules.take(None, OnAbilityDamage, HitTarget, Timing::Once, |c| {
                c.len() == 2 && c.contains(&has) && c.iter().any(|v| matches!(v, FromSpell(_)))
            })?;
            let bonus = rules.take(None, OnIncomingMagicDamage, HitTarget, Timing::Once, |c| {
                c == std::slice::from_ref(&has)
            })?;
            let [
                Damage {
                    damage_type: School::True,
                    amount,
                    policy: None,
                },
            ] = bonus.basic_effects.as_slice()
            else {
                return None;
            };
            (mark(after, MarkMode::Upsert) == Some(name)
                && initial.duration_ms == after.duration_ms
                && mark(refresh, MarkMode::Refresh) == Some(name)
                && amount.pre_mitigation_magic > 0.
                && amount.valid(1)
                && *amount
                    == Formula {
                        pre_mitigation_magic: amount.pre_mitigation_magic,
                        monster_multiplier: 1.,
                        ..Default::default()
                    })
            .then_some(Curse)?
        }
        TargetType::SelfCast
            if a.toggle
                && stats(a, &["static_cd"])
                && a.stats["static_cd"] == [1.]
                && a.cast == 0.
                && a.cost.mana == [0.]
                && a.cost.per_second > 0.
                && a.cost.stop_when_unaffordable =>
        {
            let field = rules.once(None, OnToggleOn, Owner)?;
            let [CreateArea(z)] = field.basic_effects.as_slice() else {
                return None;
            };
            let pulse = rules.once(Some(field), OnAreaPulse, AreaEnemies)?;
            let [
                Damage {
                    damage_type: School::Magic,
                    amount: f,
                    policy: None,
                },
            ] = pulse.basic_effects.as_slice()
            else {
                return None;
            };
            (z.follows()
                && z.lifetime == AreaLifetime::WhileSourceActive
                && matches!(z.shape, Shape::Circle)
                && z.radius_per_bonus_size_percent == 0.
                && z.delay_ms == 0
                && z.duration_ms == 0
                && z.max_pulses.is_none()
                && z.overlap == Overlap::Independent
                && z.interval_ms >= crate::clock::TICK_MS
                && z.first_pulse_ms.unwrap_or(z.interval_ms) <= z.interval_ms
                && z.radius.is_finite()
                && z.radius > 0.
                && f.valid(5)
                && numbers(&f.by_rank, 1)
                && numbers(&f.max_hp_by_rank, 5)
                && *f
                    == Formula {
                        by_rank: f.by_rank.clone(),
                        max_hp_by_rank: f.max_hp_by_rank.clone(),
                        target_max_hp_ap: f.target_max_hp_ap,
                        monster_multiplier: 1.,
                        ..Default::default()
                    })
            .then_some(Aura)?
        }
        TargetType::SelfCast if stats(a, &["radius"]) => {
            let search = rules.once(None, OnRelease, Owner)?;
            let [
                QueryArea {
                    shape: Shape::Circle,
                    travel: None,
                    delay_ms: 0,
                    delay_from: DelayFrom::Release,
                },
            ] = search.basic_effects.as_slice()
            else {
                return None;
            };
            let hit = rules.once(Some(search), OnAreaHit, AreaEnemies)?;
            match hit.basic_effects.as_slice() {
                [
                    Damage {
                        damage_type: School::Magic,
                        amount,
                        policy: None,
                    },
                ] if simple(amount, 5) => {
                    let reduction = rules.once(None, BeforeDamage, Owner)?;
                    let [
                        ReduceDamage {
                            damage_type: School::Physical,
                            amount: f,
                            max_damage_fraction,
                            pre_mitigation: true,
                        },
                    ] = reduction.basic_effects.as_slice()
                    else {
                        return None;
                    };
                    let [op] = rules
                        .once(None, OnHitReceived, Owner)?
                        .basic_effects
                        .as_slice()
                    else {
                        return None;
                    };
                    (refund(op)
                        && (0.0..=1.0).contains(max_damage_fraction)
                        && numbers(&f.by_rank, 5)
                        && f.valid(5)
                        && *f
                            == Formula {
                                by_rank: f.by_rank.clone(),
                                bonus_armor: f.bonus_armor,
                                bonus_mr: f.bonus_mr,
                                monster_multiplier: 1.,
                                ..Default::default()
                            })
                    .then_some(Retaliation)?
                }
                [
                    Damage {
                        damage_type: School::Magic,
                        amount,
                        policy: None,
                    },
                    Control {
                        kind: ControlKind::KnockDown,
                        policy: None,
                    },
                ] if simple(amount, 3) => {
                    let cc = rules.take(
                        Some(search),
                        OnAreaHit,
                        AreaEnemies,
                        Timing::Duration,
                        <[Condition]>::is_empty,
                    )?;
                    matches!(
                        cc.basic_effects.as_slice(),
                        [Control {
                            kind: ControlKind::Stun,
                            policy: None
                        }]
                    )
                    .then_some(StunningPulse)?
                }
                _ => return None,
            }
        }
        _ => return None,
    };
    let ranks = if matches!(
        result,
        StunningPulse | StackedBlink | PulseCharges | AcceleratingExecute
    ) {
        3
    } else {
        5
    };
    let start = if matches!(result, EmpoweredMana | Uppercut) {
        CooldownStartPolicy::EffectEnd
    } else {
        CooldownStartPolicy::Cast
    };
    (rules.0.is_empty()
        && a.cost.by_stack.is_some() == (result == StackedBlink)
        && a.indicator.as_deref() == (result == ReactiveCone).then_some("cone")
        && a.cooldown_start == start
        && (a.toggle == (result == Aura))
        && (a.toggle || (a.cost.per_second == 0. && !a.cost.stop_when_unaffordable))
        && [1, ranks].contains(&a.cd.len())
        && [1, ranks].contains(&a.cost.mana.len()))
    .then_some(result)
}
