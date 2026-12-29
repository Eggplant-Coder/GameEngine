//! Spell-owned deadlines. Damage, movement and passive handlers request changes
//! here in their original phase. No extra tick, event queue or serialized state.
use crate::{
    BasicEffect, Champion, Inputs, SEATS, Slot, SpellDefinition, Status, Trigger, World, cooldown,
    definitions::Recast, definitions::ShieldKind, ms, spell_effects::Runtime, state::Hero,
};

impl World {
    // Called at the existing upkeep boundary. A missed deadline is still ready,
    // but a remaining personal shield must not be refilled every tick.
    pub(crate) fn ready_shields(&mut self) {
        let t = self.tick();
        for i in 0..SEATS {
            let h = &self.s.heroes[i];
            let u = &mut self.s.units[h.id];
            if !u.alive() || !cooldown::ready(h.passive_until, t) {
                continue;
            }
            let Some(p) = self.rules.try_passive(h.champion) else {
                continue;
            };
            let Some(d) = p.listeners(None, &[Trigger::OnCooldownReady]).next() else {
                continue;
            };
            if self.s.effects.personal_shield(h.id, u, t) {
                continue;
            }
            if let BasicEffect::Shield {
                kind: ShieldKind::All,
                amount,
            } = &d.basic_effects[0]
            {
                let value = amount.eval(Inputs {
                    owner_max_hp: u.max_hp,
                    ..Default::default()
                });
                self.s
                    .effects
                    .apply(h.id, u, h.id, t, Status::Shield, u32::MAX, value);
                self.refresh_stats(i);
            }
        }
    }
}

impl Hero {
    pub(crate) fn finish_empower_cooldown(&mut self, tick: u32) {
        if let Some((slot, ticks)) = self.runtime.delayed_cooldown.take() {
            self.restart_spell(slot, tick, ticks)
        }
    }

    pub(crate) fn start_cast_cooldown(
        &mut self,
        slot: Slot,
        def: &SpellDefinition,
        now: u32,
        haste: f64,
    ) {
        let k = slot.index();
        let rank = self.rank[k];
        let mut ticks = def.cooldown_at(rank, haste, self.permanent_stacks);
        if let Some(form) = self.runtime.form
            && form.until > now
            && form.reduced == Some(slot)
        {
            ticks = (f64::from(ticks) * form.factor).ceil() as u32;
        }
        self.ready[k] = if let Some(ammo) = &def.ammo {
            let seconds = ammo.recharge[usize::from(rank - 1).min(ammo.recharge.len() - 1)];
            let interval = cooldown::recharge_ms(seconds, haste);
            let lockout = if ammo.static_cd {
                def.cooldown(rank)
            } else {
                ticks
            };
            self.stock[k].consume(now, ammo.max, interval, lockout)
        } else {
            cooldown::start(now, ticks)
        };
        if self.champion == Champion::Morgana && slot == Slot::W {
            self.runtime.puddle_cooldown = ticks;
        }
    }

    pub(crate) fn restart_spell(&mut self, slot: Slot, now: u32, ticks: u32) {
        self.ready[slot.index()] = cooldown::start(now, ticks);
    }

    pub(crate) fn reset_spell(&mut self, slot: Slot, now: u32) {
        self.ready[slot.index()] = now;
    }

    pub(crate) fn refund_spell(&mut self, slot: Slot, ticks: u32, earliest: u32) {
        let until = &mut self.ready[slot.index()];
        *until = cooldown::reduce(*until, ticks, earliest);
    }

    pub(crate) fn refund_basics_remaining(&mut self, now: u32, ratio: f64) {
        for deadline in &mut self.ready[..3] {
            let remaining = cooldown::remaining(*deadline, now);
            if remaining != 0 {
                let ticks = cooldown::fraction(remaining, ratio, cooldown::Rounding::WholeTicks);
                *deadline = cooldown::reduce(*deadline, ticks, now);
            }
        }
    }

    pub(crate) fn restart_passive(&mut self, now: u32, ticks: u32) {
        self.passive_until = cooldown::start(now, ticks);
    }

    pub(crate) fn refund_passive(&mut self, ticks: u32) {
        self.passive_until = cooldown::reduce(self.passive_until, ticks, 0);
    }
}

impl Runtime {
    pub(crate) fn has_recast(&self, now: u32) -> bool {
        self.recasts > 0 && self.recast_until > now
    }

    pub(crate) fn open_recast(&mut self, now: u32, ticks: u32, count: u8) {
        self.recast_ready = now;
        self.recast_until = cooldown::start(now, ticks);
        self.recasts = count;
    }

    pub(crate) fn spend_recast(&mut self) {
        self.recasts = self.recasts.saturating_sub(1);
    }

    pub(crate) fn advance_recast(&mut self, now: u32, plan: Recast) {
        if self.recast_until <= now {
            self.open_recast(now, ms(plan.window_ms), plan.initial_recasts);
        } else {
            self.spend_recast();
        }
        self.recast_ready = cooldown::start(now, ms(plan.period_ms));
    }

    pub(crate) fn extend_recast(&mut self, now: u32, ticks: u32) {
        if self.recast_until > now {
            self.recast_until = self.recast_until.max(cooldown::start(now, ticks));
        }
    }

    pub(crate) fn grant_recast(&mut self, now: u32, amount: u8, cap: u8) {
        if self.recast_until > now {
            self.recasts = self.recasts.saturating_add(amount).min(cap);
        }
    }
}
