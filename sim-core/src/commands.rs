use crate::{state::*, *};
impl World {
    pub(crate) fn apply(&mut self, c: Ticket) -> Result<(), Reject> {
        let seat = c.seat as usize;
        let id = self.actor(c.seat);
        let t = self.tick();
        if self.s.epoch[seat] != c.epoch {
            return Err(Reject::WrongSeat);
        }
        if let Some(target) = c.kind.target() {
            self.validate_target(c.seat, target, matches!(c.kind, CommandKind::Attack(_)))?;
        }
        match c.kind {
            CommandKind::Hold => return Ok(()),
            CommandKind::Buy(item) => return self.trade(seat, Some(item), 0),
            CommandKind::Sell(slot) => return self.trade(seat, None, slot),
            CommandKind::UseItem { slot, point } => return self.use_item(seat, slot, point),
            CommandKind::Learn(slot) => {
                let i = slot.index();
                let h = &mut self.s.heroes[seat];
                if h.skill_points == 0 {
                    return Err(Reject::NoSkillPoint);
                }
                let cap = if i == 3 {
                    u8::from(h.level >= 6) + u8::from(h.level >= 11) + u8::from(h.level >= 16)
                } else {
                    h.level.div_ceil(2).min(5)
                };
                if h.rank[i] >= cap {
                    return Err(Reject::Unavailable);
                }
                h.rank[i] += 1;
                if h.champion == Champion::Vi && slot == Slot::E && h.rank[i] == 1 {
                    h.e_charges = self
                        .rules
                        .spell(h.champion, Slot::E)
                        .unwrap()
                        .stat("charges", 1) as u8;
                }
                if h.champion == Champion::Ashe && slot == Slot::E && h.rank[i] == 1 {
                    h.e_charges = 1;
                    h.e_next = t + at(self
                        .rules
                        .spell(Champion::Ashe, Slot::E)
                        .unwrap()
                        .stat("recharge", 1));
                }
                h.skill_points -= 1;
                self.emit(EventKind::Learned(slot), id, None, 0.);
                return Ok(());
            }
            _ => {}
        }
        let actor = &self.s.units[id];
        if !actor.alive() {
            return Err(Reject::Dead);
        }
        if t < actor.stunned {
            return Err(Reject::Disabled);
        }
        if self.s.heroes[seat].cast.is_some() {
            return Err(Reject::Disabled);
        }
        if matches!(c.kind, CommandKind::Cast { .. }) && actor.silence > t {
            return Err(Reject::Disabled);
        }
        if self.s.heroes[seat].runtime.alpha.is_some() {
            if let CommandKind::Move(p) = c.kind {
                let a = self.s.heroes[seat].runtime.alpha.as_mut().unwrap();
                if let Some(target) = self.s.units.get(a.primary) {
                    a.direction = Some((p - target.pos).unit())
                }
                return Ok(());
            }
            if !matches!(
                c.kind,
                CommandKind::Cast {
                    slot: Slot::E | Slot::R,
                    ..
                }
            ) {
                return Err(Reject::Disabled);
            }
        }
        if self.s.heroes[seat].runtime.meditation.is_some() {
            self.end_meditation(seat)
        }
        let order = match c.kind {
            CommandKind::Ward(_)
            | CommandKind::Flash(_)
            | CommandKind::Smite(_)
            | CommandKind::Heal(_) => return self.summoner(seat, c.kind),
            CommandKind::Stop => Order::Idle,
            CommandKind::Move(p) => Order::Move(p),
            CommandKind::AttackMove(p) => Order::AttackMove(p),
            CommandKind::Attack(target) => Order::Attack(target),
            CommandKind::Recall => Order::Idle,
            CommandKind::Cast {
                slot,
                point,
                target,
            } => return self.cast(seat, slot, point, target),
            _ => unreachable!(),
        };
        if c.kind == CommandKind::Recall && self.s.heroes[seat].recall_until != 0 {
            return Err(Reject::Unavailable);
        }
        let actor = &mut self.s.units[id];
        let empowered = (self.s.heroes[seat].champion == Champion::Garen
            && self.s.heroes[seat].q_until > t)
            || self.s.heroes[seat]
                .runtime
                .empowered
                .is_some_and(|(_, until)| until > t);
        if let Some(s) = actor.swing
            && !empowered
            && order != actor.order
            && order != Order::Attack(s.target)
            && s.finish > t + 2
        {
            actor.swing = None;
            actor.attacks_at = t
        }
        actor.order = order;
        let hero = &mut self.s.heroes[seat];
        if c.kind == CommandKind::Recall {
            hero.recall_until =
                t + self.rules.general.recall_ticks / if hero.buffs.baron > t { 2 } else { 1 };
            self.emit(EventKind::Recall, id, None, 0.);
        } else if hero.recall_until != 0 {
            hero.recall_until = 0;
            self.emit(EventKind::Interrupted, id, None, 0.);
        }
        Ok(())
    }
    pub(crate) fn upkeep(&mut self) -> bool {
        let mut moved = false;
        self.upkeep_kits();
        self.crest_effects();
        self.soul_timers();
        let t = self.s.tick;
        for i in 0..SEATS {
            let h = &mut self.s.heroes[i];
            let u = &mut self.s.units[h.id];
            if t >= self.rules.general.passive_from
                && (t - self.rules.general.passive_from)
                    .is_multiple_of(self.rules.general.passive_every)
            {
                h.gold += self.rules.general.passive_gold
            }
            if h.respawn_tick != 0 && t >= h.respawn_tick {
                h.respawn_tick = 0;
                h.travel = crate::travel::Travel {
                    buff: true,
                    respawn: true,
                    ..Default::default()
                };
                u.hp = u.max_hp;
                u.shield = 0.;
                u.stone = 0.;
                u.overheal = 0.;
                u.wounds = 0;
                u.shield_until = 0;
                u.magic_shield = 0.;
                u.magic_until = 0;
                u.untargetable = 0;
                u.root = 0;
                u.silence = 0;
                u.stunned = 0;
                u.pushed = None;
                u.charm = None;
                u.fear = None;
                u.immune_until = 0;
                u.slow_until = 0;
                u.haste_until = 0;
                u.slow_immune = 0;
                u.ghost = 0;
                h.mana = h.max_mana;
                u.pos = h.home;
                moved = true;
                u.previous = h.home;
                u.path = Default::default();
                u.life += 1;
                u.attacks_at = t;
                let id = h.id;
                self.refresh_stats(i);
                self.emit(EventKind::Respawn, id, None, 0.);
                continue;
            }
            if !u.alive() {
                continue;
            }
            if h.recall_until != 0 && t >= h.recall_until {
                h.recall_until = 0;
                h.travel = crate::travel::Travel {
                    buff: true,
                    ..Default::default()
                };
                u.pos = h.home;
                moved = true;
                u.previous = h.home;
                u.path = Default::default();
                let id = h.id;
                self.emit(EventKind::Returned, id, None, 0.);
                continue;
            }
            if t > 0 && t.is_multiple_of(30) {
                let k = &self.rules.champions[h.champion as usize];
                let g = self.rules.general.growth(h.level);
                u.hp = (u.hp + u.healing(t) * (k.hp5 + k.hp5_up * g) / 10.).min(u.max_hp);
                h.mana =
                    (h.mana + (k.mp5 + k.mp5_up * g) * (1. + h.mana_regen) / 10.).min(h.max_mana);
            }
            if t.is_multiple_of(15)
                && u.pos.distance(h.home) < self.rules.lane.assumptions.shop_radius
            {
                u.hp = (u.hp + u.max_hp * 0.02).min(u.max_hp);
                h.mana = (h.mana + h.max_mana * 0.025).min(h.max_mana)
            }
        }
        self.travel_upkeep();
        moved
    }
}
