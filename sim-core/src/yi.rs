//! Multi-hit melee and channel rules. The strike plan is part of the snapshot.
use crate::{
    combat::{AttackTag, DamageType, Impact},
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
                    t + at(v("period")),
                    v("first"),
                );
                h.runtime.meditation = Some((inv, t));
            }
            Slot::E => h.runtime.wuju = t + at(v("duration")),
            Slot::R => {
                let until = t + at(v("duration"));
                h.runtime.ultimate = until;
                self.s
                    .effects
                    .apply(h.id, u, h.id, t, Status::Haste, until, v("haste"));
                self.s.effects.clear(h.id, u, Status::Slow, None);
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
                self.s.tick + at(inv.stat(&self.rules, "linger")),
                inv.stat(&self.rules, "reduction"),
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
            let v = |n| inv.stat(&self.rules, n);
            let cost = h.max_mana * v("mana_pct") * DT;
            if u.stunned > t || u.silence > t || h.mana < cost {
                self.end_meditation(i)
            } else {
                if elapsed < at(v("duration")) {
                    h.mana -= cost
                }
                if r.wuju > t {
                    r.wuju += 1
                }
                if r.ultimate > t {
                    r.ultimate += 1;
                    u.haste_until += 1;
                    u.ghost += 1;
                    u.slow_immune += 1
                }
                if elapsed > 0 && elapsed.is_multiple_of(at(v("period"))) {
                    u.hp = (u.hp
                        + u.healing(t) * (v("heal") + v("ap") * inv.ap) * (2. - u.hp / u.max_hp))
                        .min(u.max_hp);
                    if elapsed.is_multiple_of(HZ) {
                        let p = self.rules.passive(h.champion);
                        r.stacks = (r.stacks + 1).min(p.stat("stacks", 1) as u8);
                        r.expires = t + at(p.stat("duration", 1))
                    }
                }
                let reduction = if elapsed < at(v("period")) {
                    v("first")
                } else {
                    v("reduction")
                };
                self.s.effects.apply(
                    h.id,
                    u,
                    h.id,
                    t,
                    Status::Reduction,
                    t + at(v("linger")),
                    reduction,
                );
                if elapsed >= at(v("duration")) {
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
                let mut hit = Impact::basic(h.id, foe, u.ad * p.stat("ad", 1));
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
        let hit = |id: EntityId, repeat: bool| {
            let mut h = inv.hit(&self.rules, id);
            h.damage_type = DamageType::Physical;
            if self.s.units[id].monster.is_some() {
                h.damage += v("monster")
            }
            h.damage = (h.damage + v("on_hit") * self.s.heroes[i].on_hit)
                * if repeat { v("repeat") } else { 1. };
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
            .clear(inv.owner, u, Status::Untargetable, Some(inv.owner));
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
            if r.stacks >= p.stat("stacks", 1) as u8 && h.tag == AttackTag::Basic {
                r.stacks = 0;
                r.echo = Some((
                    h.target,
                    self.s.units[h.target].life,
                    t + at(p.stat("delay_estimate", 1)),
                ));
            } else {
                r.stacks = (r.stacks + 1).min(3)
            }
            r.expires = t + at(p.stat("duration", 1));
            hero.ready[0] = hero.ready[0].saturating_sub(at(q.stat("refund", 1)))
        } else {
            let u = &mut self.s.units[hero.id];
            if r.ultimate > t {
                r.ultimate = t + at(self
                    .rules
                    .spell(hero.champion, Slot::R)
                    .unwrap()
                    .stat("duration", 1));
                u.slow_immune = r.ultimate;
                u.haste_until = r.ultimate;
                u.ghost = r.ultimate
            }
            if r.wuju > t {
                r.wuju = t + at(self
                    .rules
                    .spell(hero.champion, Slot::E)
                    .unwrap()
                    .stat("duration", 1))
            }
        }
        if r.wuju > t && !self.s.units[h.target].kind.structure() {
            let e = self.rules.spell(hero.champion, Slot::E).unwrap();
            let rank = hero.rank[2];
            let power = e.stat("base", rank) + hero.bonus_ad * e.stat("bad", rank);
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
            extra.push(Self::proc(h, power * ratio, DamageType::True));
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
                *cd = t + ((*cd - t) as f64 * (1. - r.stat("refund", 1))).ceil() as u32;
            }
        }
        if h.runtime.ultimate > t {
            h.runtime.ultimate += at(r.stat("extend", 1));
            let u = &mut self.s.units[h.id];
            u.haste_until = h.runtime.ultimate;
            u.slow_immune = h.runtime.ultimate;
            u.ghost = h.runtime.ultimate;
        }
    }
}
