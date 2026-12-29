//! Vault Breaker, charge interruption, hit stacks and target-following dash.
use crate::{
    combat::{AttackTag, Impact},
    mobility::Dash,
    spellbook::*,
    state::CastState,
    *,
};
impl World {
    pub(crate) fn vi_spell(&mut self, i: usize, c: CastState, inv: Invocation) {
        let t = self.s.tick;
        match c.slot {
            Slot::Q => unreachable!("charge begins in SpellSystem"),
            Slot::R => {
                let target = c.target.unwrap();
                let Some(enemy) = self.s.units.get(target).filter(|e| e.alive()) else {
                    return;
                };
                let pos = enemy.pos;
                self.dash_to(inv, pos, inv.stat(&self.rules, "speed"));
                self.s.heroes[i].runtime.dash.as_mut().unwrap().target = Some(target);
                self.s.effects.apply(
                    inv.owner,
                    &mut self.s.units[inv.owner],
                    inv.owner,
                    t,
                    Status::Immune,
                    t + 2,
                    0.,
                );
                sight::grant(
                    &mut self.s.sight_sources,
                    target,
                    &mut self.s.units[target],
                    inv.team,
                    Detection::TrueSight,
                    t + 2,
                );
            }
            _ => {}
        }
    }
    pub(crate) fn release_charge(&mut self, i: usize, point: Point) -> Result<(), Reject> {
        let h = &mut self.s.heroes[i];
        let t = self.s.tick;
        let Some(phase) = h.runtime.phase else {
            return Err(Reject::Unavailable);
        };
        let u = &self.s.units[h.id];
        if u.root > t || phase.cut(&self.rules, u, t) {
            return Err(Reject::Disabled);
        }
        if u.pos.distance(point) < 1e-6 {
            return Err(Reject::InvalidPoint);
        }
        if t >= phase.until {
            return Err(Reject::Cooldown);
        }
        self.launch_charge(i, point);
        Ok(())
    }
    fn launch_charge(&mut self, i: usize, point: Point) {
        let t = self.s.tick;
        let h = &mut self.s.heroes[i];
        let phase = h.runtime.phase.expect("charge");
        let (mut inv, start) = (phase.inv, phase.start);
        let charge = inv.read(&self.rules).charge.as_ref().unwrap();
        let u = &mut self.s.units[h.id];
        let v = |k| inv.stat(&self.rules, k);
        let fraction = (f64::from(elapsed_ms(t - start)) / f64::from(charge.full_ms)).min(1.);
        let range = v("minimum") + (v("range") - v("minimum")) * fraction;
        let speed = v("speed") + fraction * v("speed_up");
        let gain = 1. + fraction * v("mult");
        let end = u.pos.towards(point, range);
        self.s.effects.clear(h.id, u, Status::Slow, Some(h.id), t);
        inv.point = point;
        inv.pos = u.pos;
        inv.dir = (point - u.pos).unit();
        h.runtime.phase = None;
        #[cfg(test)]
        self.dispatch.entries.push(Trigger::OnRelease);
        h.restart_spell(Slot::Q, t, cooldown::remaining(h.ready[0], start));
        self.dash_to(inv, end, speed);
        self.s.heroes[i].runtime.dash.as_mut().unwrap().gain = gain;
        self.emit(EventKind::Release(Slot::Q), inv.owner, None, gain);
    }
    pub(crate) fn vi_clock(&mut self, i: usize, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        let h = &mut self.s.heroes[i];
        let u = &mut self.s.units[h.id];
        if let Some(phase) = h.runtime.phase {
            let (inv, start) = (phase.inv, phase.start);
            let d = inv.read(&self.rules);
            let charge = d.charge.as_ref().expect("validated charge");
            let cut = phase.cut(&self.rules, u, t);
            if let Some((_, outcome)) = charge.decide(cut, t >= phase.until, false) {
                if cut {
                    #[cfg(test)]
                    self.dispatch.entries.push(Trigger::OnInterrupted);
                    self.emit(EventKind::Interrupted, inv.owner, None, 0.);
                }
                if outcome == phases::Outcome::Release {
                    self.launch_charge(i, inv.point);
                } else {
                    let h = &mut self.s.heroes[i];
                    h.mana =
                        (h.mana + inv.read(&self.rules).mana_refund(phase.paid)).min(h.max_mana);
                    let ticks = if cut {
                        at(inv.stat(&self.rules, "interrupt"))
                    } else {
                        cooldown::remaining(h.ready[0], start)
                    };
                    h.restart_spell(Slot::Q, t, ticks);
                    self.s.effects.clear(
                        h.id,
                        &mut self.s.units[h.id],
                        Status::Slow,
                        Some(h.id),
                        t,
                    );
                    h.runtime.phase = None;
                }
            }
        }
        let h = &mut self.s.heroes[i];
        if h.e_next_ms != 0 && h.e_next_ms <= elapsed_ms(t) {
            let d = self.rules.spell(h.champion, Slot::E).unwrap();
            h.e_charges += 1;
            h.e_next_ms = if h.e_charges >= d.stat("charges", 1) as u8 {
                0
            } else {
                h.e_next_ms + millis(d.stat("recharge", h.rank[2]))
            }
        }
        if let Some((inv, target, life, when)) = h.runtime.grab
            && t >= when
        {
            h.runtime.grab = None;
            if self
                .s
                .units
                .get(target)
                .is_some_and(|v| v.alive() && v.life == life)
            {
                let impact = inv.hit(&self.rules, target);
                hits.push(impact)
            }
        }
        if t > 0 && t == h.runtime.expires {
            self.refresh_stats(i)
        }
    }
    pub(crate) fn vi_dash(&mut self, i: usize, dash: &mut Dash, hits: &mut Vec<Impact>) -> bool {
        let inv = dash.source;
        let t = self.s.tick;
        let main = dash.target;
        if let Some(id) = main {
            let Some(v) = self.s.units.get(id).filter(|v| v.alive()) else {
                return true;
            };
            if v.pos.distance(self.s.units[inv.owner].pos)
                > inv.stat(&self.rules, "follow_limit_estimate")
            {
                return true;
            }
            dash.end = v.pos;
            sight::grant(
                &mut self.s.sight_sources,
                id,
                &mut self.s.units[id],
                inv.team,
                Detection::TrueSight,
                t + 2,
            );
            self.s.effects.apply(
                inv.owner,
                &mut self.s.units[inv.owner],
                inv.owner,
                t,
                Status::Immune,
                t + 2,
                0.,
            );
        }
        let a = &self.s.units[inv.owner];
        let begin = a.pos;
        let end = begin.towards(dash.end, dash.speed * DT);
        let dir = (dash.end - begin).unit();
        let radius = if main.is_some() {
            a.radius
        } else {
            inv.stat(&self.rules, "radius")
        };
        let mut contacts = Vec::new();
        for (id, u) in self.s.units.iter() {
            if Some(id) == main || !self.spell_candidate(u, inv.team, Applies::Enemies) {
                continue;
            }
            if let Some(k) = contact(begin - u.previous, end - u.pos, radius + u.radius) {
                contacts.push((k, u.serial, id))
            }
        }
        contacts.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for (k, _, id) in contacts {
            if !dash.contacts.claim(id, self.s.units[id].life) {
                continue;
            }
            let mut h = inv.hit(&self.rules, id);
            h.damage *= dash.gain;
            let u = &self.s.units[id];
            let pos = u.pos;
            if main.is_some() {
                let sign = if (pos - begin).dot(dir.perp()) >= 0. {
                    1.
                } else {
                    -1.
                };
                let away = pos + dir.perp() * (sign * inv.stat(&self.rules, "aside"));
                self.push_unit(inv.owner, id, away, at(inv.stat(&self.rules, "displace")));
                h.stun = inv
                    .read(&self.rules)
                    .effect(Trigger::OnPathHit)
                    .duration_at(inv.key.rank);
                hits.push(h)
            } else {
                let hero = u.kind == Kind::Hero;
                let to = if hero {
                    pos + dir * inv.stat(&self.rules, "offset_estimate")
                } else {
                    end
                };
                self.push_unit(
                    inv.owner,
                    id,
                    to,
                    inv.read(&self.rules)
                        .control_rule(ControlKind::KnockUp)
                        .duration_at(inv.key.rank),
                );
                hits.push(h);
                if hero {
                    self.s.units[inv.owner].pos = begin + (end - begin) * k;
                    return true;
                }
            }
        }
        let a = &mut self.s.units[inv.owner];
        a.pos = end;
        a.ghost = t + 2;
        if let Some(id) = main
            && end.distance(dash.end) <= inv.stat(&self.rules, "distance")
        {
            let until = t + at(inv.stat(&self.rules, "grab"));
            self.s
                .effects
                .apply(inv.owner, a, inv.owner, t, Status::Immune, until, 0.);
            let p = dash.end.towards(begin, a.radius + 60.);
            a.pos = if self.s.battle.is_some() {
                rift().reachable(p, a.path_radius, a.team)
            } else {
                p
            };
            let r = &mut self.s.heroes[i].runtime;
            r.lock = until;
            r.grab = Some((
                inv,
                id,
                self.s.units[id].life,
                t + at(inv.stat(&self.rules, "delay")),
            ));
            let v = &mut self.s.units[id];
            sight::grant(
                &mut self.s.sight_sources,
                id,
                v,
                inv.team,
                Detection::TrueSight,
                until,
            );
            if v.immune_until <= t && (v.magic_until <= t || v.magic_shield <= 0.) {
                self.s.effects.apply(
                    id,
                    v,
                    inv.owner,
                    t,
                    Status::Stun,
                    t + inv
                        .read(&self.rules)
                        .control_rule(ControlKind::KnockUp)
                        .duration_at(inv.key.rank),
                    0.,
                );
                if !v.locked_strike(&self.s.heroes, &self.rules, t) {
                    v.interrupt_basic()
                }
            }
            return true;
        }
        end == dash.end
    }
    pub(crate) fn vi_cone(&self, inv: Invocation, h: &mut Impact, hits: &mut Vec<Impact>) {
        let origin = self.s.units[h.owner].pos;
        let dir = (self.s.units[h.target].pos - origin).unit();
        let range = inv.stat(&self.rules, "radius");
        let angle = inv.stat(&self.rules, "angle_estimate");
        h.skill = Some(inv.key);
        h.cast_life = Some(inv.owner_life);
        h.damage = inv.power(&self.rules);
        for (id, u) in self.s.units.iter() {
            if id == h.target || !self.spell_candidate(u, inv.team, Applies::Enemies) {
                continue;
            }
            if crate::darius::in_cone(origin, dir, u.pos, range, u.radius, angle) {
                let impact = inv.hit(&self.rules, id);
                hits.push(impact)
            }
        }
    }
    pub(crate) fn vi_contact(&mut self, i: usize, h: &Impact, extra: &mut Vec<Impact>) {
        let t = self.s.tick;
        let owner = h.owner;
        let target = h.target;
        let slot = h.skill.map(|s| s.slot);
        let q = slot == Some(Slot::Q);
        let p = self.rules.passive(Champion::Vi);
        let a = &mut self.s.heroes[i];
        if slot.is_some() && a.passive_until <= t {
            a.restart_passive(t, p.cooldown(a.level));
            let u = &mut self.s.units[a.id];
            if u.alive() {
                self.s.effects.apply(
                    a.id,
                    u,
                    a.id,
                    t,
                    Status::Shield,
                    t + p.effect(Trigger::OnSpellHit).duration(),
                    p.primary().amount().eval(Inputs {
                        level: a.level,
                        owner_max_hp: u.max_hp,
                        ..Default::default()
                    }),
                )
            }
        }
        let k = a.rank[1];
        if k == 0 || !q && h.tag != AttackTag::Basic {
            return;
        }
        let w = self.rules.spell(Champion::Vi, Slot::W).unwrap();
        let until = t + w.counter().duration_at(k);
        if !self.s.units[target].alive() || self.s.units[target].kind.structure() {
            return;
        }
        if let Some(j) = self.mark_index(owner, target, MarkKind::Dent) {
            let m = &mut self.s.effects.marks.get_mut(&target).unwrap()[j];
            m.stacks = m.stacks.saturating_add(1);
            m.until = until;
            if m.stacks < w.counter().limit() {
                return;
            }
            self.s.effects.take_mark(target, j);
            let u = &mut self.s.units[target];
            self.s.effects.apply(
                target,
                u,
                owner,
                t,
                Status::Shred,
                t + w.stat_rule(StatChange::ArmorReduction).duration_at(k),
                w.modifier(StatChange::ArmorReduction, k),
            );
            let a = &mut self.s.heroes[i];
            a.refund_passive(p.effect(Trigger::OnMaxStacks).refund_ticks());
            a.runtime.expires = t + w.stat_rule(StatChange::AttackSpeed).duration_at(k);
            let n = w.base_damage(Inputs {
                rank: k,
                bonus_ad: a.bonus_ad,
                max_hp: u.max_hp,
                non_hero: u.kind != Kind::Hero,
                ..Default::default()
            });
            extra.push(Self::proc(h, n, w.primary().damage_school().into()));
            self.refresh_stats(i)
        } else {
            self.s.effects.write_mark(
                Mark {
                    id: 0,
                    start: t,
                    owner,
                    target,
                    life: self.s.units[target].life,
                    kind: MarkKind::Dent,
                    until,
                    stacks: 1,
                    amount: 0.,
                    pulses: None,
                },
                None,
            )
        }
    }
}
