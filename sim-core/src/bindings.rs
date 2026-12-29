//! Validate the inputs of a single listener, before creating any World.
//! A graph edge establishes where data can come from. Publishing additionally
//! requires an executor that consumes that data (including the operation flags).
use crate::definitions::*;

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
        Vision { radius: None, .. } => "Vision.radius",
        _ => return None,
    })
}

/// Additional execution requirements that cannot be inferred from event names.
pub(crate) fn check_handlers(spell: &crate::catalog::Ability) -> Result<(), String> {
    if spell.cost.health.is_some() {
        return Err("cost.health: no published health cost contract".into());
    }
    if spell.cost.by_stack.is_some() {
        return Err("cost.by_stack: no published stacked mana contract".into());
    }
    if spell.toggle
        || spell.duration_ms != 0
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
