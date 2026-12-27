use crate::{combat::Impact, state::*, *};
impl World {
    pub(crate) fn cast(
        &mut self,
        i: usize,
        slot: Slot,
        point: Point,
        target: Option<EntityId>,
    ) -> Result<(), Reject> {
        let k = slot.index();
        let t = self.s.tick;
        let h = &self.s.heroes[i];
        let id = h.id;
        let u = &self.s.units[id];
        let champion = h.champion;
        let rank = h.rank[k];
        if rank == 0 {
            return Err(Reject::Unlearned);
        }
        if matches!(slot, Slot::E | Slot::R) && u.swing.is_some_and(|s| s.garen_q_rank.is_some()) {
            return Err(Reject::Disabled);
        }
        if champion == Champion::Vi {
            if slot == Slot::Q && h.runtime.charge.is_some() {
                return self.release_charge(i, point);
            }
            if matches!(slot, Slot::R | Slot::Q)
                && (h.runtime.charge.is_some() || u.root > t || h.runtime.lock > t)
            {
                return Err(Reject::Disabled);
            }
            if slot == Slot::E && h.e_charges == 0 {
                return Err(Reject::NoResource);
            }
        }
        if let Some(s) = &h.spin
            && slot == Slot::E
        {
            if t < self.rules.spin_recast_tick(s) {
                return Err(Reject::Cooldown);
            }
            self.end_spin(i);
            return Ok(());
        }
        if self
            .rules
            .spell(champion, slot)
            .is_some_and(|a| a.recastable())
            && let Some(cast) = self.burst_cast(id, slot)
        {
            self.detonate(id, cast);
            return Ok(());
        }
        if champion == Champion::Morgana && slot == Slot::R {
            let radius = self
                .rules
                .spell(champion, slot)
                .unwrap()
                .stat("require", rank);
            if !self.s.heroes.iter().any(|h| {
                let a = &self.s.units[h.id];
                a.alive()
                    && a.team != u.team
                    && a.untargetable <= t
                    && a.pos.distance(u.pos) <= radius
            }) {
                return Err(Reject::InvalidTarget);
            }
        }
        if champion == Champion::Darius
            && (h.runtime.pending.is_some() && matches!(slot, Slot::E | Slot::R)
                || h.runtime.lock > t && matches!(slot, Slot::Q | Slot::E | Slot::R))
        {
            return Err(Reject::Disabled);
        }
        let def = self
            .rules
            .spell(champion, slot)
            .ok_or(Reject::Unavailable)?;
        let recast = (def.recast.is_some() || champion == Champion::Darius)
            && slot == Slot::R
            && h.runtime.recast_until > t
            && h.runtime.recasts > 0;
        if recast && t < h.runtime.recast_ready {
            return Err(Reject::Cooldown);
        }
        if matches!(
            (champion, slot),
            (Champion::Leona, Slot::E) | (Champion::Ezreal, Slot::E)
        ) && u.root > t
            || (def.recast.is_some() && u.root > t)
        {
            return Err(Reject::Disabled);
        }
        if !recast && t < h.ready[k] {
            return Err(Reject::Cooldown);
        }
        // A source gap is never an instantaneous missile, zero-sized sight
        // or an arbitrary pulse phase. Reject before spending or starting CD.
        if def.index.as_ref().is_none_or(|index| index.incomplete) {
            return Err(Reject::InvalidConfig);
        }
        if def.aim() == Aim::Passive {
            return Err(Reject::Unavailable);
        }
        if def
            .ammo
            .as_ref()
            .is_some_and(|ammo| !h.stock[k].available(t, ammo.max))
        {
            return Err(Reject::Cooldown);
        }
        let precast_stacks = if h.runtime.expires > t {
            h.runtime.stacks
        } else {
            0
        };
        let mana = if recast {
            0.
        } else {
            def.active_cost(precast_stacks, rank)
        };
        let mut spend_hp = 0.;
        for rule in def.listeners(None, &[Trigger::OnCast]) {
            if let BasicEffect::SpendHealth {
                max_hp,
                minimum_cast_health_fraction,
                minimum_remaining_health,
                ..
            } = rule.basic_effects[0]
            {
                if u.hp < u.max_hp * minimum_cast_health_fraction {
                    return Err(Reject::NoResource);
                }
                spend_hp = (u.max_hp * max_hp).min((u.hp - minimum_remaining_health).max(0.));
            }
        }
        if h.mana < mana {
            return Err(Reject::NoResource);
        }
        let dist = point.distance(u.pos);
        match def.aim() {
            Aim::Direction if dist < 1e-6 => return Err(Reject::InvalidPoint),
            Aim::Enemy | Aim::Any | Aim::Ally => {
                let b = target.ok_or(Reject::InvalidTarget)?;
                let victim = &self.s.units[b];
                if (def.aim() == Aim::Enemy && victim.team == u.team)
                    || (def.aim() == Aim::Ally && victim.team != u.team)
                    || !def
                        .target_filter
                        .is_some_and(|f| f.kinds.contains(victim.kind))
                {
                    return Err(Reject::InvalidTarget);
                }
                if u.pos.distance(victim.pos) > def.stat("range", rank) + victim.radius + u.radius {
                    return Err(Reject::OutOfRange);
                }
            }
            _ => {}
        }
        if champion == Champion::Ashe {
            if slot == Slot::Q && h.focus < def.counter().limit() {
                return Err(Reject::NoResource);
            }
            if slot == Slot::E && h.e_charges == 0 {
                return Err(Reject::NoResource);
            }
        }
        let mut c = CastState {
            target_life: target.and_then(|id| self.s.units.get(id).map(|x| x.life)),
            precast_stacks,
            slot,
            point,
            target,
            rank,
            finish: t + at(def
                .listeners(None, &[Trigger::OnCast])
                .find_map(|d| match d.basic_effects[0] {
                    BasicEffect::UseAttackWindup { multiplier } => Some(u.windup * multiplier),
                    _ => None,
                })
                .unwrap_or(def.cast)),
            cast: self.s.cast_id + 1,
        };
        if slot == Slot::R
            && self
                .rules
                .try_passive(champion)
                .is_some_and(|p| p.effects.iter().any(|e| e.listens(Trigger::OnBeamCast)))
        {
            let passive = self.rules.passive(champion);
            let keep = passive.effect(Trigger::OnBeamCast);
            let radius = keep.radius();
            let units = &self.s.units;
            for (&victim, list) in &mut self.s.effects.marks {
                if units
                    .get(victim)
                    .is_some_and(|v| v.alive() && u.pos.distance(v.pos) <= radius)
                {
                    for mark in list {
                        if mark.owner == id
                            && mark.kind == crate::spellbook::MarkKind::Illumination
                            && mark.until > t
                            && mark.until < c.finish
                            && mark.life == units[victim].life
                        {
                            mark.until = t + keep.duration();
                        }
                    }
                }
            }
        }
        if champion == Champion::Darius
            && slot == Slot::R
            && let Some(z) = target
        {
            self.s.units[z].revealed_until[Team::of(i as u8).side()] =
                t + def.effect(Trigger::OnCast).duration_at(rank);
        }
        let h = &mut self.s.heroes[i];
        let u = &mut self.s.units[id];
        h.mana -= mana;
        u.hp -= spend_hp;
        if slot == Slot::R && h.buffs.soul == Some(MonsterKind::Cloud) && h.buffs.soul_ready <= t {
            h.buffs.wind = t + at(self.rules.objectives.souls.cloud_duration);
            h.buffs.soul_ready = t + at(self.rules.objectives.souls.cloud_cd);
        }
        if h.gear.blade > 0.
            && h.gear.blade_ready <= t
            && let Some(id) = item_runtime::spellblade(&h.items)
        {
            h.gear.charged = t + self.rules.items[&id].effect(Trigger::OnCast).duration()
        }
        if champion == Champion::Darius && slot == Slot::R && recast {
            h.runtime.recasts = 0;
        }
        let mut haste = h
            .items
            .iter()
            .filter_map(|n| self.rules.items.get(n)?.stats.get("haste"))
            .sum::<f64>();
        if h.buffs.blue > t {
            haste += self.rules.jungle.blue_haste[h.level as usize - 1]
        }
        if let Some(b) = &self.s.battle {
            haste += 5. * b.jungle.drakes[u.team.side()][4] as f64
        }
        if !recast {
            let cooldown = def.cooldown_at(rank, haste, h.permanent_stacks);
            h.ready[k] = if let Some(ammo) = &def.ammo {
                let seconds = ammo.recharge[usize::from(rank - 1).min(ammo.recharge.len() - 1)];
                let duration = millis(seconds * 100. / (100. + haste)).max(TICK_MS);
                let lockout = if ammo.static_cd {
                    def.cooldown(rank)
                } else {
                    cooldown
                };
                h.stock[k].consume(t, ammo.max, duration, lockout)
            } else {
                t + cooldown
            };
            if champion == Champion::Morgana && slot == Slot::W {
                h.runtime.puddle_cooldown = cooldown;
            }
        }
        h.recall_until = 0;
        if def.cast > 0. && u.swing.take().is_some() {
            u.attacks_at = t;
        }
        self.s.cast_id = c.cast;
        if matches!(champion, Champion::Ashe | Champion::Vi) && slot == Slot::E {
            h.e_charges -= 1;
            if h.e_next_ms == 0 {
                h.e_next_ms = elapsed_ms(t) + millis(def.stat("recharge", rank))
            }
        }
        if champion == Champion::Garen && slot == Slot::R {
            self.s.units[target.unwrap()].revealed_until[Team::of(i as u8).side()] =
                t + def.effect(Trigger::OnCast).duration_at(rank);
            if h.spin.is_some() {
                self.end_spin(i)
            }
        }
        if self.s.heroes[i].runtime.meditation.is_some() {
            self.end_meditation(i);
        }
        self.accepted_cast_effects(i, slot, target);
        // Register start-anchored ground impacts on acceptance. Death or a
        // cancelled windup must not add another release delay or erase them.
        if let Some(BasicEffect::QueryArea {
            delay_from: DelayFrom::CastStart,
            delay_ms,
            ..
        }) = self
            .rules
            .spell(champion, slot)
            .unwrap()
            .action(Trigger::OnCast)
        {
            let inv = self.invocation(i, c);
            let start = t + ms(*delay_ms);
            self.s.magic.areas.push(crate::spellbook::Area {
                spell: inv,
                point: inv.pos.towards(inv.point, inv.stat(&self.rules, "range")),
                start,
                until: start + 1,
                pulses: None,
                manual: false,
            });
        }
        if c.finish > t {
            self.s.heroes[i].cast = Some(c)
        } else {
            c.finish = t;
            let mut now = std::mem::take(&mut self.s.magic.immediate);
            self.spell_release(i, c, &mut now);
            self.s.magic.immediate = now;
        }
        Ok(())
    }
    pub(crate) fn release_spells(&mut self, hits: &mut Vec<Impact>) {
        for i in 0..SEATS {
            if let Some(c) = self.s.heroes[i].cast.filter(|c| c.finish <= self.s.tick) {
                self.s.heroes[i].cast = None;
                self.spell_release(i, c, hits)
            }
            if self.s.heroes[i].spin.is_some() {
                self.spin(i, hits)
            }
        }
    }
    fn spell_release(&mut self, i: usize, c: CastState, hits: &mut Vec<Impact>) {
        let id = self.s.heroes[i].id;
        let u = &self.s.units[id];
        if !u.alive() {
            return;
        }
        let t = self.s.tick;
        let lost_life = c.target.zip(c.target_life).is_some_and(|(victim, life)| {
            self.s
                .units
                .get(victim)
                .is_none_or(|other| other.life != life || !other.alive())
        });
        // Only targeted ultimates with a cancellable windup refund the cast.
        // Never retarget a replacement occupant. The original mana was paid on cast.
        if c.slot == Slot::R
            && matches!(self.s.heroes[i].champion, Champion::Garen | Champion::Vi)
            && (lost_life
                || c.target
                    .is_none_or(|victim| self.validate_target(i as u8, victim, false).is_err()))
        {
            let hero = &mut self.s.heroes[i];
            let def = self.rules.spell(hero.champion, c.slot).unwrap();
            hero.mana = (hero.mana + def.mana(c.rank)).min(hero.max_mana);
            hero.ready[c.slot.index()] = t;
            self.emit(EventKind::Interrupted, id, None, 0.);
            return;
        }
        if lost_life {
            self.emit(EventKind::Interrupted, id, None, 0.);
            return;
        }
        let team = u.team;
        let pos = u.pos;
        let dir = (c.point - pos).unit();
        let hero = &self.s.heroes[i];
        let kind = hero.champion;
        let r = c.rank;
        let def = self.rules.spell(kind, c.slot).expect("published kit");
        let v = |k: &str| def.stat(k, r);
        match (kind, c.slot) {
            (Champion::Ashe, Slot::Q) => {
                let u = &mut self.s.units[id];
                u.attacks_at = t;
                u.swing = None;
                let h = &mut self.s.heroes[i];
                h.focus = 0;
                h.focus_decay_ms = 0;
                h.q_until = t + def.effect(Trigger::OnRelease).duration_at(r);
                let base = &self.rules.champions[kind as usize];
                u.attack_speed += base.as_ratio * def.modifier(StatChange::AttackSpeed, r);
                u.windup = base.windup / u.attack_speed
            }
            (Champion::Ashe, Slot::E) => self.s.shots.push(Shot {
                owner: id,
                team,
                pos,
                dir,
                speed: v("speed"),
                radius: 0.,
                damage: 0.,
                left: pos.distance(c.point),
                kind: Payload::Hawk { trail: 0. },
            }),
            (Champion::Ashe, Slot::R) => self.s.shots.push(Shot {
                owner: id,
                team,
                pos,
                dir,
                speed: v("speed"),
                radius: v("width") / 2.,
                damage: def.base_damage(Inputs {
                    rank: r,
                    ap: hero.ap,
                    ..Default::default()
                }),
                left: HALF * 3.,
                kind: Payload::Crystal { traveled: 0. },
            }),
            (Champion::Garen, Slot::Q) => {
                self.s.heroes[i].q_until = t + def.effect(Trigger::OnNextAttack).duration_at(r);
                let u = &mut self.s.units[id];
                self.s.effects.apply(
                    id,
                    u,
                    id,
                    t,
                    Status::Haste,
                    t + def.effect(Trigger::OnRelease).duration_at(r),
                    def.modifier(StatChange::MoveSpeed, r),
                );
                self.s.effects.clear(id, u, Status::Slow, None, t);
                u.attacks_at = t;
                u.swing = None;
            }
            (Champion::Garen, Slot::W) => {
                let u = &mut self.s.units[id];
                let shield = def.primary();
                let end = t + shield.duration_at(r);
                self.s.effects.apply(
                    id,
                    u,
                    id,
                    t,
                    Status::Shield,
                    end,
                    shield.amount().eval(Inputs {
                        rank: r,
                        bonus_hp: hero.bonus_hp,
                        ..Default::default()
                    }),
                );
                self.s.effects.apply(
                    id,
                    u,
                    id,
                    t,
                    Status::Tenacity,
                    end,
                    shield.modifier(StatChange::Tenacity, r),
                );
                self.s.effects.apply(
                    id,
                    u,
                    id,
                    t,
                    Status::Reduction,
                    t + def.stat_rule(StatChange::DamageReduction).duration_at(r),
                    def.modifier(StatChange::DamageReduction, r),
                );
            }
            (Champion::Garen, Slot::E) => {
                let cooldown = hero.ready[Slot::E.index()].saturating_sub(t);
                let extra = self.rules.general.growth(hero.level)
                    * self.rules.champions[kind as usize].as_up
                    + hero.item_as;
                let count = v("spins") as u32 + (extra / v("per_spin")).floor() as u32;
                self.s.heroes[i].spin = Some(Spin {
                    start: t,
                    done: 0,
                    count,
                    cooldown,
                    rank: r,
                    hits: Vec::new(),
                });
                self.s.units[id].swing = None;
            }
            (Champion::Garen, Slot::R) => {
                if let Some(target) = c.target
                    && let Some(other) = self.s.units.get(target).filter(|x| x.alive())
                {
                    hits.push(Impact::spell(
                        id,
                        target,
                        def.base_damage(Inputs {
                            rank: r,
                            missing_hp: other.max_hp - other.hp,
                            ..Default::default()
                        }),
                        def.primary().damage_school().into(),
                    ));
                }
            }
            _ => self.release_actions(i, c, hits),
        }
        self.emit(EventKind::Release(c.slot), id, c.target, 0.)
    }
    fn end_spin(&mut self, i: usize) {
        let h = &mut self.s.heroes[i];
        if let Some(spin) = h.spin.take() {
            h.ready[2] = self.s.tick + spin.cooldown;
            self.s.units[h.id].order = Order::Idle;
        }
    }
    fn spin(&mut self, i: usize, hits: &mut Vec<Impact>) {
        let h = &mut self.s.heroes[i];
        let id = h.id;
        let t = self.s.tick;
        let spin = h.spin.as_mut().unwrap();
        let r = spin.rank;
        let def = self.rules.spell(Champion::Garen, Slot::E).unwrap();
        let v = |name| def.stat(name, r);
        let duration = millis(v("duration"));
        if elapsed_ms(t - spin.start) * spin.count < duration * (spin.done + 1) {
            return;
        }
        spin.done += 1;
        let u = &self.s.units[id];
        let center = u.pos;
        let damage = def.base_damage(Inputs {
            rank: r,
            ad: u.ad,
            ..Default::default()
        });
        let enemies = u.team.opp();
        let radius = v("radius");
        self.grid
            .query(Bounds::disc(center, radius), &mut self.candidates);
        self.candidates.retain(|&b| {
            let x = &self.s.units[b];
            x.alive()
                && (x.team == enemies || x.team == Team::Neutral)
                && !x.kind.structure()
                && x.kind != Kind::Ward
                && center.distance(x.pos) <= radius + x.radius
        });
        self.candidates.sort_by(|&a, &b| {
            let a = &self.s.units[a];
            let b = &self.s.units[b];
            a.pos
                .distance(center)
                .total_cmp(&b.pos.distance(center))
                .then(a.serial.cmp(&b.serial))
        });
        for (j, &b) in self.candidates.iter().enumerate() {
            let mut impact = Impact::spell(
                id,
                b,
                damage * if j == 0 { v("bonus") } else { 1. },
                def.primary().damage_school().into(),
            );
            if h.gear.roll(&mut self.s.rng) {
                impact.damage *= 1.
                    + v("crit_scale") * (self.rules.general.crit_damage - 1. + h.gear.crit_bonus);
            }
            if self.s.units[b].kind == Kind::Hero {
                if let Some(pair) = spin.hits.iter_mut().find(|p| p.0 == b) {
                    pair.1 += 1;
                    if pair.1 == v("refresh_hit") as u8
                        || pair.1.is_multiple_of(v("threshold") as u8)
                    {
                        let rule = def.effect(Trigger::OnSpinThreshold);
                        impact.shred = Some((rule.stat(r), rule.duration_at(r)))
                    }
                } else {
                    spin.hits.push((b, 1))
                }
            }
            hits.push(impact)
        }
        if spin.done == spin.count {
            self.end_spin(i)
        }
    }
    pub(crate) fn upkeep_kits(&mut self) {
        let t = self.s.tick;
        for i in 0..SEATS {
            let h = &mut self.s.heroes[i];
            let u = &mut self.s.units[h.id];
            match h.champion {
                Champion::Ashe => {
                    if h.focus > 0 && elapsed_ms(t) >= h.focus_decay_ms {
                        h.focus -= 1;
                        h.focus_decay_ms += millis(
                            self.rules
                                .spell(Champion::Ashe, Slot::Q)
                                .unwrap()
                                .stat("falloff", 1),
                        )
                    }
                    if h.e_next_ms > 0 && elapsed_ms(t) >= h.e_next_ms {
                        let e = self.rules.spell(Champion::Ashe, Slot::E).unwrap();
                        h.e_charges += 1;
                        h.e_next_ms = if h.e_charges >= e.stat("charges", 1) as u8 {
                            0
                        } else {
                            h.e_next_ms + millis(e.stat("recharge", h.rank[2]))
                        }
                    }
                    if h.q_until > 0 && h.q_until == t {
                        let d = &self.rules.champions[h.champion as usize];
                        u.attack_speed = d.base_as
                            + d.as_ratio
                                * (self.rules.general.growth(h.level) * d.as_up + h.item_as);
                        u.windup = d.windup / u.attack_speed;
                    }
                }
                Champion::Garen if u.alive() && t > 0 && due(t, 500) && t >= h.passive_until => {
                    let hp = self
                        .rules
                        .passive(h.champion)
                        .effect(Trigger::OnRegenPulse)
                        .stat(h.level)
                        * u.max_hp
                        / 1000.;
                    u.hp = (u.hp + u.healing(t) * hp).min(u.max_hp)
                }
                _ => {}
            }
            if let Some(clock) = &mut self.s.effects.potions[i] {
                if clock.pop(t).is_some() && u.alive() {
                    u.hp = (u.hp
                        + u.healing(t) * self.rules.items[&2003].effect(Trigger::OnUse).heal())
                    .min(u.max_hp)
                }
                if t >= clock.end() {
                    self.s.effects.potions[i] = None;
                }
            }
        }
    }
}
