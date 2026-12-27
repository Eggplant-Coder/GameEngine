//! Finite continuations for state expiry and interruptible channels. The
//! original invocation carries rank and source life across snapshot boundaries.
use crate::{spellbook::Invocation, *};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Continuation {
    pub inv: Invocation,
    pub due: u32,
    pub trigger: Trigger,
}
impl World {
    pub(crate) fn defer_rule(
        &mut self,
        mut inv: Invocation,
        from: u8,
        trigger: Trigger,
        ticks: u32,
    ) {
        inv.producer = Some(from);
        self.s.effects.continuations.retain(|job| {
            !(job.inv.owner == inv.owner
                && job.inv.key.slot == inv.key.slot
                && job.inv.producer == inv.producer)
        });
        self.s.effects.continuations.push(Continuation {
            inv,
            due: self.s.tick + ticks,
            trigger,
        });
    }

    pub(crate) fn continue_actions(&mut self) {
        if self.s.effects.continuations.is_empty() {
            return;
        }
        let mut jobs = std::mem::take(&mut self.s.effects.continuations);
        jobs.retain(|job| {
            let t = self.tick();
            let inv = job.inv;
            let Some(owner) = self
                .s
                .units
                .get(inv.owner)
                .filter(|u| u.life == inv.owner_life && u.alive())
            else {
                return false;
            };
            let Some(i) = owner.seat else { return false };
            if job.trigger == Trigger::OnChannelComplete && (owner.stunned > t || owner.silence > t)
            {
                self.emit(EventKind::Interrupted, inv.owner, None, 0.);
                return false;
            }
            if t < job.due {
                return true;
            }
            for d in inv
                .read(&self.rules)
                .listeners(inv.producer, &[job.trigger])
            {
                match d.basic_effects.first() {
                    Some(BasicEffect::EmpowerAttack { .. }) => {
                        self.s.heroes[i as usize].runtime.empowered = Some((
                            Invocation {
                                producer: Some(inv.read(&self.rules).rule_id(d)),
                                ..inv
                            },
                            t + d.duration_at(inv.key.rank),
                        ));
                    }
                    Some(BasicEffect::ModifyStat {
                        stat: StatChange::Slow,
                        ..
                    }) => {
                        self.s.effects.slow(
                            inv.owner,
                            &mut self.s.units[inv.owner],
                            inv.owner,
                            t,
                            d.stat(inv.key.rank),
                            d.duration_at(inv.key.rank),
                            SlowCurve::Constant,
                        );
                    }
                    _ => unreachable!("validated continuation"),
                }
            }
            false
        });
        self.s.effects.continuations = jobs;
    }

    pub(crate) fn apply_ramp(&mut self, inv: Invocation) {
        let t = self.tick();
        let Some((target, life)) = inv.selected else {
            return;
        };
        let Some(u) =
            self.s.units.get_mut(target).filter(|u| {
                u.alive() && u.life == life && u.immune_until <= t && u.magic_until <= t
            })
        else {
            return;
        };
        for rule in inv.read(&self.rules).listeners(None, &[Trigger::OnRelease]) {
            let duration = u.control(t, rule.duration_at(inv.key.rank));
            for op in &rule.basic_effects {
                let BasicEffect::ModifyStat {
                    stat,
                    values,
                    scaling: Some(curve),
                } = op
                else {
                    continue;
                };
                if u.slow_immune > t
                    && (*stat == StatChange::Slow || curve.blocked_by_slow_immunity == Some(true))
                {
                    continue;
                }
                let kind = match stat {
                    StatChange::Slow => Status::Slow,
                    StatChange::AttackSpeedReduction => Status::Cripple,
                    _ => continue,
                };
                let i = inv.key.rank as usize - 1;
                let to = curve.max_by_rank[i];
                let ramp_ms =
                    ((to - values[0]) / curve.ramp_per_second_by_rank[i] * 1000.).round() as u32;
                let span = if curve.max_at_modified_duration_end == Some(true) {
                    ramp_ms.min(elapsed_ms(duration))
                } else {
                    ramp_ms
                };
                self.s.effects.linear(
                    target,
                    u,
                    inv.owner,
                    kind,
                    t,
                    t + duration,
                    values[0],
                    span,
                    to,
                );
            }
        }
    }
}
