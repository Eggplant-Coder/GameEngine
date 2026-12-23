//! Local effect keys resolve inside their spell. Only the immutable index is
//! shared between Worlds. Each bit denotes one binding in authoring order.
use crate::{
    catalog::{Ability, Applies, Route},
    definitions::*,
};

#[derive(Debug)]
pub(crate) struct EventIndex {
    by_event: [u32; Trigger::Multiple as usize],
    actions: u32,
}
impl EventIndex {
    pub(crate) fn build(defs: &[EffectDefinition]) -> Self {
        let mut index = Self {
            by_event: [0; Trigger::Multiple as usize],
            actions: 0,
        };
        for (i, def) in defs.iter().enumerate() {
            let bit = 1u32 << i;
            for event in def.events() {
                index.by_event[event as usize] |= bit;
            }
            if def.is_action() {
                index.actions |= bit;
            }
        }
        index
    }
}

impl BasicEffect {
    pub(crate) fn world_action(&self) -> bool {
        use BasicEffect::*;
        matches!(
            self,
            SendProjectile(_)
                | CreateArea(_)
                | EndArea {}
                | QueryArea { .. }
                | Ray {}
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
        std::iter::once(self.trigger)
            .filter(|e| *e != Trigger::Multiple)
            .chain(self.triggers.iter().copied())
    }
    pub(crate) fn listens(&self, event: Trigger) -> bool {
        self.trigger == event || self.triggers.contains(&event)
    }
    pub(crate) fn valid_selector(&self) -> bool {
        let plural = self.trigger == Trigger::Multiple;
        if plural != !self.triggers.is_empty()
            || self.triggers.len() > 3
            || self.triggers.iter().enumerate().any(|(i, t)| {
                self.triggers[..i].contains(t)
                    || !matches!(
                        t,
                        Trigger::OnProjectileHit | Trigger::OnSpellHit | Trigger::OnHit
                    )
            })
        {
            return false;
        }
        if self.conditions.is_empty() && !plural {
            return true;
        }
        if self.triggers.contains(&Trigger::OnHit) && !self.triggers.contains(&Trigger::OnSpellHit)
        {
            return false;
        }
        // Only the post-contact system has a settled damage record. Never
        // accept a predicate for a consumer that would ignore it.
        self.events().all(|e| {
            matches!(
                e,
                Trigger::OnProjectileHit | Trigger::OnSpellHit | Trigger::OnHit
            )
        }) && !self.is_action()
            && matches!(
                (self.target, self.timing, self.basic_effects.first()),
                (
                    Recipient::HitTarget,
                    Timing::Duration,
                    Some(BasicEffect::Control { .. } | BasicEffect::ModifyStat { .. })
                ) | (
                    Recipient::Owner,
                    Timing::Once,
                    Some(BasicEffect::CooldownRefund { .. })
                )
            )
            && self
                .conditions
                .iter()
                .enumerate()
                .all(|(i, c)| !self.conditions[..i].contains(c))
            && self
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
            .map(|e| (e.trigger, &e.basic_effects[0]))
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
    pub(crate) fn recastable(&self) -> bool {
        matches!(
            self.action(Trigger::OnRecast),
            Some(BasicEffect::EndArea {})
        )
    }
    pub(crate) fn follow_contact(&self) -> bool {
        matches!(
            self.action(Trigger::OnProjectileHit),
            Some(BasicEffect::Dash {
                destination: Destination::HitTarget
            })
        )
    }
    pub(crate) fn follows_last(&self) -> bool {
        matches!(
            self.action(Trigger::OnLastChampionHit),
            Some(BasicEffect::Dash {
                destination: Destination::LastChampion
            })
        )
    }
    pub(crate) fn cone(&self) -> bool {
        matches!(
            self.action(Trigger::OnRelease),
            Some(BasicEffect::EmpowerAttack { cone: true, .. })
        )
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
        } else if self.mode(FlightMode::ReturnShield) || self.target == crate::catalog::Aim::Ally {
            Applies::Allies
        } else {
            Applies::Enemies
        }
    }
    pub(crate) fn cast_query(&self) -> bool {
        matches!(
            self.action(Trigger::OnCast),
            Some(BasicEffect::QueryArea { .. })
        )
    }
    // Classify the validated action set only for the data compiler. Worlds dispatch by event.
    pub(crate) fn route(&self) -> Route {
        if self.cast_query() {
            return Route::Circle;
        }
        match self.action(Trigger::OnRelease) {
            Some(BasicEffect::SendProjectile(p)) => match p.mode {
                FlightMode::Fan => Route::Fan,
                FlightMode::Return | FlightMode::ReturnShield => Route::Return,
                _ => Route::Projectile,
            },
            Some(BasicEffect::Blink {}) => Route::Blink,
            Some(BasicEffect::Ray {}) => Route::Ray,
            Some(BasicEffect::CreateArea(_)) => Route::Instant,
            Some(BasicEffect::QueryArea { .. }) => Route::Circle,
            Some(BasicEffect::EmpowerAttack { .. }) => Route::Empower,
            _ if self.target == crate::catalog::Aim::Ally => Route::Barrier,
            _ => Route::Custom,
        }
    }
}
