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
        let Some((target, life)) = inv.selected else {
            return;
        };
        let t = self.tick();
        let Some(u) = self.s.units.get_mut(target).filter(|u| {
            u.kind == Kind::Hero
                && u.team == inv.team.opp()
                && u.life == life
                && u.alive()
                && u.untargetable <= t
                && u.immune_until <= t
                && u.magic_until <= t
        }) else {
            return;
        };
        let spell = inv.read(&self.rules);
        let plan = spell.enemy_ramps().expect("compiled targeted ramp");
        let duration = u.control(t, spell.effects[usize::from(plan.rule)].duration());
        #[cfg(test)]
        self.dispatch.ramp_work.push((inv.cast, plan.rule, 0));
        for curve in &plan.curves {
            if u.slow_immune > t && curve.blocked_by_slow_immunity {
                continue;
            }
            let kind = match curve.attribute {
                composition::Attribute::MovementSpeed => Status::Slow,
                composition::Attribute::AttackSpeed => Status::Cripple,
            };
            let ramp = curve.ranks[usize::from(inv.key.rank - 1)];
            let span = if curve.cap_at_expiry {
                ramp.span_ms.min(elapsed_ms(duration))
            } else {
                ramp.span_ms
            };
            self.s.effects.linear(
                target,
                u,
                inv.owner,
                kind,
                t,
                t + duration,
                curve.base,
                span,
                ramp.to,
            );
            #[cfg(test)]
            {
                self.dispatch.ramp_work.last_mut().unwrap().2 += 1;
            }
        }
    }
}
