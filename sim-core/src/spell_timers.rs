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
    /// For a defense or a channel that ended without producing an attack.
    /// The caller takes the owning state before completing its clock.
    pub(crate) fn finish_effect_cooldown(
        &mut self,
        inv: crate::spellbook::Invocation,
        tick: u32,
        rules: &crate::Rules,
        battle: Option<&crate::lanes::Battle>,
    ) {
        let def = inv.read(rules);
        if def.cooldown_start == crate::CooldownStartPolicy::EffectEnd {
            let haste = self.spell_haste(rules, battle, inv.team, tick);
            self.start_spell_cooldown(inv.key.slot, def, inv.key.rank, tick, haste);
        }
    }
    pub(crate) fn spell_haste(
        &self,
        rules: &crate::Rules,
        battle: Option<&crate::lanes::Battle>,
        team: crate::Team,
        now: u32,
    ) -> f64 {
        let mut haste = self
            .items
            .iter()
            .filter_map(|n| rules.items.get(n)?.stats.get("haste"))
            .sum::<f64>();
        if self.buffs.blue > now {
            haste += rules.jungle.blue_haste[self.level as usize - 1];
        }
        if let Some(b) = battle {
            haste += 5. * b.jungle.drakes[team.side()][4] as f64;
        }
        haste
    }

    fn cooldown_factor(&self, slot: Slot, now: u32) -> f64 {
        self.runtime
            .form
            .filter(|form| form.until > now && form.reduced == Some(slot))
            .map_or(1., |f| f.factor)
    }

    /// A new form shortens only an existing countdown, exactly once.
    pub(crate) fn modify_remaining(&mut self, slot: Slot, now: u32, multiplier: f64) {
        let remaining = cooldown::remaining(self.ready[slot.index()], now);
        if remaining != 0 && self.runtime.delayed_cooldown.is_none_or(|(s, _)| s != slot) {
            let ticks = (f64::from(remaining) * multiplier).ceil() as u32;
            self.restart_spell(slot, now, ticks);
        }
    }

    /// The held attack owns its base duration. No provisional deadline
    /// is exposed and no haste or form multiplier is sampled on arming.
    pub(crate) fn arm_attack(
        &mut self,
        inv: crate::spellbook::Invocation,
        until: u32,
        def: &SpellDefinition,
    ) {
        self.runtime.empowered_used = 0;
        self.runtime.empowered = Some((inv, until));
        self.runtime.delayed_cooldown =
            (def.cooldown_start == crate::CooldownStartPolicy::EffectEnd).then(|| {
                (
                    inv.key.slot,
                    crate::millis(def.base_cooldown_seconds(inv.key.rank, self.permanent_stacks)),
                )
            });
    }

    pub(crate) fn finish_empower_cooldown(
        &mut self,
        tick: u32,
        rules: &crate::Rules,
        battle: Option<&crate::lanes::Battle>,
        team: crate::Team,
    ) {
        if let Some((slot, base_ms)) = self.runtime.delayed_cooldown.take() {
            let haste = self.spell_haste(rules, battle, team, tick);
            let seconds = f64::from(base_ms) / 1000. * self.cooldown_factor(slot, tick);
            self.restart_spell(slot, tick, cooldown::duration(seconds, haste))
        }
    }

    pub(crate) fn start_spell_cooldown(
        &mut self,
        slot: Slot,
        def: &SpellDefinition,
        rank: u8,
        now: u32,
        haste: f64,
    ) {
        let k = slot.index();
        let base = def.base_cooldown_seconds(rank, self.permanent_stacks);
        let haste = if def.toggle && def.value("static_cd", rank) == Some(1.) {
            0.
        } else {
            haste
        };
        let ticks = cooldown::duration(base * self.cooldown_factor(slot, now), haste);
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
