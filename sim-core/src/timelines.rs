//! Dispatch observed ends, without a second timer or a second copy of the listener.
use crate::{definitions::EndReason, spellbook::Invocation, *};

impl World {
    pub(crate) fn dispatch_effect_end(&mut self, inv: Invocation, reason: EndReason) {
        if inv
            .read(&self.rules)
            .listeners(inv.producer, &[Trigger::OnEffectEnd])
            .next()
            .is_some()
        {
            self.route_ops(
                inv,
                Trigger::OnEffectEnd,
                dispatch::Payload::Launch,
                Some(reason),
            );
            self.flush_launch();
        }
    }

    pub(crate) fn dispatch_ended_effects(&mut self) -> Result<(), Reject> {
        while !self.s.effects.ended.is_empty() {
            let mut batch = std::mem::take(&mut self.s.effects.ended);
            for e in batch.drain(..) {
                // The end owns the retired binding. Never look up a newer
                // instance under the same status or act on another life.
                if self
                    .s
                    .units
                    .get(e.target)
                    .is_some_and(|u| u.life == e.life && u.alive())
                    && self
                        .s
                        .units
                        .get(e.inv.owner)
                        .is_some_and(|u| u.life == e.inv.owner_life && u.alive())
                {
                    // Natural expiry was refreshed by upkeep. An early dispel
                    // also changes the effective AS and windup before orders.
                    if e.kind == Status::AttackSpeed
                        && e.reason != EndReason::Expired
                        && let Some(i) = self.s.units[e.target].seat
                    {
                        self.refresh_stats(i as usize);
                    }
                    self.dispatch_effect_end(e.inv, e.reason);
                    self.dispatch.finish()?;
                }
            }
            if self.s.effects.ended.is_empty() {
                self.s.effects.ended = batch;
                break;
            }
        }
        Ok(())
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
