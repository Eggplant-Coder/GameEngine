use crate::{
    definitions::{Recipient, Trigger::*},
    state::*,
    *,
};

#[derive(Default)]
struct EquipmentStats {
    minion: f64,
    blade: f64,
    plated: f64,
    thorns: f64,
    on_hit: f64,
}

fn stat(r: &Rules, h: &Hero, key: &str) -> f64 {
    h.items
        .iter()
        .filter_map(|k| r.items.get(k)?.stats.get(key))
        .sum()
}
impl World {
    pub(crate) fn refresh_stats(&mut self, i: usize) {
        let r = &self.rules;
        let h = &mut self.s.heroes[i];
        let t = self.s.tick;
        let u = &mut self.s.units[h.id];
        let def = &r.champions[h.champion as usize];
        let growth = r.general.growth(h.level);
        let old_max = u.max_hp;
        let old_mana = h.max_mana;
        h.ap = stat(r, h, "ap");
        if h.permanent_stacks > 0
            && let Some(passive) = r.try_passive(h.champion)
        {
            for rule in passive.matching(&[Trigger::OnStats]) {
                if matches!(
                    rule.basic_effects[0],
                    BasicEffect::ModifyStat {
                        stat: StatChange::AbilityPower,
                        ..
                    }
                ) {
                    h.ap += rule.stat(h.level) * f64::from(h.permanent_stacks);
                }
            }
        }
        h.bonus_ad = stat(r, h, "ad");
        if h.champion == Champion::Darius && h.runtime.expires > t {
            h.bonus_ad += r
                .passive(h.champion)
                .effect(Trigger::OnFullBleedOrExecution)
                .stat(h.level)
        }
        if h.buffs.baron > t {
            h.ap += r.jungle.baron_ap[h.buffs.baron_level];
            h.bonus_ad += r.jungle.baron_ad[h.buffs.baron_level]
        }
        h.ap *= 1. + stat(r, h, "ap_ratio");
        if !h.items.contains(&3072) {
            u.overheal = 0.
        }
        h.gear.crit = stat(r, h, "crit").min(1.);
        h.gear.crit_bonus = stat(r, h, "crit_bonus");
        h.gear.magic_pen = stat(r, h, "magic_pen");
        h.gear.armor_pen = stat(r, h, "armor_pen");
        h.gear.mr_pen = stat(r, h, "pct_magic_pen");
        h.gear.lethality = stat(r, h, "lethality");
        let armor_from_items = stat(r, h, "armor");
        let base_ad = def.ad + def.ad_up * growth;
        // Collapse always-on payloads into the existing hot combat cache.
        // Only recomputed on inventory, level or derived-stat changes.
        let mut gear = EquipmentStats::default();
        for id in h.items.into_iter().filter(|id| *id != 0) {
            let item = &r.items[&id];
            match id {
                1043 => gear.on_hit += item.effect(OnHit).damage(Inputs::default()),
                1054 | 1056 => {
                    gear.minion += item
                        .effect_for(OnHit, Recipient::Minion)
                        .damage(Inputs::default())
                }
                3047 => gear.plated += item.effect(OnHitReceived).stat(1),
                3053 => h.bonus_ad += base_ad * item.effect(OnStats).stat(1),
                3057 | 3078 => gear.blade += item.effect(OnCast).amount().base_ad,
                3075 | 3076 => {
                    gear.thorns += item.effect(OnHitReceived).damage(Inputs {
                        bonus_armor: armor_from_items,
                        ..Default::default()
                    })
                }
                _ => {}
            }
        }
        h.gear.minion = gear.minion;
        h.gear.blade = gear.blade;
        h.gear.plated = gear.plated;
        h.gear.haste = stat(r, h, "haste");
        h.gear.summoner_haste = stat(r, h, "summoner_haste");
        h.gear.thorns = gear.thorns;
        u.item_tenacity = stat(r, h, "tenacity");
        u.pass_through = stat(r, h, "ghost") > 0.;
        let form = h.runtime.form.unwrap_or_default();
        if h.runtime.form.is_some() {
            u.radius = def.radius * (1. + form.size);
        }
        h.bonus_hp = stat(r, h, "hp") + form.hp;
        h.item_as = stat(r, h, "attack_speed");
        h.on_hit = gear.on_hit;
        h.lifesteal = stat(r, h, "lifesteal");
        h.omnivamp = stat(r, h, "omnivamp");
        h.mana_regen = stat(r, h, "mana_regen");
        u.max_hp = def.hp + def.hp_up * growth + h.bonus_hp;
        h.max_mana = if def.mana > 0. {
            def.mana + def.mana_up * growth + stat(r, h, "mana")
        } else {
            0.
        };
        // Stress fixtures retain the setup health and mana during stat refreshes.
        if matches!(self.s.cfg.map, MapKind::Barrage | MapKind::Teamfight) {
            u.max_hp = crate::scenes::DUMMY_HEALTH;
            if h.max_mana > 0. {
                h.max_mana = crate::scenes::DUMMY_MANA
            }
        }
        if u.alive() {
            u.hp = (u.hp + u.max_hp - old_max).clamp(1., u.max_hp);
        }
        h.mana = (h.mana + h.max_mana - old_mana).clamp(0., h.max_mana);
        u.ad = def.ad + def.ad_up * growth + h.bonus_ad;
        u.ms = (def.ms + stat(r, h, "ms")) * (1. + stat(r, h, "ms_percent"));
        let passive = if h.champion == Champion::Garen {
            h.courage as f64
                * r.spell(h.champion, Slot::W)
                    .unwrap()
                    .effect(Trigger::OnKill)
                    .modifier(StatChange::FlatArmor, 1)
        } else {
            0.
        };
        u.armor = def.armor + def.armor_up * growth + armor_from_items + passive;
        u.range = def.range + form.range;
        u.armor += form.armor;
        if let Some(p) = r.try_passive(h.champion) {
            if let Some(bonus) = p.passive_lifesteal(h.level) {
                h.lifesteal += bonus;
            } else {
                for rule in p.listeners(None, &[OnStats]) {
                    for op in &rule.basic_effects {
                        if let BasicEffect::ModifyStat {
                            stat: StatChange::RangeBonus,
                            values,
                            scaling: Some(scale),
                        } = op
                        {
                            let tier = scale
                                .levels
                                .partition_point(|n| *n <= h.level)
                                .saturating_sub(1);
                            u.range += values[tier];
                        }
                        if matches!(
                            op,
                            BasicEffect::Control {
                                kind: ControlKind::Ghost,
                                ..
                            }
                        ) {
                            u.pass_through = true
                        }
                    }
                }
            }
        }
        for slot in Slot::ALL {
            let rank = h.rank[slot.index()];
            if rank == 0 {
                continue;
            }
            let Some(a) = r.spell(h.champion, slot) else {
                continue;
            };
            for rule in a.listeners(None, &[OnStats]) {
                for op in &rule.basic_effects {
                    if let BasicEffect::ModifyStat {
                        stat: StatChange::Armor,
                        scaling: Some(s),
                        ..
                    } = op
                    {
                        let personal = self.s.effects.personal_shield(h.id, u, t);
                        let multiplier = if personal {
                            s.when_shielded_multiplier.unwrap_or(1.)
                        } else {
                            1.
                        };
                        u.armor *= 1. + rule.modifier(StatChange::Armor, rank) * multiplier;
                    }
                }
            }
        }
        let passive_mr = if h.champion == Champion::Garen {
            f64::from(h.courage)
                * r.spell(h.champion, Slot::W)
                    .unwrap()
                    .effect(Trigger::OnKill)
                    .modifier(StatChange::FlatMagicResistance, 1)
        } else {
            passive
        };
        u.mr = def.mr + def.mr_up * growth + stat(r, h, "mr") + passive_mr + form.mr;
        if h.items.contains(&4401)
            && h.gear.spirits >= r.items[&4401].effect(OnDamageReceived).limit()
        {
            let effect = r.items[&4401].effect(OnMaxStacks);
            u.mr += effect.modifier(StatChange::MagicResist, 1);
            u.ms += effect.modifier(StatChange::MoveSpeed, 1) * def.ms;
        }
        u.attack_speed =
            def.base_as + def.as_ratio * (def.as_up * growth + h.item_as + u.bonus_attack_speed);
        if let Some(b) = &self.s.battle {
            let stacks = b.jungle.drakes[u.team.side()];
            let souls = &r.objectives.souls;
            h.buffs.soul = (stacks.iter().sum::<u8>() >= souls.soul_stacks as u8)
                .then_some(b.jungle.elements[2]);
            u.slow_resist = stacks[3] as f64 * souls.cloud_stack;
            u.item_tenacity =
                1. - (1. - u.item_tenacity) * (1. - stacks[5] as f64 * souls.chem_stack);
            let infernal = 1. + 0.03 * stacks[0] as f64;
            let mountain = 1. + 0.05 * stacks[1] as f64;
            h.ap *= infernal;
            h.bonus_ad += u.ad * (infernal - 1.);
            u.ad *= infernal;
            u.armor *= mountain;
            u.mr *= mountain;
            u.attack_speed += def.as_ratio * 0.05 * stacks[4] as f64;
        }
        if h.champion == Champion::MasterYi && h.runtime.ultimate > t {
            u.attack_speed += def.as_ratio
                * r.spell(h.champion, Slot::R)
                    .unwrap()
                    .modifier(StatChange::AttackSpeed, h.rank[3]);
        }
        if h.champion == Champion::Vi && h.runtime.expires > t {
            u.attack_speed += def.as_ratio
                * r.spell(h.champion, Slot::W)
                    .unwrap()
                    .modifier(StatChange::AttackSpeed, h.rank[1])
        }
        if h.champion == Champion::Ezreal {
            u.attack_speed += def.as_ratio
                * h.runtime.stacks as f64
                * r.passive(h.champion).modifier(StatChange::AttackSpeed, 1)
        }
        if h.champion == Champion::Leona && h.runtime.guard > t {
            let w = r.spell(h.champion, Slot::W).unwrap();
            let base = w.modifier(StatChange::Resistances, h.rank[1]);
            let ratio = w.modifier(StatChange::BonusResistRatio, 1);
            u.armor += base + ratio * (u.armor - def.armor - def.armor_up * growth);
            u.mr += base + ratio * (u.mr - def.mr - def.mr_up * growth);
        }
        if h.champion == Champion::Ashe && h.q_until > t {
            u.attack_speed += def.as_ratio
                * r.spell(h.champion, Slot::Q)
                    .unwrap()
                    .modifier(StatChange::AttackSpeed, h.rank[0])
        }
        u.attack_speed = (u.attack_speed * (1. - u.cripple)).min(3.003);
        u.windup =
            def.windup * ((1. - def.windup_mod) / def.base_as + def.windup_mod / u.attack_speed);
    }
    // The stairs belong to the team platform, independent of the offset
    // used to spread teammates out when they spawn or recall.
    pub(crate) fn in_fountain(&self, i: usize) -> bool {
        let hero = &self.s.heroes[i];
        let unit = &self.s.units[hero.id];
        let center = if self.s.cfg.map == MapKind::Fixture {
            hero.home
        } else {
            rift().geo.spawns[unit.team.side()]
        };
        let radius = self.rules.lane.assumptions.shop_radius;
        (unit.pos - center).len2() <= radius * radius
    }

    pub(crate) fn can_trade(&self, i: usize) -> bool {
        !self.s.units[self.s.heroes[i].id].alive() || self.in_fountain(i)
    }

    pub(crate) fn trade(&mut self, i: usize, buy: Option<u16>, slot: u8) -> Result<(), Reject> {
        if !self.can_trade(i) {
            return Err(Reject::OutOfRange);
        }
        let hero = &self.s.heroes[i];
        let id = hero.id;
        let mut items = hero.items;
        let r = &self.rules;
        let (item, change, kind) = if let Some(number) = buy {
            let item = r.items.get(&number).ok_or(Reject::UnknownItem)?;
            let price = item.consume(r, &mut items);
            if item.number("jungle") > 0. && (!matches!(i, 2 | 7) || hero.gear.jungle != 0) {
                return Err(Reject::Unavailable);
            }
            if number == 2055 && items.iter().filter(|&&n| n == number).count() >= 2 {
                return Err(Reject::Full);
            }
            if !item.group.is_empty()
                && items
                    .iter()
                    .any(|k| *k != 0 && r.items[k].group == item.group)
            {
                return Err(Reject::Unavailable);
            }
            if number == 2003 && items.iter().filter(|&&k| k == number).count() >= 5 {
                return Err(Reject::Full);
            }
            if hero.gold + 1e-8 < price {
                return Err(Reject::InsufficientGold);
            }
            let free = items.iter_mut().find(|x| **x == 0).ok_or(Reject::Full)?;
            *free = number;
            (number, -price, EventKind::Purchase)
        } else {
            let cell = items.get_mut(slot as usize).ok_or(Reject::UnknownItem)?;
            let sold = r.items.get(cell).ok_or(Reject::UnknownItem)?;
            if sold.sell == 0. {
                return Err(Reject::Unavailable);
            }
            *cell = 0;
            (sold.id, sold.sell, EventKind::Sale)
        };
        if buy.is_some()
            && r.items[&item].effects.iter().any(|e| {
                e.listens(OnPurchase) && matches!(e.basic_effects[0], BasicEffect::BindCompanion {})
            })
        {
            self.s.heroes[i].gear.jungle = item;
            self.s.heroes[i].gear.next_treat_ms =
                elapsed_ms(self.s.tick).max(r.jungle.progress_rule().first_ms);
        }
        self.s.heroes[i].items = items;
        self.s.heroes[i].gold = (self.s.heroes[i].gold + change).max(0.);
        self.refresh_stats(i);
        self.emit(kind, id, None, item as f64);
        Ok(())
    }
}

pub(crate) fn respawn(g: &General, level: u8, tick: u32) -> u32 {
    let half_minutes = elapsed_ms(tick).div_ceil(30_000);
    let bonus = half_minutes.saturating_sub(30).min(30) as f64 * 0.00425
        + half_minutes.saturating_sub(60).min(30) as f64 * 0.003
        + half_minutes.saturating_sub(90).min(20) as f64 * 0.0145;
    at(g.death[level.min(18) as usize - 1] * (1. + bonus.min(0.5)))
}

impl World {
    pub(crate) fn grant(&mut self, i: usize, gold: f64, xp: f64) {
        let h = &mut self.s.heroes[i];
        let id = h.id;
        h.gold += gold;
        h.xp += xp;
        let start = h.level;
        let r = &self.rules.general;
        while h.level < 18 {
            let need = r.xp_start + (h.level - 1) as f64 * r.xp_step;
            if h.xp < need {
                break;
            }
            h.xp -= need;
            h.level += 1;
            h.skill_points += 1;
        }
        let end = h.level;
        if gold > 0. {
            self.emit(EventKind::Gold, id, None, gold)
        }
        if end > start {
            self.refresh_stats(i);
            self.emit(EventKind::Level, id, None, end as f64)
        }
    }
}

impl World {
    pub(crate) fn score_champion(&mut self, v: usize) {
        let t = self.tick();
        let h = &self.s.heroes[v];
        let r = &self.rules.general;
        let pos = self.s.units[h.id].pos;
        let level = h.level;
        let mut assists = 0u32;
        let mut xp = 0u32;
        for (i, other) in self.s.heroes.iter().enumerate() {
            if Team::of(i as u8) == Team::of(v as u8) {
                continue;
            }
            if h.contributors[i].is_some_and(|at| t.saturating_sub(at) <= ms(r.kill_window_ms)) {
                assists |= 1 << i;
                xp |= 1 << i
            } else if self.s.units[other.id].alive()
                && pos.distance(self.s.units[other.id].pos) <= r.kill_xp_radius
            {
                xp |= 1 << i
            }
        }
        let binary = |k: u8| 1u32 << k;
        let killer = h.last_player.filter(|&k| assists & binary(k) != 0);
        let idx = level.min(18) as usize - 1;
        let bounty = r.bounty[idx];
        let bonus = if !self.s.first_blood {
            r.first_blood
        } else {
            0.
        };
        let pool = if xp.count_ones() > 1 {
            r.xp_team[idx]
        } else {
            r.xp_solo[idx]
        };
        let base_xp = pool / (xp.count_ones().max(1) as f64);
        if let Some(k) = killer {
            assists &= !binary(k);
            self.s.heroes[k as usize].kills += 1;
            self.s.first_blood = true;
        }
        let assist = bounty * r.assist_frac / assists.count_ones().max(1) as f64;
        let contributions = self.s.heroes[v].contributors;
        for (i, record) in contributions.iter().enumerate() {
            if record.is_some_and(|when| t - when <= ms(self.rules.general.kill_window_ms)) {
                self.gain_stacks(i, None, Trigger::OnTakedown, false);
                self.yi_takedown(i)
            }
            if let Some(when) = record
                && let Some(passive) = self.rules.try_passive(self.s.heroes[i].champion)
                && passive.collects_fragments()
                && t - *when <= at(passive.stat("window", 1))
            {
                self.essence(i, true);
            }
        }
        self.s.heroes[v].last_player = None;
        self.s.heroes[v].contributors.fill(None);
        for i in 0..SEATS {
            if xp & (1 << i) == 0 {
                continue;
            }
            let gold = if Some(i as u8) == killer {
                bounty + bonus
            } else if assists & (1 << i) != 0 {
                self.s.heroes[i].assists += 1;
                assist
            } else {
                0.
            };
            let delta = level as i32 - self.s.heroes[i].level as i32;
            let scale =
                (1. + delta.signum() as f64 * (delta.abs() - 1).max(0) as f64 * 0.20).max(0.40);
            self.grant(i, gold, base_xp * scale);
        }
    }
}
