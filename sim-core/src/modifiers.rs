//! Data-driven spell costs, stat sources and defender hooks. Read-only
//! calculations take the same inputs as the current batch. No hook commits
//! damage or recursively calls another combat system.
use crate::{
    combat::Impact,
    definitions::{Recipient, ShieldKind},
    resolution::Applied,
    state::Unit,
    *,
};

impl Ability {
    pub(crate) fn tier(&self, level: u8) -> u8 {
        self.stats.get("cd_levels").map_or(1, |levels| {
            levels.partition_point(|&n| n <= f64::from(level)).max(1) as u8
        })
    }
    pub(crate) fn active_cost(&self, stacks: u8, rank: u8) -> f64 {
        let mut cost = self.mana(rank);
        for op in self
            .listeners(None, &[Trigger::OnCast])
            .flat_map(|e| &e.basic_effects)
        {
            if let BasicEffect::StackScaledManaCost {
                cost_by_stack,
                replaces_base_cost,
                ..
            } = op
            {
                let value = cost_by_stack[(stacks as usize).min(cost_by_stack.len() - 1)];
                cost = if *replaces_base_cost {
                    value
                } else {
                    cost + value
                };
            }
        }
        cost
    }
}

impl World {
    pub(crate) fn threshold_shield(&self, u: &Unit) -> Option<(f64, f64)> {
        let h = &self.s.heroes[u.seat? as usize];
        if h.passive_until > self.tick() {
            return None;
        }
        let passive = self.rules.try_passive(h.champion)?;
        let rule = passive.listeners(None, &[Trigger::BeforeDamage]).next()?;
        let threshold = rule.conditions.iter().find_map(|c| match c {
            Condition::CrossesHealthThreshold(v) => Some(*v),
            _ => None,
        })?;
        let BasicEffect::Shield {
            amount,
            kind: ShieldKind::All,
        } = &rule.basic_effects[0]
        else {
            return None;
        };
        Some((
            threshold,
            amount.eval(Inputs {
                max_mana: h.max_mana,
                owner_max_hp: u.max_hp,
                ..Default::default()
            }),
        ))
    }

    pub(crate) fn incoming_modifiers(&self, i: usize, school: DamageType, mut raw: f64) -> f64 {
        let hero = &self.s.heroes[i];
        if school == DamageType::Magic
            && let Some(passive) = self.rules.try_passive(hero.champion)
        {
            for e in passive.listeners(None, &[Trigger::OnStats]) {
                for op in &e.basic_effects {
                    if let BasicEffect::ModifyStat {
                        stat: StatChange::MagicDamageReduction,
                        values,
                        ..
                    } = op
                    {
                        raw *= 1. - values[0];
                    }
                }
            }
        }
        let ch = &self.rules.champions[hero.champion as usize];
        let u = &self.s.units[hero.id];
        for slot in Slot::ALL {
            let rank = hero.rank[slot.index()];
            if rank == 0 {
                continue;
            }
            let Some(a) = self.rules.spell(hero.champion, slot) else {
                continue;
            };
            for rule in a.listeners(None, &[Trigger::BeforeDamage]) {
                if let BasicEffect::ReduceDamage {
                    damage_type,
                    amount,
                    max_damage_fraction,
                    pre_mitigation: true,
                } = &rule.basic_effects[0]
                    && DamageType::from(*damage_type) == school
                {
                    let growth = self.rules.general.growth(hero.level);
                    let reduction = amount.eval(Inputs {
                        rank,
                        bonus_armor: (u.armor - ch.armor - ch.armor_up * growth).max(0.),
                        bonus_mr: (u.mr - ch.mr - ch.mr_up * growth).max(0.),
                        ..Default::default()
                    });
                    raw -= reduction.min(raw * max_damage_fraction)
                }
            }
        }
        raw
    }

    pub(crate) fn on_defense_contact(&mut self, h: &Impact, e: &Applied) {
        let Some(seat) = self.s.units[e.target].seat else {
            return;
        };
        let hero = &mut self.s.heroes[seat as usize];
        if e.loss > 0.
            && let Some(p) = self.rules.try_passive(hero.champion)
            && p.listeners(None, &[Trigger::OnDamageReceived]).any(|d| {
                matches!(
                    d.basic_effects[0],
                    BasicEffect::RestartCooldown {
                        starts_if_health_damage: true
                    }
                )
            })
        {
            hero.passive_until = self.s.tick + p.cooldown(p.tier(hero.level))
        }
        if !matches!(h.tag, AttackTag::Basic | AttackTag::Echo) {
            return;
        }
        for slot in Slot::ALL {
            let k = slot.index();
            if hero.rank[k] == 0 || hero.ready[k] <= self.s.tick {
                continue;
            }
            let Some(a) = self.rules.spell(hero.champion, slot) else {
                continue;
            };
            for rule in a.listeners(None, &[Trigger::OnHitReceived]) {
                if let BasicEffect::CooldownRefund { flat_ms, .. } = rule.basic_effects[0] {
                    hero.ready[k] = hero.ready[k].saturating_sub(ms(flat_ms)).max(self.s.tick);
                }
            }
        }
    }

    pub(crate) fn ready_shields(&mut self) {
        let t = self.tick();
        for i in 0..SEATS {
            let h = &self.s.heroes[i];
            let u = &mut self.s.units[h.id];
            if !u.alive() || h.passive_until > t {
                continue;
            }
            let Some(p) = self.rules.try_passive(h.champion) else {
                continue;
            };
            let Some(d) = p.listeners(None, &[Trigger::OnCooldownReady]).next() else {
                continue;
            };
            if self.s.effects.personal_shield(h.id, u, t) {
                continue;
            }
            if let BasicEffect::Shield {
                kind: ShieldKind::All,
                amount,
            } = &d.basic_effects[0]
            {
                let value = amount.eval(Inputs {
                    owner_max_hp: u.max_hp,
                    ..Default::default()
                });
                self.s
                    .effects
                    .apply(h.id, u, h.id, t, Status::Shield, u32::MAX, value);
                self.refresh_stats(i);
            }
        }
    }

    pub(crate) fn nearby_cast(&mut self, caster: usize, slot: Slot) {
        let source = &self.s.heroes[caster];
        let unit = &self.s.units[source.id];
        let t = self.tick();
        if unit.untargetable > t {
            return;
        }
        let position = unit.pos;
        let Some(cast) = self.rules.spell(source.champion, slot) else {
            return;
        };
        if cast
            .effects
            .iter()
            .any(|e| matches!(e.basic_effects[0], BasicEffect::Toggle { .. }))
        {
            return;
        }
        for (seat, h) in self.s.heroes.iter_mut().enumerate() {
            let u = &self.s.units[h.id];
            if !u.alive() {
                continue;
            }
            for slot in Slot::ALL {
                let index = slot.index();
                if h.rank[index] == 0 || h.ready[index] <= t {
                    continue;
                }
                let Some(a) = self.rules.spell(h.champion, slot) else {
                    continue;
                };
                for r in a.listeners(None, &[Trigger::OnCast]) {
                    if let [
                        Condition::NearbyCast {
                            radius,
                            includes_caster,
                            ..
                        },
                    ] = r.conditions.as_slice()
                        && (*includes_caster || seat != caster)
                        && position.distance(u.pos) <= *radius
                        && let BasicEffect::CooldownRefund { flat_ms, .. } = r.basic_effects[0]
                    {
                        h.ready[index] = h.ready[index].saturating_sub(ms(flat_ms)).max(t)
                    }
                }
            }
        }
    }
    pub(crate) fn accepted_cast_effects(&mut self, i: usize, slot: Slot, target: Option<EntityId>) {
        self.nearby_cast(i, slot);
        let t = self.tick();
        let hero = &self.s.heroes[i];
        let champ = hero.champion;
        let owner = hero.id;
        let rank = hero.rank[slot.index()];
        let source = &self.s.units[owner];
        let inputs = Inputs {
            rank,
            ap: hero.ap,
            owner_max_hp: source.max_hp,
            max_mana: hero.max_mana,
            ..Default::default()
        };
        if let Some(p) = self.rules.try_passive(champ)
            && hero.passive_until <= t
            && let Some(rule) = p
                .listeners(None, &[Trigger::OnCast])
                .find(|r| r.conditions.contains(&Condition::AbilityActivation))
            && let BasicEffect::Heal { amount, .. } = &rule.basic_effects[0]
        {
            let u = &mut self.s.units[owner];
            u.hp = (u.hp + u.healing(t) * amount.eval(inputs)).min(u.max_hp);
            self.s.heroes[i].passive_until = t + p.cooldown(p.tier(self.s.heroes[i].level));
        }
        let a = self.rules.spell(champ, slot).unwrap();
        for rule in a.listeners(None, &[Trigger::OnCast]) {
            match &rule.basic_effects[0] {
                BasicEffect::Shield {
                    kind: ShieldKind::Magic,
                    amount,
                } if rule.target == Recipient::Owner => {
                    let u = &mut self.s.units[owner];
                    self.s.effects.apply(
                        owner,
                        u,
                        owner,
                        t,
                        Status::MagicOnly,
                        t + rule.duration_at(rank),
                        amount.eval(inputs),
                    )
                }
                BasicEffect::Heal { amount, policy } => {
                    let valid = |id| match rule.target {
                        Recipient::AllyHero => Some(id) == target,
                        Recipient::AlliedHeroes => true,
                        Recipient::Owner => id == owner,
                        _ => false,
                    };
                    for other in &self.s.heroes {
                        let u = &mut self.s.units[other.id];
                        if !u.alive() || u.team != Team::of(i as u8) || !valid(other.id) {
                            continue;
                        }
                        let boost = policy
                            .as_ref()
                            .and_then(|p| p.low_health_threshold.zip(p.low_health_multiplier))
                            .filter(|(fraction, _)| u.hp < u.max_hp * fraction)
                            .map_or(1., |(_, multiplier)| multiplier);
                        u.hp = (u.hp + amount.eval(inputs) * boost * u.healing(t)).min(u.max_hp)
                    }
                }
                _ => {}
            }
        }
    }
}
