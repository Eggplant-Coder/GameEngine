//! Delayed attached effects share the world's mark storage. A live target's
//! identity includes its current life; expiry and a final stack compete for
//! the same record. Secondary damage cannot count as a new contact.
use crate::{
    combat::{AttackTag, Impact},
    parameters::Movement,
    resolution::Applied,
    spellbook::{Mark, MarkKind},
    *,
};

impl World {
    pub(crate) fn resolve_attached(&mut self, h: &Impact, entry: &Applied, hits: &mut Vec<Impact>) {
        let t = self.tick();
        let target = h.target;
        let Some(owner) = self.s.units.get(h.owner) else {
            return;
        };
        let Some(seat) = owner.seat else { return };
        let v = &self.s.units[target];
        let hero = &self.s.heroes[seat as usize];
        if h.projectile
            && let Some(key) = h.skill
        {
            let def = self.rules.spell(key.champion, key.slot).unwrap();
            let contacts = def.listeners(h.producer, &[Trigger::OnProjectileHit]);
            for d in contacts {
                if let Some(BasicEffect::Mark { end, .. }) = d.basic_effects.first()
                    && let Some(cast) = h.cast
                    && v.alive()
                {
                    let id = def.rule_id(d);
                    let linked = def.index.as_ref().unwrap().rules[id as usize]
                        .sight
                        .is_some();
                    if linked && end.is_none() {
                        let life = h.cast_life.unwrap_or(owner.life);
                        let index=self.s.effects.marks_on(target).iter().position(|m|m.owner==h.owner &&
                            matches!(m.kind,MarkKind::Revealing{key:k,..} if k.slot==key.slot));
                        self.s.effects.write_mark(
                            Mark {
                                id: 0,
                                owner: h.owner,
                                target,
                                life: v.life,
                                start: t,
                                until: t + d.duration_at(key.rank),
                                amount: 0.,
                                stacks: 1,
                                pulses: None,
                                kind: MarkKind::Revealing {
                                    key,
                                    cast,
                                    caster_life: life,
                                },
                            },
                            index,
                        );
                        self.s.index_mark_sight(target);
                        return;
                    }
                    let Some(damage) = def.listeners(Some(id), &[Trigger::OnSpellDetonate]).next()
                    else {
                        continue;
                    };
                    let value = damage.damage(Inputs {
                        rank: key.rank,
                        ap: hero.ap,
                        bonus_ad: hero.bonus_ad,
                        ..Default::default()
                    });
                    let index = self.s.effects.marks_on(target).iter().position(|m| {
                        m.owner == h.owner && matches!(m.kind, MarkKind::Attached { .. })
                    });
                    self.s.effects.write_mark(
                        Mark {
                            id: 0,
                            owner: h.owner,
                            target,
                            life: v.life,
                            start: t,
                            until: t + d.duration_at(key.rank),
                            amount: value,
                            stacks: 0,
                            pulses: None,
                            kind: MarkKind::Attached {
                                key,
                                cast,
                                caster_life: h.cast_life.unwrap_or(owner.life),
                            },
                        },
                        index,
                    );
                    if linked {
                        self.s.index_mark_sight(target);
                    }
                    return;
                }
            }
        }
        if h.projectile && !entry.cc_blocked {
            self.knockback_neighbors(h)
        }
        let Some(index) = self.s.effects.marks_on(target).iter().position(|m| {
            m.owner == h.owner
                && m.life == self.s.units[target].life
                && matches!(m.kind, MarkKind::Attached { .. })
        }) else {
            return;
        };
        let mark = self.s.effects.marks_on(target)[index];
        let MarkKind::Attached {
            key, caster_life, ..
        } = mark.kind
        else {
            return;
        };
        if self.s.units[h.owner].life != caster_life || mark.until <= t {
            return;
        }
        let spell = self.rules.spell(key.champion, key.slot).unwrap();
        let Some(policies::Bomb {
            at_stacks,
            delay_for_spell,
            ..
        }) = spell
            .effects
            .iter()
            .flat_map(|e| &e.basic_effects)
            .find_map(|op| {
                if let BasicEffect::Mark { end, .. } = op {
                    end.as_ref()
                } else {
                    None
                }
            })
        else {
            return;
        };
        let hit = h.tag == AttackTag::Basic || h.skill.is_some();
        let m = &mut self.s.effects.marks.get_mut(&target).unwrap()[index];
        if hit && u16::from(m.stacks) < *at_stacks {
            m.stacks += 1
        }
        let full = u16::from(m.stacks) >= *at_stacks;
        if full
            && !entry.lethal
            && h.skill
                .and_then(|k| self.rules.spell(k.champion, k.slot))
                .is_some_and(|s| s.name == *delay_for_spell)
            && let Some((_, end)) = self.s.units[target].pushed
        {
            m.until = m.until.min(end);
            return;
        }
        if full || entry.lethal {
            let m = self.s.effects.take_mark(target, index);
            self.burst_mark(m, hits);
        }
    }

    fn knockback_neighbors(&mut self, h: &Impact) {
        let Some(k) = h.skill else { return };
        let def = self.rules.spell(k.champion, k.slot).unwrap();
        let Some((push, stun)) = def
            .listeners(h.producer, &[Trigger::OnProjectileHit])
            .find_map(|d| match d.basic_effects.first() {
                Some(BasicEffect::Displace(p)) if p.kind == Movement::KnockBack => {
                    Some((p, d.duration_at(k.rank)))
                }
                _ => None,
            })
        else {
            return;
        };
        let Some(speed) = push.speed else { return };
        let Some(&distance) = push.distance_by_rank.get(usize::from(k.rank - 1)) else {
            return;
        };
        let center = self.s.units[h.target].pos;
        let team = self.s.units[h.owner].team;
        let dir = (center - h.origin.unwrap_or(self.s.units[h.owner].pos)).unit();
        let radius = def.stat("radius", k.rank);
        let mut targets = self
            .s
            .units
            .iter()
            .filter(|(_, u)| {
                self.spell_candidate(u, team, Applies::Enemies)
                    && center.distance(u.pos) <= radius + u.radius
            })
            .map(|(id, u)| (u.serial, id, u.pos))
            .collect::<Vec<_>>();
        targets.sort_unstable_by_key(|x| x.0);
        let tick = self.tick();
        for (_, id, pos) in targets {
            self.push_unit(h.owner, id, pos + dir * distance, at(distance / speed));
            if id == h.target {
                continue;
            }
            let u = &mut self.s.units[id];
            if u.immune_until <= tick
                && u.magic_until <= tick
                && !u.monster.is_some_and(|m| m.epic())
            {
                self.s.effects.apply(
                    id,
                    u,
                    h.owner,
                    tick,
                    Status::Stun,
                    tick + u.control(tick, stun),
                    0.,
                );
            }
        }
    }

    pub(crate) fn expire_attached(&mut self, hits: &mut Vec<Impact>) {
        if self.s.effects.marks.is_empty() {
            return;
        }
        let t = self.tick();
        let mut due = Vec::new();
        for list in self.s.effects.marks.values_mut() {
            list.retain(|m| {
                if matches!(m.kind, MarkKind::Attached { .. })
                    && (m.until <= t || self.s.units.get(m.target).is_none_or(|u| !u.alive()))
                {
                    due.push(*m);
                    false
                } else {
                    true
                }
            });
        }
        for mark in due {
            self.burst_mark(mark, hits)
        }
    }

    fn burst_mark(&mut self, mark: Mark, hits: &mut Vec<Impact>) {
        let MarkKind::Attached {
            key,
            cast,
            caster_life,
        } = mark.kind
        else {
            return;
        };
        let Some(v) = self
            .s
            .units
            .get(mark.target)
            .filter(|u| u.life == mark.life)
        else {
            return;
        };
        let Some(owner) = self.s.units.get(mark.owner) else {
            return;
        };
        let Some(seat) = owner.seat else { return };
        let hero = &mut self.s.heroes[seat as usize];
        let spell = self.rules.spell(key.champion, key.slot).unwrap();
        let damage = spell.effect(Trigger::OnSpellDetonate);
        let BasicEffect::Damage {
            policy: Some(spec), ..
        } = &damage.basic_effects[0]
        else {
            return;
        };
        let radius = if v.kind == Kind::Turret {
            spec.turret_radius
        } else {
            spec.radius
        };
        let Some(radius) = radius else { return };
        let factor = 1. + spec.multiplier_per_stack.unwrap_or(0.) * f64::from(mark.stacks);
        let crit = 1.
            + hero.gear.crit
                * (spec.crit_chance_multiplier_ratio.unwrap_or(0.)
                    + if hero.gear.crit_bonus > 0. {
                        spec.infinity_edge_crit_chance_multiplier_ratio
                            .unwrap_or(0.)
                    } else {
                        0.
                    });
        let amount = mark.amount * factor * crit;
        if v.kind == Kind::Hero && owner.life == caster_life {
            for slot in Slot::ALL {
                let Some(def) = self.rules.spell(hero.champion, slot) else {
                    continue;
                };
                for d in def.listeners(None, &[Trigger::OnSpellDetonate]) {
                    if d.conditions.iter().all(|c| match c {
                        Condition::Hero => true,
                        Condition::FromSpell(n) => n == &spell.name,
                        Condition::ExactStacks(n) => *n == u16::from(mark.stacks),
                        _ => false,
                    }) && matches!(
                        d.basic_effects[0],
                        BasicEffect::CooldownRefund { fraction: 1., .. }
                    ) {
                        hero.reset_spell(slot, self.s.tick)
                    }
                }
            }
        }
        for (id, unit) in self.s.units.iter() {
            if (id == mark.target && unit.alive()
                || self.spell_candidate(unit, owner.team, Applies::Enemies))
                && unit.pos.distance(v.pos) <= radius + unit.radius
            {
                let mut impact =
                    Impact::spell(mark.owner, id, amount, damage.damage_school().into());
                impact.tag = AttackTag::Proc;
                impact.area = true;
                impact.cast = Some(cast);
                impact.cast_life = Some(caster_life);
                impact.skill = Some(key);
                hits.push(impact)
            }
        }
    }
}
