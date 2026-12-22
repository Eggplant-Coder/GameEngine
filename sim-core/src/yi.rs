//! Multi-hit melee and channel rules. The strike plan is part of the snapshot.
use crate::{
    combat::{AttackTag, Impact},
    spellbook::Invocation,
    state::CastState,
    *,
};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Alpha {
    pub inv: Invocation,
    pub start: u32,
    pub primary: EntityId,
    pub life: u32,
    pub marks: Vec<(EntityId, u32)>,
    pub direction: Option<Point>,
}
impl World {
    pub(crate) fn yi_spell(&mut self, i: usize, c: CastState, inv: Invocation) {
        let h = &mut self.s.heroes[i];
        let u = &mut self.s.units[h.id];
        let t = self.s.tick;
        let def = inv.read(&self.rules);
        let v = |n| inv.stat(&self.rules, n);
        match c.slot {
            Slot::Q => {
                let primary = c.target.unwrap();
                let until = t + at(v("bounces") * v("interval"));
                self.s
                    .effects
                    .apply(h.id, u, h.id, t, Status::Untargetable, until, 0.);
                u.ghost = until + 1;
                u.swing = None;
                h.runtime.lock = until + at(v("lock"));
                h.runtime.alpha = Some(Alpha {
                    inv,
                    start: t,
                    primary,
                    life: self.s.units[primary].life,
                    marks: vec![],
                    direction: None,
                });
            }
            Slot::W => {
                u.swing = None;
                u.attacks_at = t;
                self.s.effects.apply(
                    h.id,
                    u,
                    h.id,
                    t,
                    Status::Reduction,
                    t + ms(def.effect(Trigger::OnChannel).first_pulse_ms),
                    def.modifier(StatChange::InitialReduction, c.rank),
                );
                h.runtime.meditation = Some((inv, t));
            }
            Slot::E => h.runtime.wuju = t + def.effect(Trigger::OnHit).duration_at(c.rank),
            Slot::R => {
                let until = t + def.effect(Trigger::OnRelease).duration_at(c.rank);
                h.runtime.ultimate = until;
                self.s.effects.apply(
                    h.id,
                    u,
                    h.id,
                    t,
                    Status::Haste,
                    until,
                    def.modifier(StatChange::MoveSpeed, c.rank),
                );
                self.s.effects.clear(h.id, u, Status::Slow, None, t);
                u.ghost = u.ghost.max(until);
                self.s
                    .effects
                    .apply(h.id, u, h.id, t, Status::SlowImmune, until, 0.);
                self.refresh_stats(i);
            }
        }
    }
    pub(crate) fn end_meditation(&mut self, i: usize) {
        let h = &mut self.s.heroes[i];
        if let Some((inv, _)) = h.runtime.meditation.take() {
            let u = &mut self.s.units[h.id];
            self.s.effects.apply(
                h.id,
                u,
                h.id,
                self.s.tick,
                Status::Reduction,
                self.s.tick
                    + inv
                        .read(&self.rules)
                        .effect(Trigger::WhileChanneling)
                        .duration_at(inv.key.rank),
                inv.read(&self.rules)
                    .modifier(StatChange::DamageReduction, inv.key.rank),
            );
        }
    }
    pub(crate) fn yi_clock(&mut self, i: usize, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        let h = &mut self.s.heroes[i];
        let r = &mut h.runtime;
        let u = &mut self.s.units[h.id];
        if !u.alive() {
            return;
        }
        if t >= r.expires {
            r.stacks = 0
        }
        if let Some((inv, start)) = r.meditation {
            let elapsed = t - start;
            let spell = inv.read(&self.rules);
            let channel = spell.effect(Trigger::OnChannel);
            let protection = spell.effect(Trigger::WhileChanneling);
            let v = |n| inv.stat(&self.rules, n);
            let cost = h.max_mana * v("mana_pct") * DT;
            if u.stunned > t || u.silence > t || h.mana < cost {
                self.end_meditation(i)
            } else {
                if elapsed < channel.duration_at(inv.key.rank) {
                    h.mana -= cost
                }
                if r.wuju > t {
                    r.wuju += 1
                }
                if r.ultimate > t {
                    r.ultimate += 1;
                    u.ghost = u.ghost.max(r.ultimate);
                    self.s.effects.extend_self(
                        h.id,
                        u,
                        r.ultimate,
                        &[Status::Haste, Status::SlowImmune],
                        t,
                    );
                }
                if due_from(elapsed, channel.first_pulse_ms, channel.interval_ms) {
                    u.hp = (u.hp
                        + u.healing(t)
                            * channel.amount().eval(Inputs {
                                missing_fraction: 1. - u.hp / u.max_hp,
                                ..inv.inputs()
                            }))
                    .min(u.max_hp);
                    if due(elapsed, 1000) {
                        let p = self.rules.passive(h.champion);
                        r.stacks = r.stacks.saturating_add(1).min(p.counter().limit());
                        r.expires = t + p.counter().duration()
                    }
                }
                let reduction = if elapsed < ms(channel.first_pulse_ms) {
                    protection.modifier(StatChange::InitialReduction, inv.key.rank)
                } else {
                    protection.modifier(StatChange::DamageReduction, inv.key.rank)
                };
                self.s.effects.apply(
                    h.id,
                    u,
                    h.id,
                    t,
                    Status::Reduction,
                    t + protection.duration_at(inv.key.rank),
                    reduction,
                );
                if elapsed >= channel.duration_at(inv.key.rank) {
                    self.end_meditation(i)
                }
            }
        }
        if self.s.heroes[i].runtime.ultimate == t && t != 0 {
            self.refresh_stats(i)
        }
        let h = &self.s.heroes[i];
        let r = &h.runtime;
        if let Some((id, life, when)) = r.echo
            && when <= t
        {
            let p = self.rules.passive(h.champion);
            let u = &self.s.units[h.id];
            let fallback = || {
                self.s
                    .units
                    .iter()
                    .filter_map(|(id, v)| {
                        if v.team == u.team
                            || !v.alive()
                            || !self.visible(u.team, v)
                            || v.kind == Kind::Ward
                        {
                            return None;
                        }
                        let d = v.pos.distance(u.pos);
                        (d <= p.stat("radius", 1)).then_some((d, v.serial, id))
                    })
                    .min_by(|a, b| a.partial_cmp(b).unwrap())
                    .map(|v| v.2)
            };
            if let Some(foe) = self
                .s
                .units
                .get(id)
                .filter(|v| v.life == life && v.alive() && v.untargetable <= t)
                .map(|_| id)
                .or_else(fallback)
            {
                let mut hit = Impact::basic(
                    h.id,
                    foe,
                    p.base_damage(Inputs {
                        ad: u.ad,
                        ..Default::default()
                    }),
                );
                hit.tag = AttackTag::Echo;
                hits.push(hit);
            }
            self.s.heroes[i].runtime.echo = None;
        }
        if let Some(a) = self.s.heroes[i].runtime.alpha.take() {
            self.alpha_bounce(i, a, hits)
        }
    }
    fn alpha_bounce(&mut self, i: usize, mut a: Alpha, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        let inv = a.inv;
        let v = |n| inv.stat(&self.rules, n);
        if t - a.start < at(v("interval") * (a.marks.len() + 1) as f64) {
            self.s.heroes[i].runtime.alpha = Some(a);
            return;
        }
        let primary = self
            .s
            .units
            .get(a.primary)
            .filter(|p| p.life == a.life && p.alive());
        let start = a
            .marks
            .last()
            .and_then(|&(id, _)| self.s.units.get(id))
            .map_or(inv.pos, |u| u.pos);
        let next = if a.marks.is_empty() {
            primary.map(|_| a.primary)
        } else {
            self.s
                .units
                .iter()
                .filter_map(|(id, u)| {
                    if !self.spell_candidate(u, inv.team, Applies::Enemies)
                        || !self.visible(inv.team, u)
                    {
                        return None;
                    }
                    let d = u.pos.distance(start);
                    if d > v("radius") + u.radius {
                        return None;
                    }
                    let n = a.marks.iter().filter(|(k, _)| *k == id).count();
                    Some((n, d, u.serial, id))
                })
                .min_by(|a, b| a.partial_cmp(b).unwrap())
                .map(|e| e.3)
        };
        let mut hit = |id: EntityId, repeat: bool| {
            let mut h = inv.hit_with(
                &self.rules,
                id,
                Inputs {
                    monster: self.s.units[id].monster.is_some(),
                    ..inv.inputs()
                },
            );
            let hero = &mut self.s.heroes[i];
            if hero.gear.roll(&mut self.s.rng) {
                h.damage *= 1.
                    + v("crit_scale")
                        * (self.rules.general.crit_damage - 1. + hero.gear.crit_bonus);
            }
            h.damage =
                (h.damage + v("on_hit") * hero.on_hit) * if repeat { v("repeat") } else { 1. };
            if repeat {
                h.tag = AttackTag::Repeat
            }
            h
        };
        if let Some(target) = next {
            if a.marks.iter().any(|&(id, _)| id == target) {
                hits.push(hit(target, true))
            }
            a.marks.push((target, self.s.units[target].life));
            if a.marks.len() < v("bounces") as usize {
                self.s.heroes[i].runtime.alpha = Some(a);
                return;
            }
        }
        for (idx, &(id, life)) in a.marks.iter().enumerate() {
            if !a.marks[..idx].iter().any(|&(m, _)| m == id)
                && self
                    .s
                    .units
                    .get(id)
                    .is_some_and(|p| p.alive() && p.life == life)
            {
                hits.push(hit(id, false))
            }
        }
        let end = primary.map_or(inv.pos, |v2| {
            let dir = a.direction.unwrap_or((inv.pos - v2.pos).unit());
            v2.pos + dir * v("offset")
        });
        let u = &mut self.s.units[inv.owner];
        u.pos = if self.s.battle.is_some() {
            rift().reachable(end, u.path_radius, u.team)
        } else {
            end
        };
        u.previous = u.pos;
        self.s
            .effects
            .clear(inv.owner, u, Status::Untargetable, Some(inv.owner), t);
        u.path = Default::default();
        self.rebuild_index();
    }
    pub(crate) fn yi_contact(&mut self, i: usize, h: &Impact, extra: &mut Vec<Impact>) {
        let hero = &mut self.s.heroes[i];
        let t = self.s.tick;
        let r = &mut hero.runtime;
        let p = self.rules.passive(hero.champion);
        let alpha = h.skill.is_some_and(|k| k.slot == Slot::Q);
        if !alpha && !matches!(h.tag, AttackTag::Basic | AttackTag::Echo) {
            return;
        }
        let q = self.rules.spell(hero.champion, Slot::Q).unwrap();
        if !alpha {
            if r.stacks >= p.counter().limit() && h.tag == AttackTag::Basic {
                r.stacks = 0;
                r.echo = Some((
                    h.target,
                    self.s.units[h.target].life,
                    t + at(p.stat("delay_estimate", 1)),
                ));
            } else {
                r.stacks = r.stacks.saturating_add(1).min(p.counter().limit())
            }
            r.expires = t + p.counter().duration();
            hero.ready[0] =
                hero.ready[0].saturating_sub(q.effect(Trigger::OnBasicAttack).refund_ticks())
        } else {
            let u = &mut self.s.units[hero.id];
            if r.ultimate > t {
                r.ultimate = r.ultimate.max(
                    t + self
                        .rules
                        .spell(hero.champion, Slot::R)
                        .unwrap()
                        .effect(Trigger::OnRelease)
                        .duration_at(hero.rank[3]),
                );
                self.s.effects.extend_self(
                    hero.id,
                    u,
                    r.ultimate,
                    &[Status::Haste, Status::SlowImmune],
                    t,
                );
                u.ghost = u.ghost.max(r.ultimate)
            }
            if r.wuju > t {
                r.wuju = t + self
                    .rules
                    .spell(hero.champion, Slot::E)
                    .unwrap()
                    .effect(Trigger::OnHit)
                    .duration_at(hero.rank[2])
            }
        }
        if r.wuju > t && !self.s.units[h.target].kind.structure() {
            let e = self.rules.spell(hero.champion, Slot::E).unwrap();
            let rank = hero.rank[2];
            let power = e.base_damage(Inputs {
                rank,
                bonus_ad: hero.bonus_ad,
                ..Default::default()
            });
            let ratio = if alpha {
                q.stat("on_hit", 1)
                    * if h.tag == AttackTag::Repeat {
                        q.stat("repeat", 1)
                    } else {
                        1.
                    }
            } else {
                1.
            };
            extra.push(Self::proc(
                h,
                power * ratio,
                e.primary().damage_school().into(),
            ));
        }
    }
    pub(crate) fn yi_takedown(&mut self, i: usize) {
        let h = &mut self.s.heroes[i];
        let t = self.s.tick;
        if h.champion != Champion::MasterYi || h.rank[3] == 0 {
            return;
        }
        let r = self.rules.spell(h.champion, Slot::R).unwrap();
        for cd in &mut h.ready[..3] {
            if *cd > t {
                // Subtract the whole ticks refunded. 100 * (1 - 0.7) can exceed 30.
                let refund = ((*cd - t) as f64 * r.effect(Trigger::OnTakedown).refund_fraction()
                    + 1e-10)
                    .floor() as u32;
                *cd -= refund;
            }
        }
        if h.runtime.ultimate > t {
            h.runtime.ultimate += r.effect(Trigger::OnTakedown).extension();
            let u = &mut self.s.units[h.id];
            self.s.effects.extend_self(
                h.id,
                u,
                h.runtime.ultimate,
                &[Status::Haste, Status::SlowImmune],
                t,
            );
            u.ghost = u.ghost.max(h.runtime.ultimate);
        }
    }
}
