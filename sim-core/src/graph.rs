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
    /// Attached to the actual Dash or Mark host, never a global key.
    pub sight: Option<Detection>,
}

#[derive(Clone, Debug)]
pub(crate) struct EventIndex {
    pub mark_sight: Option<Detection>,
    pub plan: Option<Box<crate::composition::Plan>>,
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
            | OnEffectEnd
            | OnEffectPulse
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
        SendProjectile(p) if p.return_path.is_some() => t == OnReturnHit,
        SendProjectile(p) => match t {
            OnProjectileEnd => true,
            OnProjectileArrival => p.mode == FlightMode::Ground,
            OnProjectileHit | OnSpellHit | OnMark | OnLastChampionHit | OnMinorHit | OnTrail => {
                !matches!(p.mode, FlightMode::Ground | FlightMode::ReturnShield)
            }
            OnHit => p.on_hit && !matches!(p.mode, FlightMode::Ground | FlightMode::ReturnShield),
            OnShieldPass => p.mode == FlightMode::ReturnShield,
            OnReturnHit => p.mode == FlightMode::Return,
            _ => false,
        },
        UpdateCounter(change) => {
            t == OnMarkPulse
                || (t == OnCounterConsume && change.consume_on_next_hit_at_stacks.is_some())
        }
        Control {
            kind: ControlKind::KnockUp,
            ..
        } => t == OnEffectEnd,
        Dodge { .. } => matches!(t, OnDodge | OnEffectEnd),
        Mark { .. } => t == OnSpellDetonate,
        ModifyStat { .. } => matches!(t, OnEffectEnd | OnEffectPulse),
        CreateArea(a) => match t {
            OnAreaStart | WhileInsideArea | OnAreaEnd | OnAreaHit | OnSpellHit => true,
            OnAreaPulse => a.interval_ms > 0,
            _ => false,
        },
        Blink {} => t == OnArrival,
        Dash { .. } => matches!(t, OnArrival | OnDashHit | OnPathHit),
        QueryArea { .. } => matches!(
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
            NativeHandler::ChargedDash => t == OnDashHit,
            NativeHandler::TargetDash => matches!(t, OnArrival | OnDashHit | OnPathHit),
        },
        _ => false,
    }
}

impl EventIndex {
    /// Standalone graphs do not have the spell's targeting context.
    #[cfg(test)]
    pub fn compile(defs: &[EffectDefinition]) -> Result<Self, String> {
        Self::compile_edges(defs, true)
    }

    pub fn compile_spell(spell: &crate::catalog::Ability) -> Result<Self, String> {
        let mut ir = Self::compile_graph(spell)?;
        ir.plan = crate::composition::Plan::compile(spell, &ir)?;
        Ok(ir)
    }

    pub(crate) fn compile_graph(spell: &crate::catalog::Ability) -> Result<Self, String> {
        spell.validate_phases()?;
        let mut ir = Self::compile_edges(
            &spell.effects,
            spell.target_type == crate::catalog::TargetType::Unit,
        )?;
        for (i, d) in spell.effects.iter().enumerate() {
            let owns = |key: &str, tag: Trigger| {
                spell.effects.iter().enumerate().any(|(n, e)| {
                    e.key == key && e.triggers == [tag] && ir.rules[n].from == Some(i as RuleId)
                })
            };
            if d.enables
                .as_deref()
                .is_some_and(|k| !owns(k, Trigger::OnEffectPulse))
            {
                return Err(format!(
                    "{}: enables must reference a pulse of this effect",
                    d.key
                ));
            }
            for op in &d.basic_effects {
                if let BasicEffect::SendProjectile(p) = op
                    && let Some(path) = &p.return_path
                    && (!path.once_per_cast
                        || !path.interceptable
                        || p.trajectory != Trajectory::Homing
                        || !owns(&path.effect, Trigger::OnReturnHit))
                {
                    return Err(format!(
                        "{}: invalid return_path or unrelated OnReturnHit",
                        d.key
                    ));
                }
                if matches!(op, BasicEffect::IssueAttackOrder {}) {
                    let target_dash = ir.rules[i].from.is_some_and(|parent| {
                        matches!(
                            spell.effects[parent as usize].basic_effects[0],
                            BasicEffect::Dash {
                                destination: Destination::HitTarget,
                                ..
                            }
                        )
                    });
                    if !target_dash
                        || spell.target_type != crate::catalog::TargetType::Unit
                        || d.triggers != [Trigger::OnArrival]
                        || d.basic_effects.len() != 1
                        || d.target != Recipient::HitTarget
                        || d.timing != Timing::Once
                        || !d
                            .conditions
                            .iter()
                            .all(|c| matches!(c, Condition::Enemy | Condition::Hero))
                    {
                        return Err(format!(
                            "{}: IssueAttackOrder needs a targeted dash arrival",
                            d.key
                        ));
                    }
                }
            }
        }
        if let Some(r) = &spell.ramp {
            if r.ramp_ms == 0 || r.max < r.min || r.min <= 0. || r.affects.is_empty() {
                return Err("invalid ramp".into());
            }
            for key in &r.affects {
                let i = spell
                    .effects
                    .iter()
                    .position(|e| &e.key == key)
                    .ok_or_else(|| format!("unknown ramp target {key}"))?;
                let e = &spell.effects[i];
                let id = ir.rules[i].from.ok_or("missing area for ramp")?;
                if !e.listens(Trigger::OnAreaEnd)
                    || !matches!(
                        e.basic_effects.first(),
                        Some(BasicEffect::Damage { .. } | BasicEffect::ModifyStat { .. })
                    )
                    || ir.rules[i].ramp_from.replace(id).is_some()
                {
                    return Err(format!("invalid ramp target {key}"));
                }
            }
        }
        if let Some(h) = &spell.lethal_indicator
            && (!h.indicator_only
                || !h.ignores_shields_and_invulnerability
                || !spell.effects.iter().any(|e| {
                    e.key == h.damage_ref
                        && matches!(e.basic_effects.first(), Some(BasicEffect::Damage { .. }))
                }))
        {
            return Err("lethal_indicator.damage_ref must refer to damage".into());
        }
        if let Some(s) = &spell.cooldown_scale
            && (s.stack_step == 0
                || !(0.0..=1.0).contains(&s.multiplier_per_step)
                || s.multiplier_per_step == 0.)
        {
            return Err("invalid cooldown scale".into());
        }
        Ok(ir)
    }

    fn compile_edges(defs: &[EffectDefinition], unit_cast: bool) -> Result<Self, String> {
        if defs.len() > 31 {
            return Err("effects: more than 31 local rules".into());
        }
        let mut index = Self {
            mark_sight: None,
            plan: None,
            by_event: [0; Trigger::COUNT],
            actions: 0,
            incomplete: false,
            rules: vec![Rule::default(); defs.len()].into_boxed_slice(),
            by_source: vec![0; defs.len() + 1].into_boxed_slice(),
        };
        let mut edges = vec![0u32; defs.len()];
        for (i, d) in defs.iter().enumerate() {
            index.incomplete |= d
                .basic_effects
                .iter()
                .any(|op| crate::bindings::missing_input(d, op).is_some());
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
            let source = from.map(|id| &defs[id as usize]);
            for (j, event) in d.events().enumerate() {
                let issue = |msg: &str| {
                    err(&format!(
                        "triggers[{j}] {event:?} ({:?}): {msg}",
                        event.owner()
                    ))
                };
                if let Some(src) = source {
                    let Some(op) = src.basic_effects.first() else {
                        return Err(issue("from: empty action"));
                    };
                    if !emits(op, event) {
                        return Err(issue(&format!("from: {} cannot emit {event:?}", src.key)));
                    }
                } else if required_source(event)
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
                {
                    return Err(issue("from: required for derived event"));
                }
                crate::bindings::check_inputs(d, event, source, unit_cast)
                    .map_err(|msg| issue(&msg))?;
            }
            if let Some(producer) = from {
                edges[producer as usize] |= bit;
            }
            let target_ref = match (&d.target, d.basic_effects.first()) {
                (Recipient::Ref(key), Some(BasicEffect::EndArea { .. })) => {
                    let id = resolve(key, "target.ref")?;
                    let producer = &defs[id as usize];
                    if !matches!(
                        producer.basic_effects.first(),
                        Some(BasicEffect::CreateArea(_))
                    ) {
                        return Err(err(&format!(
                            "target.ref: {key} does not produce CreateArea"
                        )));
                    }
                    if producer.events().count() != 1
                        || !matches!(
                            producer.triggers[0],
                            Trigger::OnProjectileArrival | Trigger::OnRelease
                        )
                    {
                        return Err(err(&format!("target.ref: ambiguous area instance {key}")));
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
                        return Err(err(&format!(
                            "target.ref: {key} must supply one active, re-castable evasion"
                        )));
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
            if let Some(BasicEffect::Damage { amount, .. }) = d.basic_effects.first()
                && let Some(name) = &amount.reference
            {
                let id = resolve(name, "amount.reference")?;
                let src = &defs[id as usize];
                if !d.listens(Trigger::OnReturnHit)
                    || !src.listens(Trigger::OnProjectileHit)
                    || d.from != src.from
                    || !matches!(src.basic_effects.first(), Some(BasicEffect::Damage { .. }))
                {
                    return Err(err(
                        "amount.reference: expected outgoing damage of same projectile",
                    ));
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
                sight: None,
            };
            index.by_source[from.map_or(0, |id| id as usize + 1)] |= bit;
            for t in d.events() {
                index.by_event[t as usize] |= bit;
            }
        }
        crate::bindings::bind_vision(defs, &mut index.rules)?;
        // Attached marks carry a spell key, so the slot must identify one
        // projectile mark unambiguously even with several producers.
        let mut marks = defs.iter().zip(&index.rules).filter(|(d, _)| {
            d.listens(Trigger::OnProjectileHit)
                && matches!(d.basic_effects[0], BasicEffect::Mark { .. })
        });
        if let Some((_, rule)) = marks.next() {
            index.mark_sight = rule.sight;
            if marks.any(|(_, r)| r.sight.is_some() || index.mark_sight.is_some()) {
                return Err("ambiguous SourceMark host".into());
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
    #[cfg(test)]
    pub fn build(spell: &crate::catalog::Ability) -> Self {
        Self::compile_spell(spell).expect("validated rules")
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
            OnCooldownReady | OnToggleOn | OnToggleOff => System::Spell,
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
            SendProjectile(_) | Bounce { .. } => System::Projectile,
            CreateArea(_) | EndArea { .. } | QueryArea { .. } => System::Area,
            Dash { .. } | Blink {} | Displace(_) => System::Movement,
            NativeAction { handler } => match handler {
                NativeHandler::Hawk | NativeHandler::Crystal => System::Projectile,
                NativeHandler::GuardBurst | NativeHandler::Spin => System::Area,
                NativeHandler::ChargedDash | NativeHandler::TargetDash => System::Movement,
            },
            Damage { .. } => System::Damage,
            Vision { .. } | PlaceWard(_) => System::Vision,
            GrantRecast { .. }
            | CooldownRefund { .. }
            | RestartCooldown { .. }
            | ExtendDuration {
                scope: Some(DurationScope::RecastWindow),
                ..
            } => System::Spell,
            UpdateCounter(c) if c.pulse.is_some() || c.contact.is_some() => System::Item,
            EmpowerAttack { .. } => System::Spell,
            RestoreMana(_) => System::Spell,
            ReduceDamage { .. } | PreventDamage { .. } | Dodge { .. } => System::Damage,
            IssueAttackOrder {} => System::Spell,
            _ => System::Effect,
        }
    }
}
