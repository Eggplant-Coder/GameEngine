use crate::{
    combat::{DamageType, Impact},
    state::*,
    *,
};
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
            if t < s.start + HZ {
                return Err(Reject::Cooldown);
            }
            self.end_spin(i);
            return Ok(());
        }
        if self
            .rules
            .spell(champion, slot)
            .is_some_and(|a| a.has(Modifier::Recast))
            && self.can_burst(id)
        {
            self.detonate(id);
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
        let recast = matches!(champion, Champion::Ahri | Champion::Darius)
            && slot == Slot::R
            && h.runtime.recast_until > t
            && h.runtime.recasts > 0;
        if recast && t < h.runtime.recast_ready {
            return Err(Reject::Cooldown);
        }
        if matches!(
            (champion, slot),
            (Champion::Ahri, Slot::R) | (Champion::Leona, Slot::E) | (Champion::Ezreal, Slot::E)
        ) && u.root > t
        {
            return Err(Reject::Disabled);
        }
        if !recast && t < h.ready[k] {
            return Err(Reject::Cooldown);
        }
        let def = self
            .rules
            .spell(champion, slot)
            .ok_or(Reject::Unavailable)?;
        if def.target == Aim::Passive {
            return Err(Reject::Unavailable);
        }
        let mana = if recast { 0. } else { def.mana(rank) };
        if h.mana < mana {
            return Err(Reject::NoResource);
        }
        let dist = point.distance(u.pos);
        match def.target {
            Aim::Direction if dist < 1e-6 => return Err(Reject::InvalidPoint),
            Aim::Enemy | Aim::Any | Aim::Ally => {
                let b = target.ok_or(Reject::InvalidTarget)?;
                let victim = &self.s.units[b];
                if (def.target == Aim::Enemy && victim.team == u.team)
                    || (def.target == Aim::Ally && victim.team != u.team)
                    || victim.kind != Kind::Hero
                        && !(champion == Champion::MasterYi
                            && slot == Slot::Q
                            && !victim.kind.structure()
                            && victim.kind != Kind::Ward)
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
            if slot == Slot::Q && h.focus < 4 {
                return Err(Reject::NoResource);
            }
            if slot == Slot::E && h.e_charges == 0 {
                return Err(Reject::NoResource);
            }
        }
        let mut c = CastState {
            slot,
            point,
            target,
            rank,
            finish: t + at(def.cast),
            cast: self.s.cast_id + 1,
        };
        if champion == Champion::Darius
            && slot == Slot::R
            && let Some(z) = target
        {
            self.s.units[z].revealed_until[Team::of(i as u8).side()] =
                t + at(def.stat("sight", rank));
        }
        let h = &mut self.s.heroes[i];
        let u = &mut self.s.units[id];
        h.mana -= mana;
        if slot == Slot::R && h.buffs.soul == Some(MonsterKind::Cloud) && h.buffs.soul_ready <= t {
            h.buffs.wind = t + at(self.rules.objectives.souls.cloud_duration);
            h.buffs.soul_ready = t + at(self.rules.objectives.souls.cloud_cd);
        }
        if h.gear.blade > 0. && h.gear.blade_ready <= t {
            h.gear.charged = t + 10 * HZ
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
            h.ready[k] = t + ((def.cooldown(rank) as f64) * 100. / (100. + haste)).ceil() as u32;
        }
        h.recall_until = 0;
        if def.cast > 0. && u.swing.take().is_some() {
            u.attacks_at = t;
        }
        self.s.cast_id = c.cast;
        if matches!(champion, Champion::Ashe | Champion::Vi) && slot == Slot::E {
            h.e_charges -= 1;
            if h.e_next == 0 {
                h.e_next = t + at(def.stat("recharge", rank))
            }
        }
        if champion == Champion::Garen && slot == Slot::R {
            self.s.units[target.unwrap()].revealed_until[Team::of(i as u8).side()] =
                t + at(def.stat("reveal", rank));
            if h.spin.is_some() {
                self.end_spin(i)
            }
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
                h.focus_until = 0;
                h.q_until = t + at(v("duration"));
                let base = &self.rules.champions[kind as usize];
                u.attack_speed += base.as_ratio * v("attack_speed");
                u.windup = base.windup / u.attack_speed
            }
            (Champion::Ashe, Slot::W) => {
                let angle = v("angle").to_radians();
                let n = v("count") as usize;
                for k in 0..n {
                    let mid = k as f64 - (n - 1) as f64 / 2.;
                    let a = angle * mid / (n - 1) as f64;
                    let dir2 = dir * a.cos() + dir.perp() * a.sin();
                    let offset = if n.is_multiple_of(2) {
                        let j = mid.abs() - 0.5;
                        mid.signum()
                            * (10. + 15. * j.min(1.) + 12.5 * (j - 1.).max(0.))
                                .min(v("origin_width") / 2.)
                    } else {
                        mid.signum() * (mid.abs() * 12.5).min(v("origin_width") / 2.)
                    };
                    self.s.shots.push(Shot {
                        owner: id,
                        team,
                        pos: pos + dir * v("origin") + dir.perp() * offset,
                        dir: dir2,
                        speed: v("speed"),
                        radius: v("width") * 0.5,
                        damage: v("base") + hero.bonus_ad * v("bad"),
                        left: v("range"),
                        kind: Payload::Volley { cast: c.cast },
                    });
                }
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
                damage: v("base") + v("ap") * hero.ap,
                left: HALF * 3.,
                kind: Payload::Crystal { traveled: 0. },
            }),
            (Champion::Garen, Slot::Q) => {
                self.s.heroes[i].q_until = t + at(v("window"));
                let u = &mut self.s.units[id];
                u.haste_until = t + at(v("duration"));
                u.haste = v("haste");
                u.slow_until = 0;
                u.slow_decay = 0;
                u.attacks_at = t;
                u.swing = None;
            }
            (Champion::Garen, Slot::W) => {
                let u = &mut self.s.units[id];
                u.shield = v("shield") + v("bonus_hp") * hero.bonus_hp;
                u.shield_until = t + at(v("shield_duration"));
                u.tenacity_until = u.shield_until;
                u.tenacity = v("tenacity");
                u.reduced_until = t + at(v("duration"));
                u.reduction = v("reduce");
            }
            (Champion::Garen, Slot::E) => {
                let extra = self.rules.general.growth(hero.level)
                    * self.rules.champions[kind as usize].as_up
                    + hero.item_as;
                let count = v("spins") as u32 + (extra / v("per_spin")).floor() as u32;
                self.s.heroes[i].spin = Some(Spin {
                    start: t,
                    done: 0,
                    count,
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
                        v("base") + v("missing") * (other.max_hp - other.hp),
                        DamageType::True,
                    ));
                }
            }
            _ => self.program_release(i, c, hits),
        }
        self.emit(EventKind::Release(c.slot), id, c.target, 0.)
    }
    fn end_spin(&mut self, i: usize) {
        let h = &mut self.s.heroes[i];
        if let Some(spin) = h.spin.take() {
            h.ready[2] = self.s.tick
                + self
                    .rules
                    .spell(h.champion, Slot::E)
                    .unwrap()
                    .cooldown(spin.rank);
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
        let duration = at(v("duration"));
        if (t - spin.start) * spin.count < duration * (spin.done + 1) {
            return;
        }
        spin.done += 1;
        let u = &self.s.units[id];
        let center = u.pos;
        let damage = v("base") + u.ad * v("ad");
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
                DamageType::Physical,
            );
            if self.s.units[b].kind == Kind::Hero {
                if let Some(pair) = spin.hits.iter_mut().find(|p| p.0 == b) {
                    pair.1 += 1;
                    if pair.1 == 7 || pair.1.is_multiple_of(v("threshold") as u8) {
                        impact.shred = Some((v("shred"), at(v("shred_duration"))))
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
        for (_, u) in self.s.units.iter_mut() {
            if u.decay_until > t && u.decay > 0. {
                u.shield = (u.shield - u.decay).max(0.)
            }
            if u.shield_until <= t {
                u.shield = 0.
            }
        }
        for i in 0..SEATS {
            let h = &mut self.s.heroes[i];
            let u = &mut self.s.units[h.id];
            match h.champion {
                Champion::Ashe => {
                    if h.focus > 0 && t >= h.focus_until {
                        h.focus -= 1;
                        h.focus_until = t + HZ
                    }
                    if h.e_next > 0 && t >= h.e_next {
                        let e = self.rules.spell(Champion::Ashe, Slot::E).unwrap();
                        h.e_charges += 1;
                        h.e_next = if h.e_charges >= 2 {
                            0
                        } else {
                            t + at(e.stat("recharge", h.rank[2]))
                        }
                    }
                    if h.q_until > 0 && h.q_until == t {
                        let d = &self.rules.champions[0];
                        u.attack_speed = d.base_as
                            + d.as_ratio
                                * (self.rules.general.growth(h.level) * d.as_up + h.item_as);
                        u.windup = d.windup / u.attack_speed;
                    }
                }
                Champion::Garen
                    if u.alive() && t > 0 && t.is_multiple_of(30) && t >= h.passive_until =>
                {
                    let hp =
                        self.rules.passive(h.champion).stat("regen5", h.level) * u.max_hp / 1000.;
                    u.hp = (u.hp + u.healing(t) * hp).min(u.max_hp)
                }
                _ => {}
            }
            if u.alive() && h.potion_until >= t && t > 0 && t.is_multiple_of(30) {
                u.hp = (u.hp + u.healing(t) * 4.).min(u.max_hp)
            }
        }
    }
}
