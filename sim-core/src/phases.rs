//! Compile-time phase contracts and the deterministic terminal decision.
use crate::{catalog::Ability, definitions::*, parameters::Action};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(PartialEq)]
pub struct Lockout {
    pub actions: Vec<Action>,
}
impl Lockout {
    pub fn valid(&self) -> bool {
        !self.actions.is_empty() && unique(&self.actions)
    }
}
fn unique<T: PartialEq>(v: &[T]) -> bool {
    v.iter().enumerate().all(|(i, x)| !v[..i].contains(x))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Interrupt {
    Stun,
    Silence,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Outcome {
    #[default]
    Cancel,
    Release,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Channel {
    pub duration_ms: u32,
    pub lockout: Option<Lockout>,
    #[serde(default)]
    pub cancel_on: Vec<Action>,
    pub interruptible_by: Option<Vec<Interrupt>>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Charge {
    pub full_ms: u32,
    pub max_hold_ms: u32,
    #[serde(default)]
    pub on_timeout: Outcome,
    #[serde(default)]
    pub on_interrupt: Outcome,
    pub lockout: Option<Lockout>,
    #[serde(default)]
    pub cancel_on: Vec<Action>,
    pub interruptible_by: Option<Vec<Interrupt>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish {
    Manual,
    Timeout,
    Interrupted,
}
impl Charge {
    pub fn decide(
        &self,
        interrupted: bool,
        expired: bool,
        manual: bool,
    ) -> Option<(Finish, Outcome)> {
        if interrupted {
            Some((Finish::Interrupted, self.on_interrupt))
        } else if expired {
            Some((Finish::Timeout, self.on_timeout))
        } else if manual {
            Some((Finish::Manual, Outcome::Release))
        } else {
            None
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CooldownStartPolicy {
    #[default]
    #[serde(rename = "OnCast")]
    Cast,
    #[serde(rename = "OnRelease")]
    Release,
    #[serde(rename = "OnEffectEnd")]
    EffectEnd,
}

impl Ability {
    fn validate_cooldown_start(&self) -> Result<(), String> {
        if self.stats.contains_key("cd_starts_post_effect") {
            return Err("stats.cd_starts_post_effect was replaced by cooldown_start".into());
        }
        if self.cooldown_start == CooldownStartPolicy::Cast {
            return Ok(());
        }
        if self.ammo.is_some()
            || self.toggle
            || self.charge.is_some()
            || self.recast.is_some()
            || self.cooldown_scale.is_some()
            || self.target_type == crate::catalog::TargetType::Passive
        {
            return Err("cooldown_start: incompatible with this spell lifecycle".into());
        }
        if self.cooldown_start == CooldownStartPolicy::Release {
            if self.channel.is_some() || !self.effects.iter().any(|e| e.listens(Trigger::OnRelease))
            {
                return Err("cooldown_start: no ordinary release".into());
            }
            return Ok(());
        }
        let mut owners = self.effects.iter().filter(|e| {
            matches!(
                e.basic_effects.first(),
                Some(BasicEffect::EmpowerAttack { .. } | BasicEffect::Dodge { .. })
            )
        });
        let owner = owners
            .next()
            .filter(|e| e.timing == Timing::Duration && e.from.is_none() && e.duration_ms > 0);
        let expected = if self.channel.is_some() {
            Trigger::OnChannelComplete
        } else {
            Trigger::OnRelease
        };
        if owners.next().is_some()
            || owner.is_none_or(|e| {
                e.triggers != [expected]
                    || !e.conditions.is_empty()
                    || (self.channel.is_some()
                        && !matches!(
                            e.basic_effects.first(),
                            Some(BasicEffect::EmpowerAttack { .. })
                        ))
            })
        {
            return Err(
                "cooldown_start: OnEffectEnd needs one timed attack or defense owner".into(),
            );
        }
        Ok(())
    }
    pub(crate) fn validate_phases(&self) -> Result<(), String> {
        self.validate_cooldown_start()?;
        let channel = self.channel.as_ref();
        let charge = self.charge.as_ref();
        if channel.is_some() || charge.is_some() {
            let mut shots = self.effects.iter().filter(|e| e.listens(Trigger::OnRecast));
            match (self.recast, shots.next()) {
                (None, None) => {}
                (Some(plan), Some(e))
                    if channel.is_some_and(|c| c.duration_ms >= plan.window_ms)
                        && plan.initial_recasts > 0
                        && plan.initial_recasts == plan.max_recasts
                        && plan.period_ms > 0
                        && plan.period_ms < plan.window_ms
                        && shots.next().is_none()
                        && e.from.is_none()
                        && e.triggers == [Trigger::OnRecast]
                        && e.conditions.is_empty()
                        && matches!(e.basic_effects.as_slice(),[BasicEffect::SendProjectile(s)] if s.trajectory==Trajectory::Linear && s.mode==FlightMode::Direct && !s.once_per_cast && s.acquire.is_none()) =>
                    {}
                _ => return Err("phase: unsupported recast during sustained phase".into()),
            }
            if !self
                .effects
                .iter()
                .any(|e| e.listens(Trigger::OnChannel) && e.from.is_none())
            {
                return Err("phase: missing root OnChannel entry".into());
            }
        }
        if usize::from(channel.is_some()) + usize::from(charge.is_some()) + usize::from(self.toggle)
            > 1
        {
            return Err("channel, charge and toggle are mutually exclusive".into());
        }
        if let Some(c) = channel {
            if !(1..=MAX_MS).contains(&c.duration_ms) {
                return Err("channel.duration_ms outside valid range".into());
            }
            validate_policy(
                c.lockout.as_ref(),
                &c.cancel_on,
                c.interruptible_by.as_deref(),
            )?;
        }
        if let Some(c) = charge {
            if c.full_ms == 0 || c.max_hold_ms > MAX_MS || c.full_ms > c.max_hold_ms {
                return Err("charge.full_ms and max_hold_ms invalid".into());
            }
            validate_policy(
                c.lockout.as_ref(),
                &c.cancel_on,
                c.interruptible_by.as_deref(),
            )?;
        }
        let upkeep = &self.cost;
        if self.toggle {
            if !(upkeep.per_second.is_finite()
                && upkeep.per_second > 0.
                && upkeep.stop_when_unaffordable)
                || self.stats.contains_key("mana_per_second")
                || self.cast != 0.
                || !self.effects.iter().any(|e| e.listens(Trigger::OnToggleOn))
            {
                return Err("toggle: expected one cost.per_second and OnToggleOn".into());
            }
        } else if upkeep.per_second != 0. || upkeep.stop_when_unaffordable {
            return Err("cost.per_second requires toggle".into());
        }
        if self.duration_ms > MAX_MS
            || self.cooldown_modifier.as_ref().is_some_and(|m| {
                !m.multiplier.is_finite()
                    || m.multiplier <= 0.
                    || m.multiplier > 1.
                    || self.duration_ms == 0
            })
        {
            return Err("unsupported duration or cooldown modifier".into());
        }
        for (i, d) in self.effects.iter().enumerate() {
            if d.inherit_duration
                && (self.duration_ms == 0 || d.duration_ms != 0 || d.timing != Timing::Duration)
            {
                return Err(format!("{}: duplicate or missing source duration", d.key));
            }
            if d.listens(Trigger::OnAreaPulse) && d.timing != Timing::Once {
                return Err(format!("{}: second area clock", d.key));
            }

            for (j, t) in d.events().enumerate() {
                use Trigger::*;
                let reason = match t {
                    OnToggleOn | OnToggleOff if !self.toggle || d.from.is_some() => {
                        Some("requires a root toggle")
                    }
                    OnRelease if channel.is_some() => Some("channel cannot release"),
                    OnRelease if self.toggle => Some("toggle uses OnToggleOn or OnToggleOff"),
                    OnChannel | WhileChanneling if channel.is_none() && charge.is_none() => {
                        Some("missing channel or charge")
                    }
                    OnChannelComplete if channel.is_none() => Some("missing channel"),
                    OnInterrupted if channel.is_none() && charge.is_none() => {
                        Some("no interruptible phase")
                    }
                    OnRecast
                        if self.recast.is_none()
                            && !matches!(
                                d.basic_effects.first(),
                                Some(BasicEffect::EndArea { .. } | BasicEffect::EndEffect { .. })
                            ) =>
                    {
                        Some("no recast window or referenced end")
                    }
                    OnChannel | OnChannelComplete | OnInterrupted | WhileChanneling
                        if d.from.is_some() =>
                    {
                        Some("phase entry must not specify from")
                    }
                    _ => None,
                };
                if let Some(reason) = reason {
                    return Err(format!(
                        "effects[{i}] {} triggers[{j}] {t:?}: {reason}",
                        d.key
                    ));
                }
            }
            for op in &d.basic_effects {
                match op {
                    BasicEffect::CreateArea(zone) => {
                        let sustained = zone.lifetime == AreaLifetime::WhileSourceActive;
                        if !zone.radius_per_bonus_size_percent.is_finite()
                            || zone.radius_per_bonus_size_percent < 0.
                            || (sustained
                                && (!self.toggle
                                    || !zone.follows()
                                    || zone.duration_ms != 0
                                    || self.duration_ms != 0
                                    || d.triggers != [Trigger::OnToggleOn]))
                            || (!sustained
                                && ((zone.duration_ms == 0) == (self.duration_ms == 0)
                                    || self.toggle))
                            || (zone.follows()
                                && (!matches!(zone.shape, Shape::Circle)
                                    || zone.interval_ms == 0
                                    || zone.delay_ms != 0
                                    || (!sustained && d.triggers != [Trigger::OnRelease])))
                            || (!zone.follows() && zone.radius_per_bonus_size_percent != 0.)
                        {
                            return Err(format!(
                                "{}: invalid area anchor, lifetime or duration",
                                d.key
                            ));
                        }
                    }
                    BasicEffect::SendProjectile(p)
                        if p.owner_lockout.as_ref().is_some_and(|l| !l.valid()) =>
                    {
                        return Err(format!("{} invalid owner_lockout", d.key));
                    }
                    BasicEffect::Lockout(l)
                        if !l.valid()
                            || d.timing != Timing::Duration
                            || d.target != Recipient::Owner
                            || d.triggers != [Trigger::OnProjectileHit] =>
                    {
                        return Err(format!("{} invalid Lockout", d.key));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
}
fn validate_policy(
    lock: Option<&Lockout>,
    cancel: &[Action],
    interrupt: Option<&[Interrupt]>,
) -> Result<(), String> {
    if !unique(cancel)
        || interrupt.is_some_and(|v| !unique(v))
        || lock.is_some_and(|l| !l.valid() || l.actions.iter().any(|a| cancel.contains(a)))
    {
        return Err(
            "phase: duplicate or conflicting lockout.actions, cancel_on or interruptible_by".into(),
        );
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CooldownModifier {
    pub spell: String,
    pub multiplier: f64,
    pub apply_to_running: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpellCost {
    pub mana: Vec<f64>,
    pub health: Option<crate::policies::HealthCost>,
    pub by_stack: Option<crate::policies::StackCost>,
    #[serde(default)]
    pub per_second: f64,
    #[serde(default)]
    pub stop_when_unaffordable: bool,
}
impl std::ops::Deref for SpellCost {
    type Target = [f64];
    fn deref(&self) -> &[f64] {
        &self.mana
    }
}
pub fn read_cost<'de, D: serde::Deserializer<'de>>(d: D) -> Result<SpellCost, D::Error> {
    if !d.is_human_readable() {
        return SpellCost::deserialize(d);
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Form {
        Simple(Vec<f64>),
        Detailed(SpellCost),
    }
    Ok(match Form::deserialize(d)? {
        Form::Simple(mana) => SpellCost {
            mana,
            ..Default::default()
        },
        Form::Detailed(v) => v,
    })
}
pub fn write_cost<S: serde::Serializer>(c: &SpellCost, s: S) -> Result<S::Ok, S::Error> {
    if s.is_human_readable()
        && c.per_second == 0.
        && !c.stop_when_unaffordable
        && c.health.is_none()
        && c.by_stack.is_none()
    {
        c.mana.serialize(s)
    } else {
        c.serialize(s)
    }
}
