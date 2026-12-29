//! Local effect keys resolve inside their spell. Only the immutable index is
//! shared between Worlds. Each bit denotes one binding in authoring order.
use crate::{
    catalog::{Ability, Applies, Route},
    definitions::*,
};

pub(crate) use crate::graph::EventIndex;

impl BasicEffect {
    pub(crate) fn world_action(&self) -> bool {
        use BasicEffect::*;
        matches!(
            self,
            SendProjectile(_)
                | CreateArea(_)
                | EndArea { .. }
                | EndEffect { .. }
                | Dodge { .. }
                | NativeAction { .. }
                | QueryArea { .. }
                | Dash { .. }
                | Blink {}
                | EmpowerAttack { .. }
        )
    }
}
impl EffectDefinition {
    pub(crate) fn is_action(&self) -> bool {
        self.basic_effects
            .first()
            .is_some_and(BasicEffect::world_action)
    }
    pub(crate) fn events(&self) -> impl Iterator<Item = Trigger> + '_ {
        self.triggers.iter().copied()
    }
    pub(crate) fn listens(&self, event: Trigger) -> bool {
        self.triggers.contains(&event)
    }
    pub(crate) fn valid_arrays(&self) -> bool {
        !self.triggers.is_empty()
            && self
                .triggers
                .iter()
                .enumerate()
                .all(|(i, t)| !self.triggers[..i].contains(t))
            && self
                .conditions
                .iter()
                .enumerate()
                .all(|(i, c)| !self.conditions[..i].contains(c))
    }
    pub(crate) fn direct_kill_selector(&self) -> bool {
        use crate::parameters::{AttackSource, Exclusion};
        let excluded = [
            Exclusion::JunglePlant,
            Exclusion::NonTurretStructure,
            Exclusion::SecondaryDamage,
        ];
        self.triggers == [Trigger::OnKill]
            && self.from.is_none()
            && self.target == Recipient::Owner
            && self.timing == Timing::Once
            && self.conditions.len() == 2
            && self
                .conditions
                .contains(&Condition::KilledWith(AttackSource::EmpoweredBasicAttack))
            && self.conditions.iter().any(|c| match c {
                Condition::Exclude(kinds) => {
                    kinds.len() == excluded.len() && excluded.iter().all(|k| kinds.contains(k))
                }
                _ => false,
            })
            && matches!(self.basic_effects.as_slice(), [BasicEffect::UpdateCounter(c)] if c.permanent == Some(true))
    }
    pub(crate) fn valid_selector(&self) -> bool {
        // Compiling a reserve graph is independent from certifying a live handler.
        if !self.valid_arrays() || self.area_query.is_some() {
            return false;
        }
        if self.triggers.len() == 1 && self.conditions.is_empty() {
            return true;
        }
        if self.direct_kill_selector() {
            return true;
        }
        if let [Condition::EndReasonIn(reasons)] = self.conditions.as_slice()
            && let [event] = self.triggers.as_slice()
        {
            if !EndReason::valid_for(*event, reasons) {
                return false;
            }
            return match event {
                Trigger::OnAreaEnd => !self.is_action(),
                Trigger::OnEffectEnd => {
                    self.from.is_some()
                        && self.target == Recipient::Owner
                        && matches!(
                            (self.timing, self.basic_effects.as_slice()),
                            (
                                Timing::Duration,
                                [BasicEffect::ModifyStat {
                                    stat: StatChange::Slow,
                                    scaling: None,
                                    ..
                                }]
                            ) | (
                                Timing::Once,
                                [BasicEffect::QueryArea {
                                    shape: Shape::Circle,
                                    delay_ms: 0,
                                    travel: None,
                                    ..
                                }]
                            )
                        )
                }
                _ => false,
            };
        }
        if self.is_action() {
            return self.conditions.is_empty()
                && self.triggers.len() == 2
                && self.listens(Trigger::OnRelease)
                && self.listens(Trigger::OnRecast)
                && matches!(
                    self.basic_effects.first(),
                    Some(BasicEffect::Dash {
                        destination: Destination::CastPoint,
                        ..
                    })
                );
        }
        if self.triggers.as_slice() == [Trigger::OnTakedown] {
            return self.conditions.len()==3 && self.conditions.contains(&Condition::OwnerAlive)
               && self.conditions.contains(&Condition::RecastWindowActive)
               && self.conditions.iter().any(|c|matches!(c,Condition::CreditWithin{seconds_ref} if seconds_ref=="Passive.stats.window"));
        }
        if self.listens(Trigger::OnHit) && !self.listens(Trigger::OnSpellHit) {
            return false;
        }
        // Reject predicates without a consumer: the contact listener has a
        // settled damage record, but a projectile producer does not.
        self.events().all(|t| {
            matches!(
                t,
                Trigger::OnProjectileHit | Trigger::OnSpellHit | Trigger::OnHit
            )
        }) && matches!(
            (&self.target, self.timing, self.basic_effects.first()),
            (
                Recipient::HitTarget,
                Timing::Duration,
                Some(BasicEffect::Control { .. } | BasicEffect::ModifyStat { .. })
            ) | (
                Recipient::Owner,
                Timing::Once,
                Some(BasicEffect::CooldownRefund { .. })
            )
        ) && self.conditions.iter().all(|c| {
            matches!(
                c,
                Condition::Hero | Condition::Minion | Condition::Monster | Condition::HealthLost
            )
        }) && self
            .conditions
            .iter()
            .filter(|c| **c != Condition::HealthLost)
            .count()
            <= 1
    }
}

impl Ability {
    /// Union before iteration: one collision bearing two tags never runs
    /// the same binding twice, and distinct sibling bindings keep their order.
    pub(crate) fn matching<'a>(
        &'a self,
        tags: &[Trigger],
    ) -> impl Iterator<Item = &'a EffectDefinition> {
        let mask = if let Some(index) = &self.index {
            tags.iter().fold(0, |m, t| m | index.by_event[*t as usize])
        } else {
            self.effects.iter().enumerate().fold(0, |m, (i, e)| {
                if tags.iter().any(|t| e.listens(*t)) {
                    m | 1u32.checked_shl(i as u32).unwrap_or(0)
                } else {
                    m
                }
            })
        };
        self.selected(mask)
    }
    pub(crate) fn listeners(
        &self,
        from: Option<u8>,
        tags: &[Trigger],
    ) -> impl Iterator<Item = &EffectDefinition> {
        let index = self.index.as_deref().expect("compiled spell");
        self.selected(index.listeners(from, tags))
    }
    pub(crate) fn rule_id(&self, rule: &EffectDefinition) -> u8 {
        self.effects
            .iter()
            .position(|item| std::ptr::eq(item, rule))
            .expect("rule in its own definition") as u8
    }
    fn selected(&self, mut bits: u32) -> impl Iterator<Item = &EffectDefinition> {
        std::iter::from_fn(move || {
            if bits == 0 {
                return None;
            }
            let i = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            Some(&self.effects[i])
        })
    }
    pub(crate) fn actions(&self) -> impl Iterator<Item = (Trigger, &BasicEffect)> {
        let bits = self.index.as_ref().map_or_else(
            || {
                self.effects
                    .iter()
                    .take(32)
                    .enumerate()
                    .fold(0, |m, (i, e)| if e.is_action() { m | 1 << i } else { m })
            },
            |x| x.actions,
        );
        self.selected(bits)
            .flat_map(|e| e.events().map(move |event| (event, &e.basic_effects[0])))
    }
    pub(crate) fn action(&self, t: Trigger) -> Option<&BasicEffect> {
        if let Some(index) = &self.index {
            let mask = index.actions & index.by_event[t as usize];
            return (mask != 0)
                .then(|| &self.effects[mask.trailing_zeros() as usize].basic_effects[0]);
        }
        self.actions()
            .find_map(|(event, op)| (event == t).then_some(op))
    }
    pub(crate) fn producer(&self, t: Trigger) -> Option<u8> {
        let index = self.index.as_ref()?;
        let bits = index.by_event[t as usize] & index.actions;
        (bits != 0).then_some(bits.trailing_zeros() as u8)
    }
    pub(crate) fn projectile(&self) -> Option<&ProjectileSpec> {
        self.actions().find_map(|(_, op)| {
            if let BasicEffect::SendProjectile(p) = op {
                Some(p)
            } else {
                None
            }
        })
    }
    #[cfg(test)]
    pub(crate) fn projectile_mut(&mut self) -> Option<&mut ProjectileSpec> {
        self.effects
            .iter_mut()
            .find_map(|e| match e.basic_effects.first_mut()? {
                BasicEffect::SendProjectile(p) => Some(p),
                _ => None,
            })
    }
    #[cfg(test)]
    pub(crate) fn area_mut(&mut self) -> Option<&mut AreaDefinition> {
        self.effects
            .iter_mut()
            .find_map(|e| match e.basic_effects.first_mut()? {
                BasicEffect::CreateArea(a) => Some(a),
                _ => None,
            })
    }
    pub(crate) fn area(&self) -> Option<&AreaDefinition> {
        self.actions().find_map(|(_, op)| {
            if let BasicEffect::CreateArea(a) = op {
                Some(a)
            } else {
                None
            }
        })
    }
    pub(crate) fn acquires_targets(&self) -> bool {
        matches!(self.action(Trigger::OnRelease),Some(BasicEffect::SendProjectile(p)) if p.acquire.is_some())
    }
    pub(crate) fn collects_fragments(&self) -> bool {
        self.effects
            .iter()
            .any(|e| e.listens(Trigger::OnMinionOrMonsterKill) && e.threshold.is_some())
    }
    pub(crate) fn recastable(&self) -> bool {
        matches!(
            self.action(Trigger::OnRecast),
            Some(BasicEffect::EndArea { .. })
        )
    }
    pub(crate) fn follow_contact(&self) -> bool {
        matches!(
            self.action(Trigger::OnProjectileHit),
            Some(BasicEffect::Dash {
                destination: Destination::HitTarget,
                ..
            })
        )
    }
    pub(crate) fn follows_last(&self) -> bool {
        matches!(
            self.action(Trigger::OnLastChampionHit),
            Some(BasicEffect::Dash {
                destination: Destination::LastChampion,
                ..
            })
        )
    }
    pub(crate) fn cone(&self) -> bool {
        matches!(
            self.action(Trigger::OnRelease),
            Some(BasicEffect::EmpowerAttack { cone: true, .. })
        )
    }
    /// Named parameters that moved from V2 stats to a typed V3 producer.
    /// Never duplicate the authored numbers in a second mutable table.
    pub(crate) fn action_value(&self, key: &str) -> Option<f64> {
        if key == "range_bonus"
            && let Some(p) = self.strike()
        {
            return Some(p.range);
        }
        if let Some(r) = self.recast {
            match key {
                "charges" => return Some(r.initial_recasts.into()),
                "limit" => return Some(r.max_recasts.into()),
                "window" => return Some(r.window_ms as f64 / 1000.),
                "period" => return Some(r.period_ms as f64 / 1000.),
                _ => {}
            }
        }
        if matches!(key, "range" | "dash")
            && let Some(BasicEffect::Dash {
                range: Some(range),
                speed: Some(speed),
                ..
            }) = self.action(Trigger::OnRelease)
        {
            return Some(if key == "range" { *range } else { speed.base });
        }
        if key == "sight" {
            return self
                .matching(&[Trigger::OnAreaStart, Trigger::OnRelease, Trigger::OnCast])
                .find_map(|d| match d.basic_effects.first() {
                    Some(BasicEffect::Vision { radius, .. }) => *radius,
                    _ => None,
                });
        }
        let p = self.projectile()?;
        match key {
            "range" => p.range,
            "speed" => p.speed,
            "count" => p.count.map(f64::from),
            "orbit" => p.acquire.map(|v| v.deadline_ms as f64 / 1000.),
            "delay" => p.acquire.map(|v| v.delay_ms as f64 / 1000.),
            "minion_hp" => p.minion_below_hp.map(|b| b.fraction),
            "minion_multiplier" => p.minion_below_hp.map(|b| b.multiplier),
            "repeat" => p.repeat_multiplier,
            "radius" | "priority_range" => match &p.selection {
                Selection::Priority(s) => {
                    if key == "radius" {
                        Some(s.radius)
                    } else {
                        s.priority_radius
                    }
                }
                _ => None,
            },
            _ => None,
        }
    }

    pub(crate) fn validate_plan(
        &self,
        plan: Option<&crate::composition::Plan>,
    ) -> Result<(), String> {
        let positive = |n: f64| n.is_finite() && n > 0.;
        if self.effects.iter().any(|d| d.inherit_duration) && self.duration_ms == 0 {
            return Err("missing duration".into());
        }
        if let Some(r) = self.recast
            && (r.initial_recasts == 0
                || r.max_recasts < r.initial_recasts
                || r.period_ms == 0
                || r.window_ms > MAX_MS
                || r.period_ms >= r.window_ms)
        {
            return Err("recast: invalid limits or schedule".into());
        }
        let mut grant = false;
        let mut counted =
            self.channel.is_some() && self.recast.is_some() && self.validate_phases().is_ok();
        for (i, e) in self.effects.iter().enumerate() {
            for (j, op) in e.basic_effects.iter().enumerate() {
                let error = |msg: &str| format!("effects[{i}] {}: basic_effects[{j}].{msg}", e.key);
                match op {
                    BasicEffect::GrantRecast { amount } => {
                        if !e.listens(Trigger::OnTakedown)
                            || e.conditions.len() != 3
                            || *amount == 0
                        {
                            return Err(error(
                                "GrantRecast: requires a positive amount and takedown conditions",
                            ));
                        }
                        grant = true;
                    }
                    BasicEffect::Dash {
                        destination: Destination::CastPoint,
                        range,
                        speed,
                        permissions: None,
                    } => {
                        if !range.is_some_and(positive)
                            || !speed.is_some_and(|s| positive(s.base) && s.add.is_some())
                            || !e.listens(Trigger::OnRecast)
                            || !e.listens(Trigger::OnRelease)
                        {
                            return Err(error(
                                "Dash: expected range, speed, OnRelease and OnRecast",
                            ));
                        }
                        counted = true;
                    }
                    BasicEffect::Dash { range, speed, .. }
                        if range.is_some() || speed.is_some() =>
                    {
                        return Err(error(
                            "Dash: unsupported range or speed for this destination",
                        ));
                    }
                    BasicEffect::Dash {
                        destination: Destination::HitTarget,
                        permissions: Some(p),
                        ..
                    } if e.triggers == [Trigger::OnProjectileHit]
                        && !p.allowed_spells.is_empty()
                        && p.allowed_spells
                            .iter()
                            .enumerate()
                            .all(|(n, s)| !s.is_empty() && !p.allowed_spells[..n].contains(s))
                        && !p.allow_spell_casts
                        && !p.distance_dependent
                        && !p.displacement_immune
                        && !p.stop_on_enemy_collision
                        && p.range_override.is_none() => {}
                    BasicEffect::Dash {
                        permissions: Some(_),
                        ..
                    } => {
                        return Err(error(
                            "Dash.permissions: unsupported allowed_spells combination or dash policy",
                        ));
                    }
                    BasicEffect::QueryArea {
                        travel: Some(_), ..
                    } => return Err(error("QueryArea.travel: unsupported travel policy")),
                    BasicEffect::EmpowerAttack {
                        permissions: Some(_),
                        ..
                    } if !matches!(
                        plan,
                        Some(
                            crate::composition::Plan::StackingStrike(_)
                                | crate::composition::Plan::Reactive(
                                    crate::composition::reactive::Contract::EmpoweredMana
                                        | crate::composition::reactive::Contract::Uppercut
                                )
                        )
                    ) =>
                    {
                        return Err(error(
                            "EmpowerAttack.permissions: unsupported attack policy",
                        ));
                    }
                    BasicEffect::CreateArea(AreaDefinition { delay_ms: 1.., .. })
                        if !matches!(plan, Some(crate::composition::Plan::GroundField { .. })) =>
                    {
                        return Err(error("CreateArea.delay_ms: delayed creation unsupported"));
                    }
                    BasicEffect::SendProjectile(p) => {
                        if matches!(p.mode, FlightMode::Piercing(_)) {
                            return Err(error("SendProjectile.mode: unsupported Piercing plan"));
                        }
                        if let Selection::Priority(plan) = &p.selection {
                            if !p.valid_priority(plan) {
                                return Err(error(
                                    "SendProjectile.selection: invalid priority plan",
                                ));
                            }
                        } else {
                            for (name, present) in [
                                ("origin", p.origin.is_some()),
                                ("acquire", p.acquire.is_some()),
                                ("count", p.count.is_some()),
                                ("max_per_target", p.max_per_target.is_some()),
                                ("repeat_multiplier", p.repeat_multiplier.is_some()),
                                ("minion_below_hp", p.minion_below_hp.is_some()),
                            ] {
                                if present {
                                    return Err(error(&format!(
                                        "SendProjectile.{name}: requires priority selection"
                                    )));
                                }
                            }
                            if p.return_path.is_some() {
                                return Err(error(
                                    "SendProjectile.return_path: requires a verified speed",
                                ));
                            }
                            if p.mode == FlightMode::Ground {
                                if !p.range.is_some_and(positive)
                                    || p.speed.is_some() == p.travel_ms.is_some()
                                    || p.speed.is_some_and(|n| !positive(n))
                                {
                                    return Err(error(
                                        "SendProjectile: ground shot requires range and exactly one of speed or travel_ms",
                                    ));
                                }
                            } else if p.range.is_some()
                                || (p.speed.is_some()
                                    && !matches!(
                                        plan,
                                        Some(crate::composition::Plan::Reactive(
                                            crate::composition::reactive::Contract::InterruptShot | crate::composition::reactive::Contract::AcceleratingExecute
                                        ))
                                    ))
                            {
                                return Err(error(
                                    "SendProjectile: unsupported inline speed or range",
                                ));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        if counted != self.recast.is_some() || (grant && !counted) {
            return Err("recast: missing window or repeatable action".into());
        }
        Ok(())
    }
    pub(crate) fn mode(&self, mode: FlightMode) -> bool {
        self.projectile().is_some_and(|p| p.mode == mode)
    }
    pub(crate) fn on_hit(&self) -> bool {
        self.projectile().is_some_and(|p| p.on_hit)
    }
    pub(crate) fn once_per_cast(&self) -> bool {
        self.projectile().is_some_and(|p| p.once_per_cast)
    }
    pub(crate) fn flux(&self) -> bool {
        self.projectile().is_some()
            && self
                .matching(&[Trigger::OnMark])
                .any(|e| e.target == Recipient::HitTarget)
    }
    pub(crate) fn sight_trail(&self) -> bool {
        self.matching(&[Trigger::OnTrail]).next().is_some()
    }
    pub(crate) fn applies(&self) -> Applies {
        if self.flux() {
            Applies::Major
        } else if self.mode(FlightMode::ReturnShield) || self.aim() == crate::catalog::Aim::Ally {
            Applies::Allies
        } else {
            Applies::Enemies
        }
    }
    pub(crate) fn cast_query(&self) -> bool {
        matches!(
            self.action(Trigger::OnCast),
            Some(BasicEffect::QueryArea {
                shape: Shape::Circle,
                ..
            })
        )
    }
    // Classify the validated action set only for the data compiler. Worlds dispatch by event.
    pub(crate) fn route(&self) -> Route {
        if self.cast_query() {
            return Route::Circle;
        }
        match self.action(Trigger::OnRelease) {
            Some(BasicEffect::SendProjectile(p)) if p.acquire.is_some() => Route::Custom,
            Some(BasicEffect::SendProjectile(p)) => match p.mode {
                FlightMode::Fan => Route::Fan,
                FlightMode::Return | FlightMode::ReturnShield => Route::Return,
                _ => Route::Projectile,
            },
            Some(BasicEffect::Blink {}) => Route::Blink,
            Some(BasicEffect::QueryArea {
                shape: Shape::Line, ..
            }) => Route::Ray,
            Some(BasicEffect::CreateArea(_)) => Route::Instant,
            Some(BasicEffect::QueryArea { .. }) => Route::Circle,
            Some(BasicEffect::EmpowerAttack { .. }) => Route::Empower,
            _ if self.aim() == crate::catalog::Aim::Ally => Route::Barrier,
            _ => Route::Custom,
        }
    }
}

impl ProjectileSpec {
    fn valid_priority(&self, plan: &SelectionPlan) -> bool {
        let positive = |n: f64| n.is_finite() && n > 0.;
        let Some(count) = self.count else {
            return false;
        };
        self.trajectory == Trajectory::Homing
            && self.mode == FlightMode::Direct
            && self.origin.is_some()
            && self.speed.is_some_and(positive)
            && self.range.is_none()
            && !self.once_per_cast
            && !self.on_hit
            && self.travel_ms.is_none()
            && self.max_per_target.is_some_and(|n| n > 0 && n <= count)
            && self.acquire.is_none_or(|a| {
                a.delay_ms <= a.fallback_ms
                    && a.fallback_ms < a.deadline_ms
                    && a.deadline_ms <= MAX_MS
                    && (1..=MAX_MS).contains(&a.recent_attack_ms)
            })
            && (self.acquire.is_some() || !plan.priority.contains(&Priority::RecentAttack))
            && self.repeat_multiplier.is_none_or(positive)
            && self
                .minion_below_hp
                .is_none_or(|b| positive(b.fraction) && b.fraction <= 1. && positive(b.multiplier))
            && positive(plan.radius)
            && plan.priority_radius.is_some() == !plan.priority_groups.is_empty()
            && plan.priority_radius.is_none_or(positive)
            && plan
                .priority_groups
                .iter()
                .enumerate()
                .all(|(i, g)| plan.priority.contains(g) && !plan.priority_groups[..i].contains(g))
            && plan.priority.last() == Some(&Priority::Other)
            && plan
                .priority
                .iter()
                .enumerate()
                .all(|(i, g)| !plan.priority[..i].contains(g))
            && plan.tie_break == [TieBreak::Distance, TieBreak::SpawnSerial]
    }
}
