//! The authoring keys are local to a single definition. Resolve every edge
//! before simulating. No strings or hash lookups in event dispatch.
use crate::definitions::*;
use serde::Serialize;

pub type RuleId = u8;
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Rule {
    pub from: Option<RuleId>,
    pub target_ref: Option<RuleId>,
    pub base_hit: Option<RuleId>,
    pub ramp_from: Option<RuleId>,
}

#[derive(Clone, Debug)]
pub(crate) struct EventIndex {
    pub by_event: [u32; Trigger::COUNT],
    pub actions: u32,
    pub incomplete: bool,
    pub rules: Box<[Rule]>,
    // Index 0 is an entry (no from). Index 1+i is the set of rules
    // listening to the object produced by i.
    by_source: Box<[u32]>,
}

fn required_source(t: Trigger) -> bool {
    use Trigger::*;
    matches!(
        t,
        OnProjectileHit
            | OnProjectileArrival
            | OnProjectileEnd
            | OnArrival
            | OnTrail
            | OnDashHit
            | OnPathHit
            | OnLastChampionHit
            | OnReturnHit
            | OnShieldPass
            | OnMinorHit
            | OnAreaStart
            | OnAreaEnd
            | OnAreaHit
            | OnCenterHit
            | OnOuterHit
            | OnImpact
            | OnAreaPulse
            | WhileInsideArea
            | OnChannelComplete
            | OnEffectEnd
            | OnEffectPulse
            | WhileToggled
            | OnMarkPulse
            | OnDodge
            | OnEmpoweredAttack
            | OnCounterConsume
            | OnAreaResolved
    )
}

fn emits(op: &BasicEffect, t: Trigger) -> bool {
    use BasicEffect::*;
    use Trigger::*;
    match op {
        SendProjectile(p) => match t {
            OnProjectileEnd => true,
            OnProjectileArrival => p.mode == FlightMode::Ground,
            OnProjectileHit | OnSpellHit | OnMark | OnLastChampionHit | OnMinorHit | OnTrail => {
                !matches!(p.mode, FlightMode::Ground | FlightMode::ReturnShield)
            }
            OnHit => p.on_hit,
            OnShieldPass => p.mode == FlightMode::ReturnShield,
            OnReturnHit => p.mode == FlightMode::Return,
            _ => false,
        },
        ReturnEffect { .. } => t == OnReturnHit,
        Channel {} => t == OnChannelComplete,
        UpdateCounter(change) => {
            t == OnMarkPulse
                || (t == OnCounterConsume && change.consume_on_next_hit_at_stacks.is_some())
        }
        Control {
            kind: ControlKind::KnockUp,
            ..
        } => t == OnEffectEnd,
        Dodge { .. } => matches!(t, OnDodge | OnEffectEnd),
        QuerySequence { .. } => t == OnAreaHit,
        Toggle { .. } => t == WhileToggled,
        Aura { .. } => t == OnAreaPulse,
        Mark { .. } => t == OnSpellDetonate,
        ModifyStat { .. } => matches!(t, OnEffectEnd | OnEffectPulse),
        CreateArea(a) => match t {
            OnAreaStart | WhileInsideArea | OnAreaEnd | OnAreaHit | OnSpellHit => true,
            OnAreaPulse => a.interval_ms > 0,
            _ => false,
        },
        Dash { .. } | Blink {} => matches!(t, OnArrival | OnDashHit | OnPathHit),
        QueryArea { .. } | Ray {} => matches!(
            t,
            OnAreaHit | OnCenterHit | OnImpact | OnSpellHit | OnChampionHit | OnAreaResolved
        ),
        EmpowerAttack { .. } => matches!(
            t,
            OnEmpoweredAttack | OnEmpoweredHit | OnSpellHit | OnNextAttack | OnHit
        ),
        NativeAction { handler } => match handler {
            NativeHandler::Hawk => matches!(t, OnTrail | OnProjectileArrival),
            NativeHandler::Crystal => matches!(t, OnAreaHit | OnProjectileHit | OnImpact),
            NativeHandler::Spin => matches!(t, OnAreaHit | OnOuterHit),
            NativeHandler::GuardBurst => matches!(t, OnAreaHit),
            NativeHandler::ChargedDash | NativeHandler::TargetDash => {
                matches!(t, OnArrival | OnDashHit | OnPathHit)
            }
        },
        _ => false,
    }
}

impl EventIndex {
    pub fn compile(defs: &[EffectDefinition]) -> Result<Self, String> {
        if defs.len() > 31 {
            return Err("effects: more than 31 local rules".into());
        }
        let mut index = Self {
            by_event: [0; Trigger::COUNT],
            actions: 0,
            incomplete: false,
            rules: vec![Rule::default(); defs.len()].into_boxed_slice(),
            by_source: vec![0; defs.len() + 1].into_boxed_slice(),
        };
        let mut edges = vec![0u32; defs.len()];
        for (i, d) in defs.iter().enumerate() {
            index.incomplete |= d.basic_effects.iter().any(|op| match op {
                BasicEffect::SendProjectile(p) => {
                    p.selection == Selection::CastTarget && p.speed.is_none()
                }
                BasicEffect::Dash {
                    destination: Destination::HitTarget,
                    speed: None,
                    ..
                } if d.listens(Trigger::OnRelease) => true,
                BasicEffect::Displace(d) => {
                    d.speed.is_none()
                        || (d.kind == crate::parameters::Movement::KnockBack
                            && d.distance.is_none()
                            && d.distance_by_rank.is_empty())
                }
                BasicEffect::Vision { radius: None, .. }
                | BasicEffect::Toggle { .. }
                | BasicEffect::Aura { .. } => true,
                _ => false,
            });
            let err = |msg: &str| format!("effects[{i}] {}: {msg}", d.key);
            if d.key.is_empty() || defs[..i].iter().any(|x| x.key == d.key) {
                return Err(err("key: empty or duplicate"));
            }
            if !d.valid_arrays() || d.basic_effects.is_empty() {
                return Err(err("invalid triggers, conditions or basic_effects"));
            }
            let resolve = |key: &str, field: &str| {
                defs.iter()
                    .position(|e| e.key == key)
                    .map(|n| n as RuleId)
                    .ok_or_else(|| err(&format!("{field}: unknown rule {key}")))
            };
            let from = d
                .from
                .as_deref()
                .map(|key| resolve(key, "from"))
                .transpose()?;
            let bit = 1u32 << i;
            let mut actions = d.basic_effects.iter().filter(|op| op.world_action());
            if actions.next().is_some() {
                if actions.next().is_some() || !d.is_action() {
                    return Err(err("expected a single addressable action at index 0"));
                }
                index.actions |= bit;
            }
            if let Some(producer) = from {
                let Some(op) = defs[producer as usize].basic_effects.first() else {
                    return Err(err("from: empty action"));
                };
                for t in d.events() {
                    if !emits(op, t) {
                        return Err(err(&format!(
                            "from: {} cannot emit {t:?}",
                            defs[producer as usize].key
                        )));
                    }
                }
                edges[producer as usize] |= bit;
            } else if d.events().any(|event| {
                required_source(event)
                    || matches!(event, Trigger::OnSpellHit | Trigger::OnMark)
                        // Mark holders and explicit cross-slot subscriptions
                        // receive owner events, not a local producer's hits.
                        && !d.conditions.iter().any(|c| matches!(c,Condition::HasMark(_))
                              || event==Trigger::OnSpellHit && matches!(c,Condition::FromSpell(_)))
                        && defs.iter().any(|other| {
                            other
                                .basic_effects
                                .first()
                                .is_some_and(|op| emits(op, event))
                        })
            }) {
                return Err(err("from: required for derived event"));
            }
            let target_ref = match (&d.target, d.basic_effects.first()) {
                (Recipient::Ref(key), Some(BasicEffect::EndArea { .. })) => {
                    let id = resolve(key, "target.ref")?;
                    let producer = &defs[id as usize];
                    if !matches!(
                        producer.basic_effects.first(),
                        Some(BasicEffect::CreateArea(_))
                    ) {
                        return Err(err("target.ref: expected CreateArea"));
                    }
                    if producer.events().count() != 1
                        || !matches!(
                            producer.triggers[0],
                            Trigger::OnProjectileArrival | Trigger::OnRelease
                        )
                    {
                        return Err(err("target.ref: ambiguous area instance"));
                    }
                    Some(id)
                }
                (
                    Recipient::Ref(key),
                    Some(BasicEffect::EndEffect {
                        enable_after_ms, ..
                    }),
                ) => {
                    let id = resolve(key, "target.ref")?;
                    let effect = &defs[id as usize];
                    if !matches!(
                        effect.basic_effects.first(),
                        Some(BasicEffect::Dodge { .. })
                    ) || effect.timing != Timing::Duration
                        || effect.triggers.as_slice() != [Trigger::OnRelease]
                        || *enable_after_ms >= effect.duration_ms
                    {
                        return Err(err("target.ref: expected one active, re-castable evasion"));
                    }
                    Some(id)
                }
                (Recipient::Ref(_), _)
                | (_, Some(BasicEffect::EndArea { .. } | BasicEffect::EndEffect { .. })) => {
                    return Err(err("target.ref: incompatible operation or selector"));
                }
                _ => None,
            };
            let mut base_hit = None;
            if let Some(BasicEffect::LethalIndicator { damage_ref, .. }) = d.basic_effects.first() {
                let id = resolve(damage_ref, "damage_ref")?;
                if !matches!(
                    defs[id as usize].basic_effects.first(),
                    Some(BasicEffect::Damage { .. })
                ) {
                    return Err(err("damage_ref: expected a damage operation"));
                }
                base_hit = Some(id)
            }
            if let Some(BasicEffect::SendProjectile(p)) = d.basic_effects.first()
                && let Selection::Priority(plan) = &p.selection
            {
                let id = resolve(&plan.base_hit_ref, "base_hit_ref")?;
                let binding = &defs[id as usize];
                if !matches!(
                    binding.basic_effects.first(),
                    Some(BasicEffect::Damage { .. })
                ) || !binding.listens(Trigger::OnProjectileHit)
                    || binding.from.as_ref() != Some(&d.key)
                {
                    return Err(err("base_hit_ref: expected this action's damage"));
                }
                // Formula reads do not add execution edges.
                base_hit = Some(id);
            }
            index.rules[i] = Rule {
                from,
                target_ref,
                base_hit,
                ramp_from: None,
            };
            index.by_source[from.map_or(0, |id| id as usize + 1)] |= bit;
            for t in d.events() {
                index.by_event[t as usize] |= bit;
            }
        }
        for (i, d) in defs.iter().enumerate() {
            if let Some(BasicEffect::RampMultiplier { affects, .. }) = d.basic_effects.first() {
                for key in affects {
                    let Some(id) = defs.iter().position(|e| e.key == *key) else {
                        return Err(format!("{} unknown ramp target {key}", d.key));
                    };
                    if !defs[id].listens(Trigger::OnAreaEnd)
                        || index.rules[id].from != index.rules[i].from
                        || !matches!(
                            defs[id].basic_effects.first(),
                            Some(BasicEffect::Damage { .. } | BasicEffect::ModifyStat { .. })
                        )
                        || index.rules[id].ramp_from.replace(i as RuleId).is_some()
                    {
                        return Err(format!(
                            "{} incompatible or duplicate ramp target {key}",
                            d.key
                        ));
                    }
                }
            }
        }
        for (i, rule) in index.rules.iter().enumerate() {
            if let Some(field) = rule.target_ref {
                // Ending a referenced instance implicitly invokes its end listeners.
                let end = match defs[i].basic_effects[0] {
                    BasicEffect::EndEffect { .. } => Trigger::OnEffectEnd,
                    _ => Trigger::OnAreaEnd,
                };
                edges[i] |= index.listeners(Some(field), &[end]);
            }
        }
        // Only bounded schedules and input can re-enter the graph. Implicit
        // operation -> event edges participate in the same cycle check.
        let mut done = 0u32;
        let mut path = Vec::new();
        for i in 0..defs.len() {
            visit(i, defs, &edges, &mut done, &mut path)?;
        }
        Ok(index)
    }

    #[cfg(test)]
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + std::mem::size_of_val(&*self.rules)
            + std::mem::size_of_val(&*self.by_source)
    }
    pub fn build(defs: &[EffectDefinition]) -> Self {
        Self::compile(defs).expect("validated rules")
    }
    pub fn tags(&self, tags: &[Trigger]) -> u32 {
        tags.iter().fold(0, |m, t| m | self.by_event[*t as usize])
    }
    pub fn listeners(&self, from: Option<RuleId>, tags: &[Trigger]) -> u32 {
        let scope = from.map_or(0, |id| id as usize + 1);
        self.by_source.get(scope).copied().unwrap_or_default() & self.tags(tags)
    }
}

fn visit(
    i: usize,
    defs: &[EffectDefinition],
    edges: &[u32],
    done: &mut u32,
    path: &mut Vec<usize>,
) -> Result<(), String> {
    if *done & (1 << i) != 0 {
        return Ok(());
    }
    if let Some(pos) = path.iter().position(|v| *v == i) {
        let keys = path[pos..]
            .iter()
            .chain(std::iter::once(&i))
            .map(|j| defs[*j].key.as_str())
            .collect::<Vec<_>>()
            .join(" -> ");
        return Err(format!("immediate cycle: {keys}"));
    }
    path.push(i);
    let mut pending = edges[i];
    while pending != 0 {
        let next = pending.trailing_zeros() as usize;
        pending &= pending - 1;
        visit(next, defs, edges, done, path)?;
    }
    path.pop();
    *done |= 1 << i;
    Ok(())
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "PascalCase")]
pub enum System {
    #[serde(rename = "SpellSystem")]
    Spell,
    #[serde(rename = "ProjectileSystem")]
    Projectile,
    #[serde(rename = "MovementSystem")]
    Movement,
    #[serde(rename = "AreaSystem")]
    Area,
    #[serde(rename = "EffectSystem")]
    Effect,
    #[serde(rename = "StatSystem")]
    Stat,
    #[serde(rename = "VisionSystem")]
    Vision,
    #[serde(rename = "CooldownSystem")]
    Cooldown,
    #[serde(rename = "DamageSystem")]
    Damage,
    #[serde(rename = "ItemSystem")]
    Item,
}
impl Trigger {
    pub fn owner(self) -> System {
        use Trigger::*;
        match self {
            OnProjectileHit | OnProjectileArrival | OnProjectileEnd | OnReturnHit | OnTrail
            | OnLastChampionHit | OnShieldPass | OnMinorHit => System::Projectile,
            OnArrival | OnDashHit | OnPathHit | OnPull => System::Movement,
            OnAreaStart | OnAreaEnd | OnAreaPulse | OnAreaHit | OnOuterHit | OnCenterHit
            | WhileInsideArea | OnImpact => System::Area,
            OnAreaResolved => System::Area,
            OnDodge => System::Damage,
            OnCounterConsume => System::Effect,
            OnStats => System::Stat,
            OnCooldownReady => System::Cooldown,
            OnEffectEnd | OnEffectPulse | OnMarkPulse => System::Effect,
            OnIncomingMagicDamage | BeforeDamage => System::Damage,
            OnLowHealth
            | OnHit
            | OnSpellHit
            | OnDamage
            | OnDamageReceived
            | OnHitReceived
            | OnKill
            | OnChampionHit
            | OnTakedown
            | OnPhysicalDamage
            | OnAbilityDamage
            | OnLifesteal
            | OnCriticalHit
            | OnMinionOrMonsterKill
            | OnExecution => System::Damage,
            OnUse | OnPurchase => System::Item,
            OnMark
            | OnMarkDetonate
            | OnFullBleedOrExecution
            | OnBleedHit
            | OnMaxStacks
            | OnRegenPulse
            | OnSiphon
            | OnTetherHit
            | WhileTethered
            | OnTetherEnd => System::Effect,
            _ => System::Spell,
        }
    }
}
impl BasicEffect {
    pub fn system(&self) -> System {
        use BasicEffect::*;
        match self {
            SendProjectile(_) | Bounce { .. } | ReturnEffect { .. } => System::Projectile,
            CreateArea(_)
            | EndArea { .. }
            | QueryArea { .. }
            | QuerySequence { .. }
            | Ray {}
            | Aura { .. } => System::Area,
            Dash { .. } | Blink {} | Displace(_) => System::Movement,
            NativeAction { handler } => match handler {
                NativeHandler::Hawk | NativeHandler::Crystal => System::Projectile,
                NativeHandler::GuardBurst | NativeHandler::Spin => System::Area,
                NativeHandler::ChargedDash | NativeHandler::TargetDash => System::Movement,
            },
            Damage { .. }
            | ConvertDamage { .. }
            | BonusHealthAmp { .. }
            | DamageRamp { .. }
            | CurrentHealthDamage { .. }
            | LevelDamage { .. } => System::Damage,
            Vision { .. } | PlaceWard(_) => System::Vision,
            GrantRecast { .. }
            | CooldownRefund { .. }
            | ScaleCooldown { .. }
            | Recharge { .. }
            | ExtendDuration { scope: Some(_), .. } => System::Cooldown,
            EmpowerAttack { .. } | RefundManaFraction { .. } => System::Spell,
            GainResists { .. } => System::Stat,
            Channel {}
            | Toggle { .. }
            | SpendHealth { .. }
            | UseAttackWindup { .. }
            | ActionLock { .. }
            | StackScaledManaCost { .. }
            | RestoreMissingMana { .. } => System::Spell,
            RestartCooldown { .. } | ModifyCooldown { .. } => System::Cooldown,
            ReduceDamage { .. } | PreventDamage { .. } | Dodge { .. } => System::Damage,
            RefundOtherCooldowns { .. } => System::Cooldown,
            RestoreManaByLevel { .. } | IssueAttackOrder {} => System::Spell,
            LethalIndicator { .. } => System::Stat,
            _ => System::Effect,
        }
    }
}
