//! Executable bindings for the P3 pilot. Compiled into the existing EventIndex,
//! never serialized into the LDB or saved per unit. No fallback on a bad binding.
use crate::{
    catalog::{Ability, Kind, Kit, School, TargetTeam, TargetType},
    definitions::*,
    graph::{EventIndex, RuleId},
    parameters::Scaling,
};

#[path = "reactive.rs"]
pub(crate) mod reactive;

#[derive(Debug, Clone)]
pub(crate) enum Plan {
    Reactive(reactive::Contract),
    StackingStrike(Strike),
    TimedForm { form: RuleId, reduced: Option<u8> },
    GroundField { vision: RuleId },
    EnemyRamps(EnemyRamps),
    // Always OnStats -> Owner. Indexed by champion level, not spell rank.
    LevelLifeSteal([f64; 18]),
}

impl Kit {
    // Only melee attacks currently run enhanced_basic at release. A ranged
    // projectile must carry the same cast + crit context before it qualifies.
    pub(crate) fn validate_attack_delivery(
        &self,
        actors: &[crate::catalog::ChampionDef],
    ) -> Result<(), String> {
        reactive::check_references(self)?;
        let needs_melee = self
            .spells
            .iter()
            .flat_map(|s| &s.effects)
            .any(EffectDefinition::direct_kill_selector);
        if needs_melee
            && !actors
                .iter()
                .any(|c| c.key == self.key && c.missile == Some(0.))
        {
            return Err(format!(
                "{}: stacking strike requires a melee attack",
                self.key
            ));
        }
        Ok(())
    }
    // Authoring references name a skill in this kit only. Wire slots are
    // zero based and exclude the passive. Never search by name on a cast.
    pub(crate) fn cooldown_target(&self, slot: usize) -> Result<Option<u8>, String> {
        let Some(m) = &self.spells[slot].cooldown_modifier else {
            return Ok(None);
        };
        let mut matches = self
            .spells
            .iter()
            .enumerate()
            .filter(|(_, s)| s.name == m.spell);
        if let Some((i, s)) = matches.next()
            && matches.next().is_none()
            && i != slot
            && i > 0
            && s.target_type != TargetType::Passive
            && !m.spell.is_empty()
        {
            return Ok(Some((i - 1) as u8));
        }
        Err(format!(
            "{}.{} cooldown_modifier.spell {:?}: expected one other active slot",
            self.key,
            ["P", "Q", "W", "E", "R"][slot],
            m.spell
        ))
    }
    pub(crate) fn compile_slot(&self, slot: usize) -> Result<EventIndex, String> {
        let mut ir = EventIndex::compile_spell(&self.spells[slot])?;
        if let Some(Plan::TimedForm { reduced, .. }) = ir.plan.as_deref_mut() {
            *reduced = self.cooldown_target(slot)?;
        }
        Ok(ir)
    }
    pub(crate) fn index_spells(&mut self) -> Result<(), String> {
        for i in 0..self.spells.len() {
            self.spells[i].index = Some(Box::new(self.compile_slot(i)?));
        }
        Ok(())
    }
}

impl Ability {
    pub(crate) fn permanent_ghost(&self) -> bool {
        self.listeners(None, &[Trigger::OnStats]).any(|r| {
            r.basic_effects.iter().any(|op| {
                matches!(
                    op,
                    BasicEffect::Control {
                        kind: ControlKind::Ghost,
                        ..
                    }
                )
            })
        })
    }
    pub(crate) fn blink_blocked_by_root(&self) -> bool {
        matches!(
            self.composition(),
            Some(Plan::Reactive(reactive::Contract::StackedBlink))
        )
    }
    pub(crate) fn strike(&self) -> Option<&Strike> {
        match self.composition()? {
            Plan::StackingStrike(p) => Some(p),
            _ => None,
        }
    }
    pub(crate) fn composition(&self) -> Option<&Plan> {
        self.index.as_ref()?.plan.as_deref()
    }
    pub(crate) fn passive_lifesteal(&self, level: u8) -> Option<f64> {
        match self.index.as_ref()?.plan.as_deref()? {
            Plan::LevelLifeSteal(table) => Some(table[usize::from(level - 1)]),
            _ => None,
        }
    }
    pub(crate) fn enemy_ramps(&self) -> Option<&EnemyRamps> {
        match self.index.as_ref()?.plan.as_deref() {
            Some(Plan::EnemyRamps(ramps)) => Some(ramps),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct EnemyRamps {
    pub rule: RuleId,
    pub range: f64,
    pub curves: Box<[Curve]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Attribute {
    MovementSpeed,
    AttackSpeed,
}

#[derive(Debug, Clone)]
pub(crate) struct Curve {
    pub attribute: Attribute,
    pub base: f64,
    pub blocked_by_slow_immunity: bool,
    pub cap_at_expiry: bool,
    pub ranks: Box<[Ramp]>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Ramp {
    pub span_ms: u32,
    pub to: f64,
}

impl Plan {
    pub fn compile(a: &Ability, ir: &EventIndex) -> Result<Option<Box<Self>>, String> {
        if let Some(contract) = reactive::bind(a) {
            return Ok(Some(Box::new(Self::Reactive(contract))));
        }
        let mut curves = false;
        let mut life_steal = false;
        for op in a.effects.iter().flat_map(|e| &e.basic_effects) {
            if let BasicEffect::ModifyStat { stat, scaling, .. } = op {
                curves |= scaling.as_ref().is_some_and(|s| {
                    !s.ramp_per_second_by_rank.is_empty() || !s.max_by_rank.is_empty()
                });
                life_steal |= *stat == StatChange::LifeSteal;
            }
        }
        let field = a.target_type == TargetType::Ground
            && a.area().is_some_and(|z| z.delay_ms > 0)
            && a.effects.iter().all(|e| e.triggers.len() == 1);
        let form = a.cooldown_modifier.is_some()
            || (a.duration_ms != 0 && a.area().is_some_and(|z| z.follows()));
        let strike=a.effects.iter().any(|e| e.conditions.contains(&Condition::KilledWith(crate::parameters::AttackSource::EmpoweredBasicAttack))
            || e.basic_effects.iter().any(|b|matches!(b,BasicEffect::Damage{policy:Some(p),..} if p.crit_applies_to_base_only.is_some())));
        if !curves && !life_steal && !field && !form && !strike {
            return Ok(None);
        }
        if a.channel.is_some()
            || a.charge.is_some()
            || a.toggle
            || (a.duration_ms != 0 && !form)
            || a.windup_multiplier.is_some()
            || a.ramp.is_some()
            || a.lethal_indicator.is_some()
            || a.cooldown_scale.is_some()
            || a.recast.is_some()
            || a.ammo.is_some()
            || a.indicator.is_some()
            || a.can_move_during_cast
            || a.cost.by_stack.is_some()
            || a.cost.health.is_some()
            || a.cost.per_second != 0.
            || a.cost.stop_when_unaffordable
        {
            return Err("unsupported spell policy for composed entry".into());
        }
        if form {
            return Self::timed_form(a, ir).map(|p| Some(Box::new(p)));
        }
        if strike {
            return Strike::compile(a, ir).map(|p| Some(Box::new(Self::StackingStrike(p))));
        }
        if field {
            return Self::ground_field(a, ir).map(|p| Some(Box::new(p)));
        }
        let [rule] = a.effects.as_slice() else {
            return Err("effects: expected one fully bound rule".into());
        };
        if rule.from.is_some()
            || !rule.conditions.is_empty()
            || rule.adjustment.is_some()
            || rule.enables.is_some()
            || rule.target_cap.is_some()
            || rule.threshold.is_some()
            || rule.apply_max_to.is_some()
            || rule.inherit_duration
            || rule.area_query.is_some()
            || rule.cooldown_ms != 0
            || rule.radius != 0.
            || rule.first_pulse_ms.is_some()
            || !rule.duration_by_rank_ms.is_empty()
            || !rule.valid_header(5)
        {
            return Err(format!(
                "{}: unsupported entry, timing or modifier policy",
                rule.key
            ));
        }
        let plan = if curves {
            Self::EnemyRamps(EnemyRamps::compile(a, ir, rule)?)
        } else {
            Self::level_life_steal(a, ir, rule)?
        };
        Ok(Some(Box::new(plan)))
    }

    fn level_life_steal(
        a: &Ability,
        ir: &EventIndex,
        rule: &EffectDefinition,
    ) -> Result<Self, String> {
        if a.target_type != TargetType::Passive
            || a.target_filter.is_some()
            || a.cast != 0.
            || a.cd != [0.]
            || a.cost.mana != [0.]
            || rule.target != Recipient::Owner
            || rule.timing != Timing::Once
            || rule.triggers != [Trigger::OnStats]
            || ir.listeners(None, &[Trigger::OnStats]) != 1
        {
            return Err(format!(
                "{}: level modifier requires a cost-free passive OnStats -> Owner",
                rule.key
            ));
        }
        if let Some(key) = a.stats.keys().next() {
            return Err(format!(
                "stats.{key}: unused by level modifier; use scaling.levels"
            ));
        }
        let error = |why: &str| format!("effects[0] {}.basic_effects[0]: {why}", rule.key);
        let [
            BasicEffect::ModifyStat {
                stat: StatChange::LifeSteal,
                values,
                scaling: Some(s),
            },
        ] = rule.basic_effects.as_slice()
        else {
            return Err(error(
                "expected exactly one level-scaled LifeSteal modifier",
            ));
        };
        let levels = &s.levels;
        if levels.first() != Some(&1)
            || levels.last().is_some_and(|&n| n > 18)
            || levels.windows(2).any(|pair| pair[0] >= pair[1])
            || levels.len() != values.len()
            || !values.iter().all(|v| (0.0..=1.0).contains(v))
        {
            return Err(error(
                "scaling.levels must start at 1, increase through at most 18 and match finite fractions",
            ));
        }
        if **s
            != (Scaling {
                levels: levels.clone(),
                ..Default::default()
            })
        {
            return Err(error("unused level scaling field"));
        }
        Ok(Self::LevelLifeSteal(std::array::from_fn(|i| {
            let tier = levels.partition_point(|&level| usize::from(level) <= i + 1) - 1;
            values[tier]
        })))
    }

    pub fn validate_slot(&self, slot: usize, ranks: usize) -> Result<(), String> {
        match self {
            Self::Reactive(c) => return c.validate(slot, ranks),
            Self::StackingStrike(_) if ranks != 5 => {
                return Err("stacking strike needs five ranks".into());
            }
            Self::StackingStrike(_) => {}
            Self::TimedForm { .. } if ranks != 3 => {
                return Err("timed form needs three ranks".into());
            }
            Self::TimedForm { .. } => {}
            Self::GroundField { .. } if ranks != 5 => {
                return Err("ground field needs five ranks".into());
            }
            Self::GroundField { .. } => {}
            Self::LevelLifeSteal(_) if slot != 0 => {
                return Err("OnStats life steal needs the passive slot".into());
            }
            Self::LevelLifeSteal(_) => {}
            Self::EnemyRamps(plan) => {
                if slot == 0 || plan.curves.iter().any(|c| c.ranks.len() != ranks) {
                    return Err(format!("expected an active slot with {ranks} curve ranks"));
                }
            }
        }
        Ok(())
    }
}

// Resolve a single complete listener at compile time. Require the producer,
// not just a matching event name, and account for every rule in the program.
fn entry<'a>(
    a: &'a Ability,
    ir: &EventIndex,
    from: Option<RuleId>,
    trigger: Trigger,
    target: Recipient,
    timing: Timing,
) -> Result<(RuleId, &'a EffectDefinition), String> {
    let bits = ir.listeners(from, &[trigger]);
    if bits.count_ones() != 1 {
        return Err(format!("{trigger:?}: expected one listener from {from:?}"));
    }
    let id = bits.trailing_zeros() as RuleId;
    let e = &a.effects[usize::from(id)];
    if e.triggers != [trigger]
        || e.target != target
        || e.timing != timing
        || (!e.conditions.is_empty() && !e.direct_kill_selector())
        || e.adjustment.is_some()
        || e.enables.is_some()
        || e.target_cap.is_some()
        || e.threshold.is_some()
        || e.apply_max_to.is_some()
        || e.area_query.is_some()
        || e.cooldown_ms != 0
        || e.radius != 0.
        || e.first_pulse_ms.is_some()
        || !e.duration_by_rank_ms.is_empty()
        || e.inherit_duration
        || !e.valid_header(5)
    {
        return Err(format!(
            "effects[{id}] {}: incompatible {trigger:?} target, conditions or timing",
            e.key
        ));
    }
    Ok((id, e))
}

impl Plan {
    fn timed_form(a: &Ability, ir: &EventIndex) -> Result<Self, String> {
        use StatChange::*;
        if a.target_type != TargetType::SelfCast
            || a.effects.len() != 3
            || !a.stats.is_empty()
            || a.duration_ms == 0
            || a.cooldown_modifier
                .as_ref()
                .is_none_or(|m| m.spell.is_empty() || m.multiplier > 1.)
        {
            return Err(
                "expected a timed self form, one cooldown_modifier and no unused stats".into(),
            );
        }
        let mut source = None;
        let mut form = None;
        for (i, e) in a
            .effects
            .iter()
            .enumerate()
            .filter(|(_, e)| e.listens(Trigger::OnRelease))
        {
            if e.triggers != [Trigger::OnRelease]
                || e.target != Recipient::Owner
                || ir.rules[i].from.is_some()
                || !e.conditions.is_empty()
                || e.enables.is_some()
                || !e.valid_header_with_parent(3, a.duration_ms)
                || e.first_pulse_ms.is_some()
                || !e.duration_by_rank_ms.is_empty()
            {
                return Err(format!("{}: invalid release or inherited duration", e.key));
            }
            if let [BasicEffect::CreateArea(z)] = e.basic_effects.as_slice() {
                if source.is_some()
                    || !z.follows()
                    || z.lifetime != AreaLifetime::Duration
                    || e.timing != Timing::Once
                    || z.duration_ms != 0
                    || z.overlap != Overlap::Independent
                    || z.first_pulse_ms.is_some_and(|first| first != z.interval_ms)
                    || z.max_pulses.is_some()
                    || !(crate::clock::TICK_MS..=a.duration_ms).contains(&z.interval_ms)
                    || !z.radius.is_finite()
                    || z.radius <= 0.
                {
                    return Err(format!(
                        "{}: expected a FollowOwner area with a shared deadline",
                        e.key
                    ));
                }
                source = Some(i as RuleId);
                continue;
            }
            if form.is_some() || !e.inherit_duration || e.basic_effects.len() != 5 {
                return Err(format!("{}: expected five inherited form modifiers", e.key));
            }
            let mut seen = Vec::new();
            for (j, op) in e.basic_effects.iter().enumerate() {
                let BasicEffect::ModifyStat {
                    stat,
                    values,
                    scaling: None,
                } = op
                else {
                    return Err(format!(
                        "{}.basic_effects[{j}]: expected flat form stat",
                        e.key
                    ));
                };
                if !matches!(
                    stat,
                    BonusHealth | FlatArmor | FlatMagicResistance | Size | AttackRange
                ) || seen.contains(stat)
                    || !valid_values(values, 3)
                {
                    return Err(format!(
                        "{}.basic_effects[{j}]: duplicate or unsupported form stat or ranks",
                        e.key
                    ));
                }
                seen.push(*stat);
            }
            form = Some(i as RuleId);
        }
        let (_, pulse) = entry(
            a,
            ir,
            Some(source.ok_or("missing form area")?),
            Trigger::OnAreaPulse,
            Recipient::AreaEnemies,
            Timing::Once,
        )?;
        let [
            BasicEffect::Damage {
                amount,
                damage_type: School::Magic,
                policy: Some(policy),
            },
        ] = pulse.basic_effects.as_slice()
        else {
            return Err("form requires a capped magic pulse".into());
        };
        if !amount.valid(3)
            || !valid_values(&amount.max_hp_by_rank, 3)
            || !amount.target_max_hp_ap.is_finite()
            || amount.target_max_hp_ap < 0.
            || *amount
                != (Formula {
                    max_hp_by_rank: amount.max_hp_by_rank.clone(),
                    target_max_hp_ap: amount.target_max_hp_ap,
                    monster_multiplier: 1.,
                    ..Default::default()
                })
            || !policy
                .cap_per_second
                .is_some_and(|n| n.is_finite() && n > 0.)
            || **policy
                != (crate::parameters::DamagePolicy {
                    cap_per_second: policy.cap_per_second,
                    ..Default::default()
                })
        {
            return Err(format!(
                "{}: invalid max health formula or cap_per_second",
                pulse.key
            ));
        }
        Ok(Self::TimedForm {
            form: form.ok_or("missing form modifiers")?,
            reduced: None,
        })
    }

    fn ground_field(a: &Ability, ir: &EventIndex) -> Result<Self, String> {
        use Recipient::*;
        use Trigger::*;
        if a.effects.len() != 5
            || a.stats.len() != 1
            || !matches!(a.stats.get("range").map(Vec::as_slice),Some([n]) if n.is_finite() && *n>0.)
        {
            return Err("ground field needs five bindings and a single stats.range".into());
        }
        // The two release listeners are distinguished by operation, not by
        // declaration order. Child rules bind to the area producer below.
        let mut source = None;
        let mut vision = None;
        for (i, e) in a
            .effects
            .iter()
            .enumerate()
            .filter(|(_, e)| e.listens(OnRelease))
        {
            let id = i as RuleId;
            if ir.rules[i].from.is_some()
                || e.target != Ground
                || e.triggers != [OnRelease]
                || !e.conditions.is_empty()
                || e.inherit_duration
                || e.enables.is_some()
                || e.first_pulse_ms.is_some()
                || !e.duration_by_rank_ms.is_empty()
                || !e.valid_header(5)
            {
                return Err(format!(
                    "{}: expected an unconditional ground release",
                    e.key
                ));
            }
            match e.basic_effects.as_slice() {
                [BasicEffect::CreateArea(z)]
                    if e.timing == Timing::Once
                        && source.is_none()
                        && !z.follows()
                        && z.lifetime == AreaLifetime::Duration
                        && z.radius_per_bonus_size_percent == 0.
                        && matches!(z.shape, Shape::Circle)
                        && z.valid(true)
                        && z.delay_ms <= MAX_MS
                        && z.first_pulse_ms != Some(0)
                        && z.overlap == Overlap::Independent =>
                {
                    source = Some(id)
                }
                [
                    BasicEffect::Vision {
                        lifetime: None,
                        radius: Some(r),
                        ..
                    },
                ] if vision.is_none()
                    && r.is_finite()
                    && *r > 0.
                    && e.timing == Timing::Duration =>
                {
                    vision = Some(id)
                }
                _ => {
                    return Err(format!(
                        "{}: invalid or duplicate delayed area or release vision",
                        e.key
                    ));
                }
            }
        }
        let source = Some(source.ok_or("missing CreateArea")?);
        let vision = vision.ok_or("missing Vision")?;
        for trigger in [OnAreaStart, OnAreaPulse] {
            let (_, e) = entry(a, ir, source, trigger, AreaEnemies, Timing::Once)?;
            let [
                BasicEffect::Damage {
                    damage_type: School::Magic,
                    amount,
                    policy: None,
                },
            ] = e.basic_effects.as_slice()
            else {
                return Err(format!("{}: expected one Magic damage operation", e.key));
            };
            if !valid_values(&amount.by_rank, 5)
                || !amount.valid(5)
                || *amount
                    != (Formula {
                        by_rank: amount.by_rank.clone(),
                        ap: amount.ap,
                        monster_multiplier: 1.,
                        ..Default::default()
                    })
            {
                return Err(format!(
                    "{}.Damage: expected rank values plus AP only",
                    e.key
                ));
            }
        }
        let (_, e) = entry(
            a,
            ir,
            source,
            WhileInsideArea,
            AreaEnemies,
            Timing::Duration,
        )?;
        let [
            BasicEffect::ModifyStat {
                stat: StatChange::ArmorReduction,
                values,
                scaling: Some(s),
            },
        ] = e.basic_effects.as_slice()
        else {
            return Err(format!("{}.ModifyStat: missing armor reduction", e.key));
        };
        if !valid_values(values, 5)
            || values.iter().any(|v| *v > 1.)
            || **s
                != (Scaling {
                    refresh_while_in_area: Some(true),
                    ..Default::default()
                })
        {
            return Err(format!(
                "{}: invalid armor reduction or refresh_while_in_area",
                e.key
            ));
        }
        Ok(Self::GroundField { vision })
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Strike {
    pub source: RuleId,
    pub damage: RuleId,
    pub kill: RuleId,
    pub range: f64,
    pub uncancellable: bool,
}

impl Strike {
    fn compile(a: &Ability, ir: &EventIndex) -> Result<Self, String> {
        use crate::parameters::{AttackPermissions, CounterChange, DamagePolicy};
        if a.target_type != TargetType::SelfCast
            || a.cast != 0.
            || a.effects.len() != 3
            || !a.stats.is_empty()
            || a.cooldown_start != crate::phases::CooldownStartPolicy::EffectEnd
        {
            return Err(
                "expected a one-use self attack with basic windup and cooldown_start OnEffectEnd"
                    .into(),
            );
        }
        let (source, arm) = entry(
            a,
            ir,
            None,
            Trigger::OnRelease,
            Recipient::Owner,
            Timing::Duration,
        )?;
        let [
            BasicEffect::EmpowerAttack {
                reset_attack: true,
                cone: false,
                permissions: Some(p),
            },
        ] = arm.basic_effects.as_slice()
        else {
            return Err(format!("{}: expected a single reset attack", arm.key));
        };
        let (Some(range), Some(uncancellable)) = (p.bonus_range, p.uncancellable_windup) else {
            return Err(format!(
                "{}.permissions: missing range or windup policy",
                arm.key
            ));
        };
        if !range.is_finite()
            || range < 0.
            || *p
                != (AttackPermissions {
                    bonus_range: Some(range),
                    uncancellable_windup: Some(uncancellable),
                    ..Default::default()
                })
        {
            return Err(format!(
                "{}.permissions: unsupported attack permissions",
                arm.key
            ));
        }
        let (damage, bonus) = entry(
            a,
            ir,
            Some(source),
            Trigger::OnEmpoweredHit,
            Recipient::HitTarget,
            Timing::Once,
        )?;
        let [
            BasicEffect::Damage {
                damage_type: School::Physical,
                amount,
                policy: Some(policy),
            },
        ] = bonus.basic_effects.as_slice()
        else {
            return Err(format!("{}: missing empowered physical hit", bonus.key));
        };
        if !amount.valid(5)
            || amount.by_rank.len() != 5
            || amount.flat_per_stack <= 0.
            || *amount
                != (Formula {
                    by_rank: amount.by_rank.clone(),
                    counter: amount.counter.clone(),
                    flat_per_stack: amount.flat_per_stack,
                    monster_multiplier: 1.,
                    ..Default::default()
                })
            || **policy
                != (DamagePolicy {
                    crit_applies_to_base_only: Some(true),
                    ..Default::default()
                })
        {
            return Err(format!(
                "{}.Damage: expected a critical rank component and non-critical stacks",
                bonus.key
            ));
        }
        let (kill, credit) = entry(a, ir, None, Trigger::OnKill, Recipient::Owner, Timing::Once)?;
        let [BasicEffect::UpdateCounter(c)] = credit.basic_effects.as_slice() else {
            return Err(format!("{}: expected one counter", credit.key));
        };
        if !credit.direct_kill_selector()
            || c.name.is_empty()
            || amount.counter.as_ref() != Some(&c.name)
            || c.add.unwrap_or_default() == 0
            || c.hero_large_minion_or_large_monster_add.unwrap_or_default() == 0
            || *c
                != (CounterChange {
                    name: c.name.clone(),
                    add: c.add,
                    hero_large_minion_or_large_monster_add: c
                        .hero_large_minion_or_large_monster_add,
                    permanent: Some(true),
                    ..Default::default()
                })
        {
            return Err(format!(
                "{}: unmatched permanent counter, amounts or direct kill conditions",
                credit.key
            ));
        }
        Ok(Self {
            source,
            damage,
            kill,
            range,
            uncancellable,
        })
    }
}

impl EnemyRamps {
    fn compile(a: &Ability, ir: &EventIndex, rule: &EffectDefinition) -> Result<Self, String> {
        if a.target_type != TargetType::Unit
            || !a.target_filter.is_some_and(|f| {
                f.team == TargetTeam::Enemy && f.kinds == [Kind::Hero].into_iter().collect()
            })
            || rule.target != Recipient::EnemyHero
            || rule.triggers != [Trigger::OnRelease]
            || ir.listeners(None, &[Trigger::OnRelease]) != 1
            || rule.timing != Timing::Duration
            || !matches!(
                rule.stacking,
                Some(Stacking {
                    scope: Scope::SourceTarget,
                    max: 1,
                    on_reapply: Reapply::Refresh
                })
            )
        {
            return Err(format!(
                "{}: expected enemy hero, OnRelease and SourceTarget refresh",
                rule.key
            ));
        }
        let Some(&[range]) = a.stats.get("range").map(Vec::as_slice) else {
            return Err("stats.range: expected a single range".into());
        };
        if a.stats.len() != 1 || !range.is_finite() || range <= 0. {
            return Err("stats: only a positive range is consumed by targeted ramps".into());
        }
        let mut curves = Vec::new();
        for (idx, op) in rule.basic_effects.iter().enumerate() {
            let err = |why: &str| format!("effects[0] {}.basic_effects[{idx}]: {why}", rule.key);
            let BasicEffect::ModifyStat {
                stat,
                values,
                scaling: Some(s),
            } = op
            else {
                return Err(err("expected a scaled ModifyStat"));
            };
            let attribute = match stat {
                StatChange::Slow => Attribute::MovementSpeed,
                StatChange::AttackSpeedReduction => Attribute::AttackSpeed,
                _ => return Err(err("unsupported ramp stat")),
            };
            if curves.iter().any(|c: &Curve| c.attribute == attribute) {
                return Err(err("duplicate ramp stat"));
            }
            let [base] = values.as_slice() else {
                return Err(err("expected a single initial value"));
            };
            if !base.is_finite()
                || !(0.0..1.0).contains(base)
                || s.max_by_rank.len() != 5
                || s.ramp_per_second_by_rank.len() != 5
            {
                return Err(err(
                    "expected an initial fraction and five ramp rates and maxima",
                ));
            }
            if **s
                != (Scaling {
                    ramp_per_second_by_rank: s.ramp_per_second_by_rank.clone(),
                    max_by_rank: s.max_by_rank.clone(),
                    max_at_modified_duration_end: s.max_at_modified_duration_end,
                    blocked_by_slow_immunity: s.blocked_by_slow_immunity,
                    ..Default::default()
                })
                || (attribute == Attribute::MovementSpeed && s.blocked_by_slow_immunity.is_some())
            {
                return Err(err("unused ramp scaling field"));
            }
            let mut ranks = Vec::new();
            for (&to, &rate) in s.max_by_rank.iter().zip(&s.ramp_per_second_by_rank) {
                if !to.is_finite() || to <= *base || to >= 1. || !rate.is_finite() || rate <= 0. {
                    return Err(err("invalid maximum or rate"));
                }
                let span = ((to - *base) / rate * 1000.).round();
                if !(1.0..=f64::from(MAX_MS)).contains(&span) {
                    return Err(err("invalid ramp duration"));
                }
                ranks.push(Ramp {
                    span_ms: span as u32,
                    to,
                });
            }
            curves.push(Curve {
                attribute,
                base: *base,
                ranks: ranks.into_boxed_slice(),
                cap_at_expiry: s.max_at_modified_duration_end == Some(true),
                blocked_by_slow_immunity: attribute == Attribute::MovementSpeed
                    || s.blocked_by_slow_immunity == Some(true),
            });
        }
        Ok(Self {
            rule: 0,
            range,
            curves: curves.into_boxed_slice(),
        })
    }
}
