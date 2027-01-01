//! Trusted-host snapshot validation. Check cross-pool references before indexing.
//! A pending command's target may legitimately have vanished during its delay.
use crate::{state::*, *};
impl State {
    fn valid_attachment(&self, m: &spellbook::Mark, rules: &Rules) -> bool {
        use spellbook::MarkKind;
        if let MarkKind::PulseCharges(slot) = m.kind {
            let Some(h) = self
                .units
                .get(m.owner)
                .and_then(|u| u.seat)
                .and_then(|s| self.heroes.get(s as usize))
            else {
                return false;
            };
            return h.id == m.owner
                && h.rank[slot.index()] > 0
                && self.units.get(m.target).is_some_and(|u| u.life == m.life)
                && rules.spell(h.champion, slot).is_some_and(|d| {
                    matches!(
                        d.composition(),
                        Some(composition::Plan::Reactive(
                            composition::reactive::Contract::PulseCharges
                        ))
                    ) && m.pulses.is_some_and(|clock| {
                        clock.valid_charges(
                            d.effect(Trigger::OnMarkPulse).interval_ms,
                            m.stacks,
                            self.tick,
                            m.until,
                        )
                    })
                });
        }
        if m.kind == MarkKind::PullSight {
            return m.stacks == 1
                && m.pulses.is_none()
                && self.indexed_for_sight(m.target, m.life)
                && self
                    .units
                    .get(m.owner)
                    .and_then(|u| u.seat)
                    .and_then(|s| self.heroes.get(s as usize))
                    .is_some_and(|h| {
                        Slot::ALL.iter().any(|s| {
                            rules.spell(h.champion, *s).is_some_and(|d| {
                                matches!(
                                    d.composition(),
                                    Some(composition::Plan::Reactive(
                                        composition::reactive::Contract::Hook
                                    ))
                                )
                            })
                        })
                    });
        }
        let (key, cast, caster_life) = match m.kind {
            MarkKind::Attached {
                key,
                cast,
                caster_life,
            }
            | MarkKind::Revealing {
                key,
                cast,
                caster_life,
            } => (key, cast, caster_life),
            _ => return true,
        };
        let Some(owner) = self.units.get(m.owner) else {
            return false;
        };
        let Some(hero) = owner.seat.and_then(|i| self.heroes.get(i as usize)) else {
            return false;
        };
        if hero.id != m.owner
            || hero.champion != key.champion
            || !(1..=owner.life).contains(&caster_life)
            || !(1..=self.cast_id).contains(&cast)
            || !(1..=hero.rank[key.slot.index()]).contains(&key.rank)
            || self.units.get(m.target).is_none_or(|u| u.life != m.life)
            || m.pulses.is_some()
            || m.amount < 0.
            || m.until < self.tick
        {
            return false;
        }
        let Some(spell) = rules.spell(key.champion, key.slot) else {
            return false;
        };
        let has_sight = spell
            .index
            .as_ref()
            .is_some_and(|ir| ir.mark_sight.is_some());
        if has_sight && !self.indexed_for_sight(m.target, m.life) {
            return false;
        }
        if matches!(m.kind, MarkKind::Revealing { .. }) {
            return has_sight
                && m.stacks == 1
                && m.amount == 0.
                && spell.effects.iter().any(|d| {
                    d.listens(Trigger::OnProjectileHit)
                        && matches!(
                            d.basic_effects.first(),
                            Some(BasicEffect::Mark { end: None, .. })
                        )
                        && m.start.checked_add(d.duration_at(key.rank)) == Some(m.until)
                });
        }
        spell.effects.iter().any(|rule| {
            matches!(rule.basic_effects.first(), Some(BasicEffect::Mark {end: Some(end),..})
                if u16::from(m.stacks)<=end.at_stacks)
                && rule.listens(Trigger::OnProjectileHit)
                && spell
                    .listeners(Some(spell.rule_id(rule)), &[Trigger::OnSpellDetonate])
                    .any(|d| {
                        matches!(
                            d.basic_effects.first(),
                            Some(BasicEffect::Damage {
                                policy: Some(_),
                                ..
                            })
                        )
                    })
        })
    }

    pub(crate) fn consistent(&self, r: &Rules) -> bool {
        if !self.units.valid()
            || !self.valid_schedule(r)
            || !self.magic.flights.valid()
            || !self.shots.valid()
            || self.tick > self.cfg.limit
            || self.cfg.limit == 0
            || self.cfg.limit > MAX_WORLD_TICKS
            || self.winner == Some(Team::Neutral)
            || self.epoch.contains(&0)
            || self.pending.len() > 4096
            || self.pending.iter().any(|c| {
                c.seat >= 10
                    || c.tick < self.tick
                    || c.tick >= self.cfg.limit
                    || c.epoch != self.epoch[c.seat as usize]
                    || c.kind.point().is_some_and(|p| !p.valid())
            })
            || !self
                .pending
                .iter()
                .map(|c| (c.tick, c.seat, c.seq))
                .is_sorted()
        {
            return false;
        }
        for (i, h) in self.heroes.iter().enumerate() {
            if self.units.get(h.id).is_none_or(|u| {
                u.kind != Kind::Hero || u.seat != Some(i as u8) || u.team != Team::of(i as u8)
            }) || h.champion != self.cfg.roster[i]
                || !(1..=18).contains(&h.level)
                || h.rank[3] > 3
                || h.rank[..3].iter().any(|v| *v > 5)
                || h.items
                    .iter()
                    .chain(self.enemy_inventory[i].iter().flatten())
                    .any(|&id| id != 0 && !r.items.contains_key(&id))
                || h.buffs.baron_level >= r.jungle.baron_ad.len()
                || h.buffs.wards > r.jungle.ward_uses
                || h.buffs.smites > 2
                || h.gear.treats > r.jungle.progress_rule().evolve
                || h.gear.last_damage.is_some_and(|time| time > self.tick)
                || h.gear.aura_contact.is_some_and(|time| time > self.tick)
                || !matches!(h.gear.jungle, 0 | 1101..=1103)
                || h.gear.spirits > r.items[&4401].effect(Trigger::OnDamageReceived).limit()
                || h.gear.wins > h.gear.deck
                || !h.home.valid()
                || h.last_player.is_some_and(|p| p >= 10)
                || h.cast
                    .is_some_and(|c| !c.point.valid() || c.rank == 0 || c.rank > 5)
                || [
                    h.mana,
                    h.max_mana,
                    h.xp,
                    h.gold,
                    h.ap,
                    h.bonus_ad,
                    h.bonus_hp,
                    h.item_as,
                    h.on_hit,
                    h.buffs.jungle_cs,
                ]
                .iter()
                .any(|v| !v.is_finite())
                || h.gold < 0.
                || h.mana < 0.
                || h.xp < 0.
                || h.mana > h.max_mana + 1e-6
            {
                return false;
            }
        }
        for (id, u) in self.units.iter() {
            if !u.pos.valid()
                || !u.previous.valid()
                || u.life == 0
                || u.serial == 0
                || u.seat
                    .is_some_and(|i| i >= 10 || self.heroes[i as usize].id != id)
                || (u.kind == Kind::Hero) != u.seat.is_some()
                || u.path.next > u.path.points.len()
                || u.path.points.iter().any(|p| !p.valid())
                || u.lane.is_some_and(|n| n > 2)
                || u.hp < 0.
                || u.max_hp <= 0.
                || u.hp > u.max_hp + 1e-5
                || u.radius < 0.
                || u.path_radius < 0.
                || !(0.0..=1.0).contains(&u.healing_reduction)
                || !u.slow_curve.valid(self.tick)
                || !self.effects.valid_carve(id, u, r.carve)
                || [
                    u.hp,
                    u.max_hp,
                    u.ad,
                    u.ms,
                    u.radius,
                    u.path_radius,
                    u.armor,
                    u.mr,
                    u.shield,
                    u.magic_shield,
                    u.range,
                    u.attack_speed,
                    u.sight,
                    u.haste,
                    u.slow,
                    u.reduction,
                    u.tenacity,
                    u.missile,
                ]
                .iter()
                .any(|v| !v.is_finite())
            {
                return false;
            }
        }
        if self.magic.immediate.iter().any(|hit| {
            hit.cast_life.is_some_and(|life| {
                life == 0 || self.units.get(hit.owner).is_none_or(|u| life > u.life)
            })
        }) {
            return false;
        }
        if !self.knowledge.valid(self, r) {
            return false;
        }
        if self.events.iter().any(|e| {
            e.log.len() > 1024
                || e.next == 0
                || e.log
                    .iter()
                    .any(|m| m.id >= e.next || m.tick > self.tick || !m.value.is_finite())
        }) {
            return false;
        }
        // Owner generation, seat and champion must still describe the spell
        // which spawned this action. A projectile may outlive the caster.
        let context_ok = |ctx: &crate::spellbook::CastContext| {
            self.units.get(ctx.owner).is_some_and(|u| {
                u.seat.is_some_and(|seat| {
                    self.heroes
                        .get(seat as usize)
                        .is_some_and(|h| h.id == ctx.owner && h.champion == ctx.key.champion)
                }) && u.team == ctx.team
                    && ctx.owner_life > 0
                    && ctx.owner_life <= u.life
            }) && ctx.key.rank > 0
                && ctx.key.rank <= if ctx.key.slot == Slot::R { 3 } else { 5 }
                && ctx.pos.valid()
                && ctx.point.valid()
                && ctx.dir.valid()
                && [ctx.ad, ctx.ap, ctx.bad, ctx.armor, ctx.max_mana]
                    .iter()
                    .all(|n| n.is_finite())
                && ctx.path.event <= self.event_serial
                && ctx.path.root <= ctx.path.event
                && (ctx.path.root != 0 || (ctx.path.event == 0 && ctx.path.depth == 0))
                && ctx.path.depth <= dispatch::Budget::default().max_depth
                && r.spell(ctx.key.champion, ctx.key.slot).is_some_and(|def| {
                    ctx.producer.is_none_or(|i| {
                        def.effects
                            .get(i as usize)
                            .is_some_and(|e| e.is_action() || e.timing == Timing::Duration)
                    })
                })
        };
        let producer = |ctx: &crate::spellbook::CastContext| {
            r.spell(ctx.key.champion, ctx.key.slot)?
                .effects
                .get(ctx.producer? as usize)?
                .basic_effects
                .first()
        };
        let end_binding =
            |target: EntityId, life: u32, kind: Status, inv: &spellbook::Invocation| {
                context_ok(inv)
                    && (1..=self.cast_id).contains(&inv.cast)
                    && inv.owner == target
                    && life == inv.owner_life
                    && matches!(producer(inv),Some(BasicEffect::ModifyStat{stat,..})
                        if effects::EffectSystem::owner_modifier(*stat)==Some(kind))
                    && inv
                        .read(r)
                        .listeners(inv.producer, &[Trigger::OnEffectEnd])
                        .next()
                        .is_some()
            };
        if self.effects.timed.iter().any(|(&target, list)| {
            list.iter().any(|e| {
                e.on_end.as_ref().is_some_and(|inv| {
                    e.source != inv.owner
                        || e.until < self.tick
                        || !end_binding(target, e.life, e.kind, inv)
                })
            })
        }) || self.effects.ended.iter().any(|e| {
            e.reason == definitions::EndReason::Recast
                || !end_binding(e.target, e.life, e.kind, &e.inv)
        }) {
            return false;
        }
        let mut handles = std::collections::BTreeSet::new();
        if self.magic.guards.iter().any(|(id, g)| {
            *id == 0 || *id > self.event_serial || !handles.insert(*id) || !g.valid(self)
        }) {
            return false;
        }
        let mut live_flights = std::collections::BTreeSet::new();
        for p in self.shots.iter() {
            if let Payload::Spell(k) = p.kind {
                let Some(f) = self.magic.flights.get(k) else {
                    return false;
                };
                if !live_flights.insert(k)
                    || p.owner != f.spell.owner
                    || p.team != f.spell.team
                    || !context_ok(&f.spell)
                    || !matches!(producer(&f.spell),Some(BasicEffect::SendProjectile(p))
                        if (p.trajectory==Trajectory::Homing)==f.homing.is_some()
                         && p.travel_ms.is_some()==f.arrive_at.is_some()
                         && (!f.returning||matches!(p.mode,FlightMode::Return|FlightMode::ReturnShield)))
                    || (f.burst && !f.spell.read(r).recastable())
                {
                    return false;
                }
            }
        }
        if live_flights.len() != self.magic.flights.len() {
            return false;
        }
        let mut fields = std::collections::BTreeSet::new();
        for area in &self.magic.areas {
            let inv = &area.spell;
            if !context_ok(inv)
                || !matches!(
                    producer(inv),
                    Some(BasicEffect::CreateArea(_) | BasicEffect::QueryArea { .. })
                )
                || (area.manual && !inv.read(r).recastable())
                || !area.point.valid()
                || area.start > area.until
                || area.pulses.is_some_and(|clock| !clock.valid())
            {
                return false;
            }
            let Some(zone) = inv.read(r).area().filter(|a| a.follows()) else {
                continue;
            };
            let u = &self.units[inv.owner];
            let Some(seat) = u.seat else { return false };
            let rt = &self.heroes[seat as usize].runtime;
            let source_ok = match zone.lifetime {
                definitions::AreaLifetime::WhileSourceActive => rt.toggle.is_some_and(|b| {
                    b.cast == inv.cast && b.key == inv.key && b.producer == inv.producer
                }),
                _ => rt
                    .form
                    .is_some_and(|b| b.cast == inv.cast && b.until == area.until),
            };
            if inv.owner_life != u.life
                || !u.alive()
                || !fields.insert((inv.owner, inv.cast))
                || area.start.checked_add(ms(zone.life_ms(inv.read(r)))) != Some(area.until)
                || area.pulses.is_none()
                || !source_ok
            {
                return false;
            }
        }
        for h in &self.heroes {
            let rt = &h.runtime;
            let life = self.units[h.id].life;
            let owned = |inv: &crate::spellbook::Invocation| inv.owner == h.id && context_ok(inv);
            let active = |inv: &crate::spellbook::Invocation| {
                owned(inv) && inv.owner_life == life && (1..=self.cast_id).contains(&inv.cast)
            };
            let return_ok = |inv: &crate::spellbook::Invocation| {
                context_ok(inv)
                    && matches!(producer(inv),Some(BasicEffect::SendProjectile(p)) if p.return_path.is_some())
            };
            if rt
                .toggle_paid_at
                .is_some_and(|t| t > self.tick || rt.toggle.is_none())
                || rt.last_toggle_end.is_some_and(|(cast, _)| {
                    cast > self.cast_id || cast == 0 || rt.toggle.is_some()
                })
                || rt.toggle.is_some_and(|x| {
                    !active(&x) || !x.read(r).toggle || !fields.contains(&(h.id, x.cast))
                })
                || rt.form.is_some_and(|b| {
                    b.life != life
                        || b.until < self.tick
                        || !fields.contains(&(h.id, b.cast))
                        || [b.size, b.range, b.armor, b.mr, b.hp, b.factor]
                            .iter()
                            .any(|v| !v.is_finite() || *v < 0.)
                })
            {
                return false;
            }
            if let Some(d) = rt.defense {
                if !active(&d.inv)
                    || d.until < self.tick
                    || !matches!(
                        producer(&d.inv),
                        Some(BasicEffect::Dodge { .. } | BasicEffect::PreventDamage { .. })
                    )
                {
                    return false;
                }
                let rule = &d.inv.read(r).effects[d.inv.producer.unwrap() as usize];
                if d.until - self.tick > rule.duration_at(d.inv.key.rank) {
                    return false;
                }
            }
            if rt
                .returning
                .is_some_and(|x| !active(&x) || !return_ok(&x) || rt.return_until < self.tick)
                || rt.rejuvenation.is_some_and(|b| {
                    !return_ok(&b.source)
                        || b.source.team != self.units[h.id].team
                        || b.start > self.tick
                        || b.until < self.tick
                        || b.start >= b.until
                })
            {
                return false;
            }
            if let Some(c) = rt.challenge {
                let binding = r
                    .spell(c.key.champion, c.key.slot)
                    .and_then(|a| a.effects.get(c.rule as usize));
                if c.life != life
                    || c.key.champion != h.champion
                    || binding.is_none_or(|e| {
                        !matches!(
                            e.basic_effects[0],
                            BasicEffect::Mark {
                                mode: policies::MarkMode::Exclusive,
                                ..
                            }
                        )
                    })
                {
                    return false;
                }
            }
            if rt.pending.is_some_and(|(inv, _)| {
                !owned(&inv)
                    || !matches!(
                        producer(&inv),
                        Some(
                            BasicEffect::NativeAction { .. }
                                | BasicEffect::SendProjectile(ProjectileSpec {
                                    acquire: Some(_),
                                    ..
                                })
                        )
                    )
            }) {
                return false;
            }
            if rt.empowered.is_some_and(|(inv, _)| {
                !owned(&inv) || !matches!(producer(&inv), Some(BasicEffect::EmpowerAttack { .. }))
            }) || rt.delayed_cooldown
                != rt.empowered.and_then(|(inv, _)| {
                    let d = inv.read(r);
                    (d.cooldown_start == CooldownStartPolicy::EffectEnd).then(|| {
                        (
                            inv.key.slot,
                            millis(d.base_cooldown_seconds(inv.key.rank, h.permanent_stacks)),
                        )
                    })
                })
                || rt
                    .phase
                    .is_some_and(|p| !active(&p.inv) || !p.valid(r, life, self.tick))
            {
                return false;
            }
            for lock in &rt.locks {
                if lock.mask == 0
                    || lock.mask & !7 != 0
                    || lock.life != life
                    || lock.cast > self.cast_id
                {
                    return false;
                }
                if let Some(end) = lock.until {
                    if end < self.tick || end - self.tick > ms(definitions::MAX_MS) {
                        return false;
                    }
                } else if self.magic.flights.get(lock.flight).is_none_or(|f| {
                    f.spell.owner != h.id || f.spell.owner_life != life || f.spell.cast != lock.cast
                }) {
                    return false;
                }
            }
            if rt.grab.is_some_and(|(inv, _, _, _)| !owned(&inv))
                || rt.dash.as_ref().is_some_and(|d| {
                    !owned(&d.source)
                        || !matches!(
                            producer(&d.source),
                            Some(BasicEffect::Dash { .. } | BasicEffect::NativeAction { .. })
                        )
                        || d.follow_life.is_some() && d.target.is_none()
                })
            {
                return false;
            }
        }
        if !self.valid_sight_sources()
            || self.zones.iter().any(|v| {
                ![v.center.x, v.center.y, v.radius]
                    .iter()
                    .all(|n| n.is_finite())
                    || v.radius <= 0.
            })
            || !self.effects.valid(self.tick)
            || !self
                .effects
                .marks
                .values()
                .flatten()
                .all(|m| self.valid_attachment(m, r))
        {
            return false;
        }
        let Some(b) = &self.battle else {
            return self.cfg.map == MapKind::Fixture;
        };
        if self.cfg.map == MapKind::Fixture
            || !b.valid(&self.units)
            || !b.jungle.pets.valid(&self.units)
            || b.forts.len() != rift().geo.forts.len()
            || b.jungle.camps.len() != rift().geo.camps.len()
            || b.lane_damage.iter().any(|v| !v.is_finite())
        {
            return false;
        }
        for (i, f) in b.forts.iter().enumerate() {
            if f.tier >= r.lane.forts.len()
                || self.units.get(f.id).is_none_or(|u| {
                    !u.kind.structure()
                        || u.site != Some(i as u8)
                        || u.team != rift().geo.forts[i].team
                })
            {
                return false;
            }
        }
        for (i, c) in b.jungle.camps.iter().enumerate() {
            if !(1..=18).contains(&c.level)
                || c.members.iter().any(|m| {
                    self.units.get(m.id).is_none_or(|u| {
                        u.kind != Kind::Monster || u.monster.is_none() || u.site != Some(i as u8)
                    })
                })
            {
                return false;
            }
        }
        if b.jungle.wards.iter().any(|m| {
            self.units.get(m.id).is_none_or(|u| u.kind != Kind::Ward)
                || self.units.get(m.owner).is_none()
        }) {
            return false;
        }
        self.units.iter().all(|(_, u)| match u.kind {
            Kind::Monster => {
                u.site.is_some_and(|i| (i as usize) < b.jungle.camps.len())
                    && u.monster.is_some()
                    && u.team == Team::Neutral
            }
            _ => u.team != Team::Neutral,
        })
    }
}
impl World {
    /// Structural and finite-value check, with no effect on simulation state.
    pub fn valid(&self) -> bool {
        self.s.consistent(&self.rules)
    }
}
