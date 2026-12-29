//! Validate the inputs of a single listener, before creating any World.
//! A graph edge establishes where data can come from. Publishing additionally
//! requires an executor that consumes that data (including the operation flags).
use crate::definitions::*;

/// Scope linked vision to the actual producer and its one compatible host.
/// Resolution is independent of authored array order.
pub(crate) fn bind_vision(
    defs: &[EffectDefinition],
    rules: &mut [crate::graph::Rule],
) -> Result<(), String> {
    use BasicEffect::*;
    for (i, d) in defs.iter().enumerate() {
        for (j, op) in d.basic_effects.iter().enumerate() {
            let fail = |reason: &str| {
                format!("effects[{i}] {}.basic_effects[{j}].Vision: {reason}", d.key)
            };
            let Vision {
                radius,
                lifetime,
                detection,
                occlusion,
            } = op
            else {
                continue;
            };
            if d.target == Recipient::Ground {
                if d.basic_effects
                    .iter()
                    .filter(|op| matches!(op, Vision { .. }))
                    .count()
                    != 1
                {
                    return Err(fail("duplicate area vision"));
                }
                if radius.is_some_and(|r| !r.is_finite() || r <= 0.) {
                    return Err(fail("radius must be positive and finite"));
                }
                match lifetime {
                    None if d.timing == Timing::Duration => {}
                    Some(Lifetime::SourceArea)
                        if d.timing == Timing::Once
                            && d.triggers == [Trigger::OnAreaStart]
                            && d.valid_header(1)
                            && !d.inherit_duration => {}
                    Some(Lifetime::Impact)
                        if d.timing == Timing::Once
                            && d.valid_header(1)
                            && !d.inherit_duration
                            && d.basic_effects
                                .iter()
                                .any(|op| matches!(op, QueryArea { .. })) => {}
                    _ => {
                        return Err(fail(
                            "area requires a single compatible duration or source lifetime",
                        ));
                    }
                }
                continue;
            }
            if !matches!(d.target, Recipient::HitTarget | Recipient::EnemyHero)
                || radius.is_some()
                || occlusion.is_some()
            {
                return Err(fail("unit reveal cannot specify area radius or occlusion"));
            }
            let siblings =
                |n: usize| rules[n].from == rules[i].from && defs[n].triggers == d.triggers;
            if defs.iter().enumerate().any(|(n, r)| {
                siblings(n)
                    && r.target == d.target
                    && r.basic_effects.iter().enumerate().any(|(k, b)| {
                        (i, j) != (n, k)
                            && matches!(
                                b,
                                Vision { .. }
                                    | Control {
                                        kind: ControlKind::Reveal | ControlKind::RevealDuringDash,
                                        ..
                                    }
                            )
                    })
            }) {
                return Err(fail("duplicate reveal on the same contact"));
            }
            if lifetime.is_none() {
                if d.triggers == [Trigger::WhileTethered]
                    && d.target == Recipient::HitTarget
                    && d.timing == Timing::Once
                    && d.valid_header(1)
                    && !d.inherit_duration
                {
                    continue;
                }
                if d.timing != Timing::Duration
                    || !matches!(
                        d.triggers.as_slice(),
                        [Trigger::OnSpellHit
                            | Trigger::OnProjectileHit
                            | Trigger::OnCast
                            | Trigger::OnProjectileEnd]
                    )
                {
                    return Err(fail("no timed reveal handler for this event"));
                }
                continue;
            }
            if d.target != Recipient::HitTarget
                || !d.conditions.is_empty()
                || d.triggers != [Trigger::OnProjectileHit]
                || rules[i].from.is_none()
                || d.basic_effects.len() != 1
                || d.timing != Timing::Once
                || d.first_pulse_ms.is_some()
                || !d.valid_header(1)
                || d.inherit_duration
            {
                return Err(fail(
                    "expected one HitTarget binding without a second clock",
                ));
            }
            let mut hosts = defs.iter().enumerate().filter(|(n, h)| {
                siblings(*n)
                    && h.conditions.is_empty()
                    && match (lifetime, h.basic_effects.first()) {
                        (
                            Some(Lifetime::SourceDash),
                            Some(Dash {
                                destination: Destination::HitTarget,
                                ..
                            }),
                        ) => h.target == Recipient::Owner && h.timing == Timing::Once,
                        (Some(Lifetime::SourceMark), Some(Mark { .. })) => {
                            h.target == Recipient::HitTarget && h.timing == Timing::Duration
                        }
                        _ => false,
                    }
            });
            let Some((n, _)) = hosts.next() else {
                return Err(fail("missing matching dash or mark on this projectile"));
            };
            if hosts.next().is_some() || rules[n].sight.replace(*detection).is_some() {
                return Err(fail("ambiguous or already bound vision host"));
            }
        }
    }
    Ok(())
}

/// Arrival at a point, including Blink, has no implicit collision victim.
/// A unit dash retains its target. A projectile end needs an explicit selection
/// from its hit history to recover one. A region query can itself supply targets.
fn supplies_unit(
    t: Trigger,
    source: Option<&BasicEffect>,
    rule: &EffectDefinition,
    unit_cast: bool,
) -> bool {
    use Trigger::*;
    match t {
        OnArrival => matches!(
            source,
            Some(
                BasicEffect::Dash {
                    destination: Destination::HitTarget | Destination::LastChampion,
                    ..
                } | BasicEffect::NativeAction {
                    handler: NativeHandler::TargetDash
                }
            )
        ),
        OnProjectileEnd => rule
            .conditions
            .iter()
            .any(|c| matches!(c, Condition::Select(_))),
        OnProjectileArrival | OnTrail | OnAreaStart | OnAreaEnd | OnAreaPulse | OnAreaResolved => {
            false
        }
        OnProjectileHit
        | OnSpellHit
        | OnHit
        | OnCriticalHit
        | OnBasicAttack
        | OnNextAttack
        | OnEmpoweredAttack
        | OnEmpoweredHit
        | OnAreaHit
        | OnCenterHit
        | OnOuterHit
        | OnDashHit
        | OnPathHit
        | OnImpact
        | OnMinorHit
        | OnLastChampionHit
        | OnReturnHit
        | OnShieldPass
        | OnMark
        | OnMarkPulse
        | OnSpellDetonate
        | OnKill
        | OnTakedown
        | OnAbilityDamage
        | OnDamage
        | OnIncomingMagicDamage
        | OnCounterConsume
        | OnMaxStacks
        | OnEffectEnd
        | OnEffectPulse
        | WhileInsideArea
        | OnMarkDetonate
        | OnBleedHit
        | OnPull
        | OnBeamCast
        | OnTetherHit
        | WhileTethered
        | OnTetherEnd => true,
        OnCast | OnRelease => unit_cast,
        _ => false,
    }
}

/// HealthLost is sampled in the post-damage contact handler. A rule applying
/// damage at the same collision has no access to its own future settlement.
fn reads_settled_contact(t: Trigger, rule: &EffectDefinition) -> bool {
    matches!(
        t,
        Trigger::OnProjectileHit | Trigger::OnSpellHit | Trigger::OnHit
    ) && rule.from.is_some()
        && rule.basic_effects.iter().all(|op| {
            matches!(
                op,
                BasicEffect::Control { .. }
                    | BasicEffect::ModifyStat { .. }
                    | BasicEffect::CooldownRefund { .. }
                    | BasicEffect::RestoreMana(crate::policies::Mana::Missing { .. })
            )
        })
}

pub(crate) fn check_inputs(
    rule: &EffectDefinition,
    t: Trigger,
    producer: Option<&EffectDefinition>,
    unit_cast: bool,
) -> Result<(), String> {
    use Condition::*;
    use Trigger::*;
    let source = producer.and_then(|p| p.basic_effects.first());
    // A single owner may refresh its own modifier. A shared target stack
    // cannot silently switch the binding to whichever caster contributed last.
    if t == OnEffectEnd && matches!(source, Some(BasicEffect::ModifyStat { .. })) {
        let p = producer.unwrap();
        if p.timing != Timing::Duration
            || p.target != Recipient::Owner
            || !matches!(
                p.stacking,
                Some(
                    Stacking {
                        scope: Scope::Target | Scope::SourceTarget,
                        max: 1,
                        on_reapply: Reapply::Refresh | Reapply::NewInstance | Reapply::Ignore,
                    } | Stacking {
                        scope: Scope::Independent,
                        max: 1,
                        on_reapply: Reapply::NewInstance,
                    }
                )
            )
        {
            return Err("OnEffectEnd requires an unambiguous modifier instance".into());
        }
    }
    let unit = supplies_unit(t, source, rule, unit_cast);
    if rule.target == Recipient::HitTarget && !unit {
        return Err("target: HitTarget requires a contact or selected unit".into());
    }
    for (i, condition) in rule.conditions.iter().enumerate() {
        // Exhaustive so new predicates cannot silently acquire an input schema.
        let available = match condition {
            HealthLost => reads_settled_contact(t, rule),
            EndReasonIn(v) => EndReason::valid_for(t, v),
            Hero | Minion | Monster | TargetKinds(_) | TargetAlive | Enemy | InRange
            | HasMark(_) | UnmarkedAtHit(_) | ExactStacks(_) => unit,
            Exclude(kinds) => unit && !kinds.is_empty(),
            BasicAttack | BeforeOnHit | CounterTiming { .. } => t == OnHit,
            AttackPhase(_) | CounterReady(_) => t == OnBasicAttack,
            AttackNumber(_) => matches!(t, OnEmpoweredAttack | OnEmpoweredHit),
            AfterDamage => matches!(t, OnAbilityDamage | OnDamage | OnDamageReceived),
            CrossesHealthThreshold(_) => t == BeforeDamage,
            CreditWithin { .. } => t == OnTakedown,
            KilledWith(_) | KillingSpell(_) => t == OnKill,
            AppliedControl { .. } => {
                t == OnEffectEnd && matches!(source, Some(BasicEffect::Control { .. }))
            }
            FromSpell(_) => matches!(t, OnAbilityDamage | OnSpellHit | OnSpellDetonate),
            NearbyCast { .. } | AbilityActivation | NearbyEnemyChampion => t == OnCast,
            PerPhase { .. } => t == OnSpellHit,
            Select(_) => matches!(t, OnProjectileEnd | OnSpellHit),
            MinChampionsHit(_) => t == OnAreaResolved,
            Counter(_) => matches!(t, OnMaxStacks | OnCounterConsume),
            MinCount { .. } => t == OnMarkPulse,
            MovingTowardLowAlly { .. } => t == OnStats,
            // These read owner/world state, not the event payload. The receiver
            // still has to explicitly support the selector in a published pack.
            ActiveEffect(_)
            | InactiveEffect(_)
            | CooldownReady
            | OwnerAlive
            | RecastWindowActive
            | SpellLearned
            | InRiver
            | OutOfCombatWithChampions => true,
        };
        if !available {
            return Err(format!(
                "conditions[{i}] {condition:?}: unavailable input for {:?} on {:?}",
                rule.basic_effects[0].system(),
                rule.target
            ));
        }
    }
    Ok(())
}

/// Incomplete reference data stays inspectable in a draft. The exact same
/// check blocks both a live definition and execution through a partial fixture.
pub(crate) fn missing_input(rule: &EffectDefinition, op: &BasicEffect) -> Option<&'static str> {
    use BasicEffect::*;
    Some(match op {
        SendProjectile(p) if p.selection == Selection::CastTarget && p.speed.is_none() => {
            "SendProjectile.speed"
        }
        Dash {
            destination: Destination::HitTarget,
            speed: None,
            ..
        } if rule.listens(Trigger::OnRelease) => "Dash.speed",
        Displace(d) if d.speed.is_none() => "Displace.speed",
        Displace(d)
            if d.kind == crate::parameters::Movement::KnockBack
                && d.distance.is_none()
                && d.distance_by_rank.is_empty() =>
        {
            "Displace.distance"
        }
        Vision { radius: None, .. } if rule.target == Recipient::Ground => "Vision.radius",
        _ => return None,
    })
}

/// Additional execution requirements that cannot be inferred from event names.
pub(crate) fn check_handlers(
    spell: &crate::catalog::Ability,
    plan: Option<&crate::composition::Plan>,
) -> Result<(), String> {
    if spell.cost.health.is_some() {
        return Err("cost.health: no published health cost contract".into());
    }
    if spell.cost.by_stack.is_some()
        && !matches!(
            plan,
            Some(crate::composition::Plan::Reactive(
                crate::composition::reactive::Contract::StackedBlink
            ))
        )
    {
        return Err("cost.by_stack: no published stacked mana contract".into());
    }
    if spell.toggle
        && !matches!(
            plan,
            Some(crate::composition::Plan::Reactive(
                crate::composition::reactive::Contract::Aura
            ))
        )
        || (spell.duration_ms != 0
            && !matches!(plan, Some(crate::composition::Plan::TimedForm { .. })))
        || spell.windup_multiplier.is_some()
        || spell.ramp.is_some()
        || spell.lethal_indicator.is_some()
    {
        return Err("missing live duration, query or presentation contract".into());
    }
    for (i, rule) in spell.effects.iter().enumerate() {
        let error = |msg: &str| format!("effects[{i}] {}: {msg}", rule.key);
        for (j, condition) in rule.conditions.iter().enumerate() {
            if matches!(
                condition,
                Condition::CreditWithin { .. } | Condition::RecastWindowActive
            ) && (spell.recast.is_none()
                || !rule
                    .basic_effects
                    .iter()
                    .any(|op| matches!(op, BasicEffect::GrantRecast { .. })))
            {
                return Err(error(&format!(
                    "conditions[{j}] {condition:?} requires a recast window and GrantRecast handler"
                )));
            }
        }
        for (j, op) in rule.basic_effects.iter().enumerate() {
            let field = match op {
                BasicEffect::Dodge { .. } => {
                    "Dodge: isolated handler only, missing published defense contract"
                }
                BasicEffect::CreateArea(a) if matches!(a.shape, Shape::Cone) => {
                    "CreateArea.shape: no persistent Cone handler"
                }
                BasicEffect::SendProjectile(p)
                    if matches!(
                        p.interception,
                        InterceptPass::Returning | InterceptPass::Both
                    ) && !matches!(p.mode, FlightMode::Return | FlightMode::ReturnShield) =>
                {
                    "SendProjectile.interception: no return leg"
                }
                _ => continue,
            };
            return Err(error(&format!("basic_effects[{j}].{field}")));
        }
    }
    Ok(())
}
