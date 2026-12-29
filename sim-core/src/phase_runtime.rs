//! One active sustained phase per caster. The short windup stays in Hero.cast.
use crate::{
    parameters::Action, phases::Interrupt, spell_effects::Runtime, spellbook::Invocation,
    state::Unit, *,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct ActivePhase {
    pub inv: Invocation,
    pub start: u32,
    pub until: u32,
    pub paid: f64,
    pub shots: RecastClock,
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum SpellPhase {
    CastTime(bool),
    Channel(ActivePhase),
    Charge(ActivePhase),
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct ActionLease {
    pub flight: EntityId,
    pub life: u32,
    pub cast: u64,
    pub until: Option<u32>,
    pub mask: u8,
}
impl ActionLease {
    pub fn mask(actions: &[Action]) -> u8 {
        actions.iter().fold(0, |m, &a| m | 1 << a as u8)
    }
}
impl Runtime {
    pub fn locked(&self, action: Action, now: u32) -> bool {
        self.locks
            .iter()
            .any(|l| l.until.is_none_or(|t| now < t) && l.mask & (1 << action as u8) != 0)
    }
}
impl ActivePhase {
    pub fn channel_recast(&self, rules: &Rules) -> Option<definitions::Recast> {
        let d = self.inv.read(rules);
        d.channel.as_ref()?;
        d.recast
    }
    pub fn window(self, plan: definitions::Recast) -> u32 {
        self.until.min(self.start + ms(plan.window_ms))
    }
    pub fn cut(self, rules: &Rules, u: &Unit, now: u32) -> bool {
        let a = self.inv.read(rules);
        let policy = if let Some(c) = &a.charge {
            &c.interruptible_by
        } else {
            &a.channel.as_ref().expect("channel").interruptible_by
        };
        let reacts = |reason| policy.as_ref().is_none_or(|v| v.contains(&reason));
        (u.stunned > now && reacts(Interrupt::Stun))
            || (u.silence > now && reacts(Interrupt::Silence))
    }
    pub fn valid(self, rules: &Rules, life: u32, now: u32) -> bool {
        let a = self.inv.read(rules);
        let length = a
            .channel
            .as_ref()
            .map(|c| c.duration_ms)
            .or_else(|| a.charge.as_ref().map(|c| c.max_hold_ms));
        self.inv.owner_life == life
            && self.paid.is_finite()
            && self.paid >= 0.
            && self.start <= now
            && self.until >= now
            && a.recast.map_or(self.shots == RecastClock::default(), |r| {
                self.shots.count <= r.initial_recasts
                    && self.shots.next <= self.until.saturating_add(ms(r.period_ms))
            })
            && length.is_some_and(|n| self.start.checked_add(ms(n)) == Some(self.until))
    }
}
impl World {
    pub(crate) fn recast_channel(
        &mut self,
        i: usize,
        point: Point,
        plan: definitions::Recast,
    ) -> Result<(), Reject> {
        let t = self.tick();
        let state = &mut self.s.heroes[i].runtime;
        let p = state.phase.as_mut().ok_or(Reject::Unavailable)?;
        let mut inv = p.inv;
        let owner = &self.s.units[inv.owner];
        if !owner.alive() || owner.life != inv.owner_life || p.cut(&self.rules, owner, t) {
            return Err(Reject::Disabled);
        }
        inv.pos = owner.pos;
        if !point.valid() || point.distance(inv.pos) < 1e-6 {
            return Err(Reject::InvalidPoint);
        }
        inv.dir = (point - inv.pos).unit();
        inv.point = point;
        if !p.shots.claim(
            p.shots.count.saturating_add(1),
            t,
            plan.initial_recasts,
            ms(plan.period_ms),
            p.window(plan),
        ) {
            return Err(Reject::Cooldown);
        }
        let mut hits = std::mem::take(&mut self.s.magic.immediate);
        self.dispatch_entry(inv, Trigger::OnRecast, &mut hits);
        self.s.magic.immediate = hits;
        Ok(())
    }

    pub(crate) fn dash_allows(&self, i: usize, slot: Slot) -> bool {
        let h = &self.s.heroes[i];
        let Some(dash) = &h.runtime.dash else {
            return true;
        };
        let source = dash.source.read(&self.rules);
        if let Some(BasicEffect::Dash {
            permissions: Some(p),
            ..
        }) = dash
            .source
            .producer
            .and_then(|n| source.effects[n as usize].basic_effects.first())
        {
            return p.allow_spell_casts
                || self
                    .rules
                    .spell(h.champion, slot)
                    .is_some_and(|a| p.allowed_spells.contains(&a.name));
        }
        true
    }

    pub(crate) fn phase(&self, i: usize) -> Option<SpellPhase> {
        let h = &self.s.heroes[i];
        if let Some(c) = h.cast {
            return Some(SpellPhase::CastTime(
                self.rules
                    .spell(h.champion, c.slot)
                    .is_some_and(|a| a.can_move_during_cast),
            ));
        }
        let p = h.runtime.phase?;
        Some(if p.inv.read(&self.rules).charge.is_some() {
            SpellPhase::Charge(p)
        } else {
            SpellPhase::Channel(p)
        })
    }
    /// Movement input may explicitly cancel the phase. An existing walking order may not.
    pub(crate) fn blocked(&self, i: usize, action: Action, command: bool) -> bool {
        let h = &self.s.heroes[i];
        if h.runtime.locked(action, self.tick()) {
            return true;
        }
        match self.phase(i) {
            None => false,
            Some(SpellPhase::CastTime(mobile)) => !(action == Action::Move && mobile),
            Some(SpellPhase::Channel(p)) => {
                let c = p.inv.read(&self.rules).channel.as_ref().unwrap();
                if c.cancel_on.contains(&action) {
                    !command
                } else {
                    c.lockout
                        .as_ref()
                        .is_none_or(|l| l.actions.contains(&action))
                }
            }
            Some(SpellPhase::Charge(p)) => {
                let c = p.inv.read(&self.rules).charge.as_ref().unwrap();
                if c.cancel_on.contains(&action) {
                    !command
                } else {
                    c.lockout
                        .as_ref()
                        .map_or(action == Action::Attack, |l| l.actions.contains(&action))
                }
            }
        }
    }
    pub(crate) fn cancel_for(&mut self, i: usize, action: Action) {
        let Some(p) = self.s.heroes[i].runtime.phase else {
            return;
        };
        let def = p.inv.read(&self.rules);
        if def
            .channel
            .as_ref()
            .is_some_and(|c| c.cancel_on.contains(&action))
        {
            self.finish_channel(i, false, false);
        } else if def
            .charge
            .as_ref()
            .is_some_and(|c| c.cancel_on.contains(&action))
        {
            self.s.heroes[i].runtime.phase = None;
            self.s.effects.clear(
                p.inv.owner,
                &mut self.s.units[p.inv.owner],
                Status::Slow,
                Some(p.inv.owner),
                self.s.tick,
            );
        }
    }
    pub(crate) fn begin_phase(
        &mut self,
        i: usize,
        mut inv: Invocation,
        paid: f64,
        hits: &mut Vec<combat::Impact>,
    ) {
        let def = inv.read(&self.rules);
        let length = def
            .channel
            .as_ref()
            .map(|c| c.duration_ms)
            .or_else(|| def.charge.as_ref().map(|c| c.max_hold_ms))
            .unwrap();
        let t = self.tick();
        let owner = inv.owner;
        let id = inv.key.slot;
        self.s.heroes[i].runtime.phase = Some(ActivePhase {
            inv,
            start: t,
            until: t + ms(length),
            paid,
            shots: RecastClock::default(),
        });
        let u = &mut self.s.units[owner];
        u.swing = None;
        if def.charge.is_some() {
            let slow = def.effect(Trigger::OnChannel);
            self.s.effects.slow(
                owner,
                u,
                owner,
                t,
                slow.stat(inv.key.rank),
                ms(length),
                SlowCurve::Constant,
            );
            #[cfg(test)]
            self.dispatch.entries.push(Trigger::OnChannel);
        } else if def
            .listeners(None, &[Trigger::WhileChanneling])
            .next()
            .is_some()
        {
            u.attacks_at = t;
            self.s.effects.apply(
                owner,
                u,
                owner,
                t,
                Status::Reduction,
                t + ms(def.effect(Trigger::OnChannel).first_pulse_ms()),
                def.modifier(StatChange::InitialReduction, inv.key.rank),
            );
            #[cfg(test)]
            self.dispatch.entries.push(Trigger::OnChannel);
        } else {
            inv.producer = None;
            self.dispatch_entry(inv, Trigger::OnChannel, hits);
        }
        self.emit(EventKind::Channel(id), owner, inv.selected.map(|v| v.0), 0.);
    }
    pub(crate) fn finish_channel(&mut self, i: usize, complete: bool, interrupted: bool) {
        let Some(p) = self.s.heroes[i].runtime.phase.take() else {
            return;
        };
        let inv = p.inv;
        let d = inv.read(&self.rules);
        let t = self.tick();
        if !complete {
            self.s.heroes[i].finish_effect_cooldown(inv, t, &self.rules, self.s.battle.as_ref());
        }
        if let Some(rule) = d.listeners(None, &[Trigger::WhileChanneling]).next() {
            self.s.effects.apply(
                inv.owner,
                &mut self.s.units[inv.owner],
                inv.owner,
                t,
                Status::Reduction,
                t + rule.duration_at(inv.key.rank),
                rule.modifier(StatChange::DamageReduction, inv.key.rank),
            );
        }
        if complete {
            let mut hits = std::mem::take(&mut self.s.magic.immediate);
            self.dispatch_entry(inv, Trigger::OnChannelComplete, &mut hits);
            self.s.magic.immediate = hits;
            self.emit(
                EventKind::ChannelComplete(inv.key.slot),
                inv.owner,
                None,
                0.,
            );
        } else if interrupted {
            #[cfg(test)]
            self.dispatch.entries.push(Trigger::OnInterrupted);
            self.emit(EventKind::Interrupted, inv.owner, None, 0.);
        }
    }
    pub(crate) fn advance_phases(&mut self) {
        let t = self.s.tick;
        for i in 0..SEATS {
            let h = &mut self.s.heroes[i];
            h.runtime
                .locks
                .retain(|l| l.until.is_none_or(|end| end > t));
            let Some(p) = h.runtime.phase else { continue };
            let u = &self.s.units[h.id];
            if u.life != p.inv.owner_life || !u.alive() {
                h.runtime.phase = None;
                continue;
            }
            let d = p.inv.read(&self.rules);
            if d.channel.is_some() {
                if p.cut(&self.rules, u, t) {
                    self.finish_channel(i, false, true)
                } else if t >= p.until
                    && d.listeners(None, &[Trigger::WhileChanneling])
                        .next()
                        .is_none()
                {
                    self.finish_channel(i, true, false)
                }
            }
        }
    }
}

/// A local ordinal is consumed once within a phase. Ending a phase never
/// claims an ordinal. Accepted shots keep their own flight identity.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RecastClock {
    pub count: u8,
    pub next: u32,
}
impl RecastClock {
    pub fn ready(self, t: u32, limit: u8, end: u32) -> bool {
        self.count < limit && self.next <= t && t < end
    }
    pub fn claim(&mut self, ordinal: u8, t: u32, limit: u8, interval: u32, end: u32) -> bool {
        if !self.ready(t, limit, end) || ordinal != self.count + 1 || interval == 0 {
            return false;
        }
        self.count = ordinal;
        self.next = t.saturating_add(interval);
        true
    }
}
