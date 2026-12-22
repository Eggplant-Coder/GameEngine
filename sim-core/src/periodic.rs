//! Periodic damage is per source, target generation, life and effect. Refreshing
//! a timer preserves its next pulse. Delayed damage cannot re-trigger itself.
use crate::{combat::*, resolution::Applied, *};
use serde::{Deserialize, Serialize};

pub(crate) enum PulsePass {
    BeforeHits,
    AfterHits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Effect {
    Red,
    Void,
    Elder,
    Execute,
    Echo(School),
    Scorch(School),
    Torment(School),
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Periodic {
    pub id: u64,
    pub start: u32,
    effect: Effect,
    owner: EntityId,
    target: EntityId,
    life: u32,
    damage: f64,
    pub schedule: PulseSchedule,
}
impl Periodic {
    pub fn valid(&self) -> bool {
        self.damage.is_finite() && self.damage >= 0. && self.schedule.valid()
    }
}
impl World {
    pub(crate) fn pulse(
        &mut self,
        source: EntityId,
        target: EntityId,
        effect: Effect,
        damage: f64,
        times: [f64; 3],
    ) {
        self.pulse_ms(source, target, effect, damage, times.map(millis))
    }
    pub(crate) fn pulse_ms(
        &mut self,
        source: EntityId,
        target: EntityId,
        effect: Effect,
        damage: f64,
        times: [u32; 3],
    ) {
        let t = self.s.tick;
        let life = self.s.units[target].life;
        let [first, spacing, duration] = times;
        if let Some(v) = self.s.effects.periodic.iter_mut().find(|v| {
            v.owner == source && v.target == target && v.life == life && v.effect == effect
        }) {
            v.schedule.refresh_ms(t, duration);
            v.damage = damage;
            return;
        }
        let id = self.s.effects.allocate();
        self.s.effects.periodic.push(Periodic {
            id,
            start: t,
            effect,
            owner: source,
            target,
            life,
            damage,
            schedule: PulseSchedule::from_ms(t, first, spacing, duration),
        });
    }
    pub(crate) fn pulses(&mut self, hits: &mut Vec<Impact>, pass: PulsePass) {
        let t = self.s.tick;
        let units = &self.s.units;
        self.s.effects.periodic.retain_mut(|p| {
            let Some(v) = units
                .get(p.target)
                .filter(|v| v.life == p.life && v.alive())
            else {
                return false;
            };
            if units.get(p.owner).is_none() || t > p.schedule.end() {
                return false;
            }
            if let Some(due) = p.schedule.pop(t) {
                let mut hit = Impact::spell(
                    p.owner,
                    p.target,
                    if p.effect == Effect::Execute {
                        v.max_hp + v.shield + v.stone + v.overheal + 1.
                    } else {
                        p.damage
                    },
                    DamageType::True,
                );
                if let Effect::Echo(school) | Effect::Scorch(school) | Effect::Torment(school) =
                    p.effect
                {
                    hit.damage_type = school.into();
                }
                hit.tag = AttackTag::Periodic;
                hit.window = Some(hit_history::Window::Pulse { id: p.id, due });
                hits.push(hit);
                if !p.schedule.repeating() {
                    return false;
                }
            }
            // A hit in this same tick may extend the window. Keep its phase
            // even after consuming the last pulse, until all primary hits land.
            t < p.schedule.end() || matches!(pass, PulsePass::BeforeHits)
        });
    }
    pub(crate) fn objective_hits(&mut self, e: &Applied, h: &Impact) {
        if self.s.battle.is_none()
            || matches!(h.tag, AttackTag::Periodic | AttackTag::Summoner)
            || e.blocked
            || e.parent.is_some()
        {
            return;
        }
        let Some(owner) = e.credited else { return };
        let Some(i) = self
            .s
            .units
            .get(owner)
            .and_then(|u| u.seat)
            .map(usize::from)
        else {
            return;
        };
        let team = Team::of(i as u8);
        let target = e.target;
        let u = &self.s.units[target];
        let t = self.s.tick;
        if u.team == team || !u.alive() || u.kind == Kind::Ward {
            return;
        }
        let ranged = self.s.units[owner].missile > 0.;
        if u.kind.structure() {
            let stacks = self.s.battle.as_ref().unwrap().jungle.grubs[team.side()].min(3);
            if stacks == 0 || e.loss == 0. {
                return;
            }
            let cfg = &self.rules.objectives;
            let damage = cfg.void_damage[stacks as usize - 1] * if ranged { 0.5 } else { 1. };
            let pulse = [cfg.void_tick, cfg.void_tick, cfg.void_duration];
            if stacks == 3 && self.s.heroes[i].buffs.mite_ready <= t && h.owner == owner {
                self.s.heroes[i].buffs.mite_ready = t + at(cfg.mite_cd);
                self.spawn_mite(owner, target);
            }
            self.pulse(owner, target, Effect::Void, damage, pulse);
            return;
        }
        if h.owner != owner {
            return;
        }
        let hero = &self.s.heroes[i];
        let red = hero.buffs.red > t && h.tag == AttackTag::Basic;
        let elder = hero.buffs.elder > t;
        let idx = hero.level as usize - 1;
        let execute = elder
            && u.kind == Kind::Hero
            && u.hp < u.max_hp * self.rules.objectives.elder_execute
            && u.elder_lock <= t;
        if red {
            let slow = self.rules.jungle.red_slow[idx] * if ranged { 0.5 } else { 1. };
            let u = &mut self.s.units[target];
            if u.monster.is_none_or(|k| !k.epic()) && (u.slow_until <= t || u.slow <= slow) {
                self.s.effects.apply(
                    target,
                    u,
                    owner,
                    t,
                    Status::Slow,
                    t + at(self.rules.objectives.red_slow_time),
                    slow,
                )
            }
            self.pulse(
                owner,
                target,
                Effect::Red,
                self.rules.jungle.red_burn[idx],
                [0., 1., self.rules.objectives.red_duration],
            );
        }
        if elder {
            let idx = (elapsed_ms(t) / 60_000).saturating_sub(25).min(20) / 2;
            self.pulse(
                owner,
                target,
                Effect::Elder,
                self.rules.objectives.elder_damage[idx as usize],
                [0.25, 1., 2.25],
            );
            if execute {
                self.s.units[target].elder_lock = t + at(self.rules.objectives.elder_lock);
                let delay = self.rules.objectives.elder_delay;
                self.pulse(owner, target, Effect::Execute, 0., [delay, 0., delay]);
            }
        }
    }
}
