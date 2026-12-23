use crate::{
    combat::{AttackTag, Impact},
    spellbook::*,
    state::{CastState, Zone, ZoneKind},
    *,
};

pub(crate) fn in_cone(
    origin: Point,
    dir: Point,
    other: Point,
    range: f64,
    radius: f64,
    degrees: f64,
) -> bool {
    let delta = other - origin;
    let dist = delta.len();
    if dist > range + radius {
        return false;
    }
    let half = 0.5 * degrees.to_radians();
    let projected = delta.dot(dir);
    projected >= -radius
        && delta.dot(dir.perp()).abs() * half.cos() <= projected * half.sin() + radius
}
impl World {
    pub(crate) fn darius_spell(
        &mut self,
        i: usize,
        c: CastState,
        inv: Invocation,
        hits: &mut Vec<Impact>,
    ) {
        let t = self.s.tick;
        match c.slot {
            Slot::Q => {
                self.s.heroes[i].runtime.pending =
                    Some((inv, t + at(inv.stat(&self.rules, "delay"))));
                let u = &mut self.s.units[inv.owner];
                u.ghost = t + inv
                    .read(&self.rules)
                    .effect(Trigger::OnRelease)
                    .duration_at(c.rank);
                u.swing = None;
            }
            Slot::E => {
                let v = |n| inv.stat(&self.rules, n);
                let p = inv.pos;
                let dir = inv.dir;
                self.s.zones.push(Zone {
                    area_cast: None,
                    kind: ZoneKind::Sight,
                    center: p + dir * (v("radius") * 0.5),
                    radius: inv.read(&self.rules).effect(Trigger::OnRelease).radius(),
                    owner: inv.owner,
                    until: t + inv
                        .read(&self.rules)
                        .effect(Trigger::OnRelease)
                        .duration_at(c.rank),
                });
                let mut targets = Vec::new();
                for (id, u) in self.s.units.iter() {
                    if self.spell_candidate(u, inv.team, Applies::Enemies)
                        && in_cone(p, dir, u.pos, v("radius"), u.radius, v("angle"))
                    {
                        targets.push((id, p + (u.pos - p).unit() * v("rebound")))
                    }
                }
                let delay = at(v("pull_estimate"));
                let pull = inv.read(&self.rules).effect(Trigger::OnPull);
                let slow = pull.stat(c.rank);
                let duration = pull.duration_at(c.rank);
                self.s.heroes[i].runtime.lock = t + at(v("lock"));
                targets.sort_unstable_by_key(|(id, _)| *id);
                for (id, end) in targets {
                    if self.push_unit(inv.owner, id, end, delay) {
                        self.s.effects.slow(
                            id,
                            &mut self.s.units[id],
                            inv.owner,
                            t,
                            slow,
                            duration + delay,
                            SlowCurve::Constant,
                        )
                    }
                }
            }
            Slot::R => {
                let target = c.target.unwrap();
                let Some(v) = self
                    .s
                    .units
                    .get(target)
                    .filter(|v| v.alive() && v.untargetable <= t)
                else {
                    return;
                };
                let center = v.pos;
                let target_radius = v.radius;
                let n = self
                    .mark_index(inv.owner, target, MarkKind::Bleed)
                    .map_or(0, |j| self.s.effects.marks_on(target)[j].stacks);
                let mut hit = inv.hit(&self.rules, target);
                hit.damage *= 1. + inv.stat(&self.rules, "per_stack") * n as f64;
                hits.push(hit);
                let h = &mut self.s.heroes[i];
                h.runtime.execution = Some((target, t + at(inv.stat(&self.rules, "threshold"))));
                h.runtime.lock = t + at(inv.stat(&self.rules, "lock"));
                let u = &mut self.s.units[inv.owner];
                let p = center.towards(
                    u.pos,
                    (u.radius + target_radius).min(u.pos.distance(center)),
                );
                if self.s.battle.is_none() || rift().clear(u.pos, p, u.path_radius, u.team) {
                    u.pos = p;
                    u.path = Default::default()
                }
            }
            _ => {}
        }
    }
    pub(crate) fn decimate(&mut self, inv: Invocation, hits: &mut Vec<Impact>) {
        let v = |k| inv.stat(&self.rules, k);
        let p = self.s.units[inv.owner].pos;
        let mut targets = 0u8;
        for (id, u) in self.s.units.iter() {
            if !self.spell_candidate(u, inv.team, Applies::Enemies) {
                continue;
            }
            let dist = u.pos.distance(p);
            if dist > v("radius") + u.radius {
                continue;
            }
            let mut h = inv.hit(&self.rules, id);
            if dist <= v("inner") {
                h.damage *= v("handle");
                h.tag = AttackTag::Handle
            } else if u.kind == Kind::Hero
                || u.monster.is_some_and(|k| {
                    !matches!(
                        k,
                        MonsterKind::Chick
                            | MonsterKind::Pup
                            | MonsterKind::MiniKrug
                            | MonsterKind::Krug
                    )
                })
            {
                targets += 1
            }
            hits.push(h)
        }
        let u = &mut self.s.units[inv.owner];
        let heal = inv.read(&self.rules).effect(Trigger::OnOuterHit);
        let amount = heal.amount().eval(Inputs {
            rank: inv.key.rank,
            missing_hp: u.max_hp - u.hp,
            ..Default::default()
        });
        u.hp += u.healing(self.s.tick) * amount * f64::from(targets.min(heal.threshold()));
    }
    fn might(&mut self, i: usize) {
        let h = &mut self.s.heroes[i];
        let d = self.rules.passive(Champion::Darius);
        h.runtime.expires = self.s.tick + d.effect(Trigger::OnFullBleedOrExecution).duration();
        self.refresh_stats(i);
    }
    pub(crate) fn darius_contact(&mut self, i: usize, h: &Impact, lethal: bool) {
        let t = self.s.tick;
        let owner = h.owner;
        let target = h.target;
        let slot = h.skill.map(|k| k.slot);
        if slot == Some(Slot::W) && lethal {
            let actor = &mut self.s.heroes[i];
            let d = self.rules.spell(actor.champion, Slot::W).unwrap();
            actor.mana = (actor.mana + d.mana_refund(d.mana(actor.rank[1]))).min(actor.max_mana);
            actor.ready[1] = actor.ready[1].saturating_sub(
                (d.cooldown(actor.rank[1]) as f64 * d.effect(Trigger::OnKill).refund_fraction())
                    .round() as u32,
            );
        }
        if !self.s.units[target].alive()
            || h.tag == AttackTag::Handle
            || h.tag != AttackTag::Basic && !matches!(slot, Some(Slot::Q | Slot::R))
        {
            return;
        }
        let p = self.rules.passive(Champion::Darius);
        let bleed = p.effect(Trigger::OnBleedHit);
        let max = bleed.limit();
        let idx = self.mark_index(owner, target, MarkKind::Bleed);
        let count = if self.s.heroes[i].runtime.expires > t {
            max
        } else {
            idx.map_or(1, |idx| {
                self.s.effects.marks_on(target)[idx]
                    .stacks
                    .saturating_add(1)
                    .min(max)
            })
        };
        let v = &self.s.units[target];
        if v.kind.structure() {
            return;
        }
        let life = v.life;
        let monster = v.kind == Kind::Monster;
        let max_hp = v.max_hp;
        let missing_fraction = 1. - v.hp / max_hp;
        if count == max && v.kind == Kind::Hero {
            self.might(i)
        }
        let actor = &self.s.heroes[i];
        // Snapshot after any Might activation. An existing bleed keeps its phase.
        let def = self
            .rules
            .passive(Champion::Darius)
            .effect(Trigger::OnBleedHit);
        let power = def.damage(Inputs {
            level: actor.level,
            ad: self.s.units[owner].ad,
            ap: actor.ap,
            max_hp,
            missing_fraction,
            bonus_ad: actor.bonus_ad,
            stacks: count,
            monster,
            ..Default::default()
        });
        let mut pulses = idx
            .and_then(|j| self.s.effects.marks_on(target)[j].pulses)
            .unwrap_or_else(|| {
                PulseSchedule::from_ms(t, def.first_pulse_ms, def.interval_ms, def.duration_ms)
            });
        pulses.refresh_ms(t, def.duration_ms);
        let mark = Mark {
            id: 0,
            start: t,
            kind: MarkKind::Bleed,
            owner,
            target,
            life,
            until: pulses.end(),
            stacks: count,
            amount: power,
            pulses: Some(pulses),
        };
        self.s.effects.write_mark(mark, idx);
    }
    pub(crate) fn blood_ticks(&mut self, hits: &mut Vec<Impact>) {
        if self.s.effects.marks.is_empty() {
            return;
        }
        let t = self.s.tick;
        for m in self.s.effects.marks.values_mut().flatten() {
            if m.kind != MarkKind::Bleed {
                continue;
            }
            let Some(due) = m.pulses.as_mut().and_then(|schedule| schedule.pop(t)) else {
                continue;
            };
            if let Some(u) = self.s.units.get(m.target)
                && u.life == m.life
                && u.alive()
            {
                let mut hit = Impact::spell(
                    m.owner,
                    m.target,
                    m.amount,
                    self.rules
                        .passive(Champion::Darius)
                        .primary()
                        .damage_school()
                        .into(),
                );
                hit.tag = AttackTag::Periodic;
                hit.window = Some(hit_history::Window::Pulse { id: m.id, due });
                hits.push(hit);
            }
        }
    }
    pub(crate) fn on_execution(&mut self, victim: EntityId) {
        let t = self.s.tick;
        for i in 0..SEATS {
            let a = &mut self.s.heroes[i];
            if let Some((id, until)) = a.runtime.execution
                && id == victim
                && t <= until
            {
                a.runtime.execution = None;
                let r = self.rules.spell(a.champion, Slot::R).unwrap();
                let rank = a.rank[3];
                if rank == 3 {
                    a.ready[3] = t
                } else {
                    a.runtime.recast_ready = t;
                    a.runtime.recasts = 1;
                    a.runtime.recast_until = t + at(r.stat("window", rank))
                }
                let center = self.s.units[victim].pos;
                let team = Team::of(i as u8);
                let mut victims: Vec<_> = self
                    .s
                    .units
                    .iter()
                    .filter_map(|(id, u)| {
                        ((u.kind.minion() || u.kind == Kind::Monster)
                            && u.team != team
                            && u.alive()
                            && u.pos.distance(center) <= r.stat("fear_radius_estimate", 1)
                            && !u.monster.is_some_and(|k| k.epic()))
                        .then_some(id)
                    })
                    .collect();
                victims.sort_unstable();
                for key in victims {
                    let u = &mut self.s.units[key];
                    let end = t + r.effect(Trigger::OnExecution).duration_at(rank);
                    self.s.effects.fear(key, u, a.id, t, end, center);
                    u.swing = None;
                    self.s.effects.slow(
                        key,
                        u,
                        a.id,
                        t,
                        r.modifier(StatChange::Slow, rank),
                        end - t,
                        SlowCurve::Constant,
                    );
                }
                self.might(i)
            }
        }
    }
}
