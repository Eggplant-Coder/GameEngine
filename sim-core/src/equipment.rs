//! Inventory operations, active items and passive attack hooks. Prices
//! and modifiers live in the compiled content table.
use crate::{
    combat::{AttackTag, DamageType, Impact},
    resolution::Applied,
    state::*,
    trinkets::Ward,
    *,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Gear {
    pub ready: BTreeMap<u16, u32>,
    pub crit: f64,
    pub deck: u8,
    pub chance: u8,
    pub wins: u8,
    pub armor_pen: f64,
    pub mr_pen: f64,
    pub lethality: f64,
    pub last_magic: u32,
    pub spirits: u8,
    pub steady_until: u32,
    pub madness_start: Option<u32>,
    pub crit_bonus: f64,
    pub magic_pen: f64,
    pub charged: u32,
    pub blade: f64,
    pub blade_ready: u32,
    pub plated: f64,
    pub minion: f64,
    pub haste: f64,
    pub summoner_haste: f64,
    pub thorns: f64,
    pub stasis: u32,
    pub kraken: u8,
    pub kraken_until: u32,
    pub immolate: u32,
    pub drain: u32,
    pub movement: u32,
    pub amount: f64,
    pub damaged: u32,
    pub spent_armguard: bool,
    pub jungle: u16,
    pub treats: u8,
    pub bonus_treats: u8,
    pub next_treat_ms: u32,
    pub meal: u32,
    pub monster_next_ms: u32,
    pub pet_until: u32,
    pub embers: u8,
    pub mist: Option<(EntityId, u32, u8)>,
    pub moon: Option<(EntityId, u32)>,
}
impl Item {
    pub(crate) fn number(&self, k: &str) -> f64 {
        self.stats.get(k).copied().unwrap_or_default()
    }
    /// Debit the closest completed sub-recipes on a private six-slot copy.
    pub(crate) fn consume(&self, r: &Rules, items: &mut [u16; 6]) -> f64 {
        let mut price = self.cost;
        for part in &self.recipe {
            let component = &r.items[part];
            if let Some(cell) = items.iter_mut().find(|id| **id == *part) {
                *cell = 0;
                price -= component.cost;
            } else {
                price -= component.cost - component.consume(r, items);
            }
        }
        price.max(0.)
    }
}
impl effects::SharedStackRule {
    // Validated when compiling and loading the catalog. No per-hit string lookup.
    pub fn carve(items: &[Item]) -> Self {
        let d = items
            .iter()
            .find(|item| item.id == catalog::BLACK_CLEAVER)
            .expect("validated Black Cleaver");
        let def = d.effect(Trigger::OnPhysicalDamage);
        Self {
            kind: Status::Carve,
            limit: def.limit(),
            duration: def.duration(),
            per_stack: def.stat(1),
        }
    }
}
impl Gear {
    pub fn active_until(&self, item: u16) -> u32 {
        self.ready.get(&item).copied().unwrap_or(0)
    }
}
impl World {
    pub(crate) fn use_item(&mut self, i: usize, slot: u8, point: Point) -> Result<(), Reject> {
        let h = &self.s.heroes[i];
        let id = h.id;
        let u = &self.s.units[id];
        let team = u.team;
        let pos = u.pos;
        let t = self.s.tick;
        if !u.alive() {
            return Err(Reject::Dead);
        }
        if u.stunned > t || u.untargetable > t || h.cast.is_some() {
            return Err(Reject::Disabled);
        }
        let number = *h.items.get(slot as usize).ok_or(Reject::UnknownItem)?;
        let item = self.rules.items.get(&number).ok_or(Reject::UnknownItem)?;
        let value = |k| item.number(k);
        if h.gear.active_until(number) > t {
            return Err(Reject::Cooldown);
        }
        let until = t + at(value("cooldown"));
        match number {
            2003 => {
                self.s
                    .effects
                    .use_regeneration(i, t, item.effect(Trigger::OnUse));
                self.s.heroes[i].items[slot as usize] = 0;
            }
            2055 => {
                if self.s.battle.is_none() {
                    return Err(Reject::Unavailable);
                }
                let p = rift().reachable(point, 1., team);
                if pos.distance(point) > value("range") || pos.distance(p) > value("range") {
                    return Err(Reject::OutOfRange);
                }
                let wards = &mut self.s.battle.as_mut().unwrap().jungle.wards;
                if let Some(index) = wards
                    .iter()
                    .position(|w| w.owner == id && w.expires == u32::MAX)
                {
                    self.s.units.remove(wards.remove(index).id);
                }
                self.s.serial += 1;
                let mut ward = Unit::blank(Kind::Ward, team, p, self.s.serial);
                ward.hp = value("hp_ward");
                ward.max_hp = ward.hp;
                ward.owner = Some(id);
                ward.radius = 1.;
                ward.sight = value("sight");
                let key = self.s.units.insert(ward);
                wards.push(Ward {
                    owner: id,
                    id: key,
                    expires: u32::MAX,
                });
                self.s.heroes[i].items[slot as usize] = 0;
                self.rebuild_index();
                self.emit(EventKind::Ward, id, Some(key), 0.)
            }
            3142 => {
                let u = &mut self.s.units[id];
                let melee = u.missile <= 0.;
                let end = t + if melee { sec(6) } else { sec(4) };
                self.s.effects.apply(
                    id,
                    u,
                    id,
                    t,
                    Status::Haste,
                    end,
                    if melee { 0.2 } else { 0.15 },
                );
                u.ghost = u.ghost.max(end);
            }
            3157 | 2420 => {
                let a = &mut self.s.heroes[i];
                if number == 2420 && a.gear.spent_armguard {
                    return Err(Reject::Unavailable);
                }
                if number == 2420 {
                    a.gear.spent_armguard = true
                }
                let end = t + at(value("stasis"));
                let u = &mut self.s.units[id];
                a.gear.stasis = end;
                a.runtime.dash = None;
                self.s
                    .effects
                    .apply(id, u, id, t, Status::Untargetable, end, 0.);
                self.s.effects.apply(id, u, id, t, Status::Stun, end, 0.);
                u.order = Order::Idle;
                u.swing = None;
            }
            3190 => {
                let low = value("shield_low");
                let high = value("shield_high");
                for h in &self.s.heroes {
                    let ally = &mut self.s.units[h.id];
                    if ally.team == team && ally.alive() && ally.pos.distance(pos) <= value("range")
                    {
                        let n = low + (high - low) * h.level.saturating_sub(8) as f64 / 10.;
                        self.s.effects.decaying(
                            h.id,
                            ally,
                            id,
                            t,
                            Status::Shield,
                            n,
                            at(value("duration")),
                        );
                    }
                }
            }
            6631 | 3077 => {
                let ad = u.ad;
                let mut champs = 0;
                let center = pos.towards(point, 1.);
                let mut targets = Vec::new();
                for (key, v) in self.s.units.iter() {
                    if !v.alive()
                        || team == v.team
                        || v.kind.structure()
                        || v.kind == Kind::Ward
                        || v.untargetable > t
                        || center.distance(v.pos) > 450. + v.radius
                    {
                        continue;
                    }
                    targets.push(key);
                }
                targets.sort_unstable();
                for key in targets {
                    let v = &mut self.s.units[key];
                    let mut h = Impact::basic(id, key, ad * value("active"));
                    h.tag = AttackTag::Proc;
                    self.s.magic.immediate.push(h);
                    if number == 6631 {
                        if v.magic_shield <= 0. || v.magic_until <= t {
                            self.s
                                .effects
                                .slow(key, v, id, t, 0.35, sec(3), SlowCurve::Constant)
                        }
                        if v.kind == Kind::Hero {
                            champs += 1
                        }
                    }
                }
                if champs > 0 {
                    let u = &mut self.s.units[id];
                    self.s.effects.apply(
                        id,
                        u,
                        id,
                        t,
                        Status::Haste,
                        t + sec(3),
                        0.35 * champs as f64,
                    );
                }
            }
            _ => return Err(Reject::Unavailable),
        }
        let a = &mut self.s.heroes[i];
        if until > t {
            a.gear.ready.insert(number, until);
        }
        a.recall_until = 0;
        self.emit(EventKind::Item, id, None, number as f64);
        Ok(())
    }
    pub(crate) fn control_vision(&self, team: Team, pos: Point) -> bool {
        self.s.battle.as_ref().is_some_and(|b| {
            b.jungle.wards.iter().any(|w| {
                if w.expires != u32::MAX {
                    return false;
                }
                let a = &self.s.units[w.id];
                a.team == team
                    && a.alive()
                    && (a.pos - pos).len2() <= a.sight * a.sight
                    && rift().sight(a.pos, pos)
            })
        })
    }
    pub(crate) fn item_attack(&self, h: &Impact, hero: &Hero, defender: &Unit) -> f64 {
        let actor = &self.s.units[h.owner];
        let t = self.s.tick;
        let g = &hero.gear;
        let mut n = 0.;
        if g.charged > t && g.blade_ready <= t {
            n += g.blade * (actor.ad - hero.bonus_ad)
        }
        if defender.kind.structure() {
            return n;
        }
        if defender.kind.minion() {
            n += g.minion
        }
        if hero.items.contains(&3153) {
            let pct = self.rules.items[&3153].number(if actor.missile > 0. {
                "mist_ranged"
            } else {
                "mist_melee"
            });
            let amount = pct * defender.hp;
            n += if defender.kind == Kind::Hero {
                amount
            } else {
                amount.min(100.)
            }
        }
        n
    }
    pub(crate) fn item_contact(&mut self, e: &Applied, h: &Impact, bonus: &mut Vec<Impact>) {
        let t = self.s.tick;
        let Some(a) = self.s.units.get(h.owner) else {
            return;
        };
        let v = &self.s.units[h.target];
        let on_hit = matches!(h.tag, AttackTag::Basic | AttackTag::Echo)
            || h.skill.is_some_and(|k| {
                self.rules
                    .spell(k.champion, k.slot)
                    .unwrap()
                    .has(Modifier::OnHit)
            });
        if v.kind == Kind::Ward {
            return;
        }
        if let Some(i) = v.seat {
            let hero = &mut self.s.heroes[i as usize];
            let g = &mut hero.gear;
            if e.loss > 0. {
                g.immolate = t + sec(3);
                g.damaged = t + sec(8)
            }
            if on_hit && g.thorns > 0. && a.alive() && !a.kind.structure() {
                let mut thorn = Impact::spell(h.target, h.owner, g.thorns, DamageType::Magic);
                thorn.at = h.at;
                thorn.tag = AttackTag::Proc;
                bonus.push(thorn);
            }
        }
        let Some(i) = a.seat.map(usize::from) else {
            return;
        };
        let hero = &mut self.s.heroes[i];
        let g = &mut hero.gear;
        if on_hit && g.blade > 0. && g.blade_ready <= t && g.charged > t {
            g.charged = 0;
            g.blade_ready = t + at(1.5)
        }
        if e.loss > 0. {
            g.immolate = t + sec(3);
            if v.kind == Kind::Hero {
                g.drain = t + sec(5)
            }
        }
        if (on_hit && (hero.items.contains(&3078) || hero.items.contains(&3044)))
            || (hero.items.contains(&catalog::BLACK_CLEAVER)
                && h.damage_type == DamageType::Physical)
        {
            g.amount = if hero.items.contains(&3078) || a.missile == 0. {
                20.
            } else {
                10.
            };
            g.movement = t + sec(2);
        }
        if on_hit && hero.items.contains(&6672) {
            if g.kraken_until <= t {
                g.kraken = 0
            }
            if g.kraken == 2 {
                g.kraken = 0;
                let amount = (150. + 5. * hero.level.saturating_sub(8) as f64)
                    * if a.missile > 0. { 0.8 } else { 1. };
                bonus.push(Self::proc(
                    h,
                    amount * (1. + 0.75 * (1. - v.hp / v.max_hp)),
                    DamageType::Physical,
                ));
            } else {
                g.kraken += 1;
                g.kraken_until = t + sec(4)
            }
        }
    }

    pub(crate) fn apply_carve(&mut self, hit: &Impact, entry: &Applied) {
        use crate::catalog::BLACK_CLEAVER;
        let Some(owner) = entry.credited else { return };
        let Some(actor) = self.s.units.get(owner) else {
            return;
        };
        let Some(seat) = actor.seat else { return };
        let victim = &self.s.units[hit.target];
        if victim.kind != Kind::Hero
            || victim.team == actor.team
            || !victim.alive()
            || !self.s.heroes[seat as usize].items.contains(&BLACK_CLEAVER)
        {
            return;
        }
        let t = self.s.tick;
        let basic = matches!(
            hit.tag,
            AttackTag::Basic | AttackTag::Echo | AttackTag::Flurry
        );
        if !basic
            && (entry.loss + entry.absorbed <= 0.
                || !self.s.cast_hits.claim(hit_history::HitKey {
                    source: owner,
                    target: hit.target,
                    life: victim.life,
                    window: hit_history::Window::ItemTick {
                        item: BLACK_CLEAVER,
                        tick: t,
                    },
                }))
        {
            return;
        }
        self.s.effects.stack_on_target(
            hit.target,
            &mut self.s.units[hit.target],
            owner,
            t,
            self.rules.carve,
        );
    }
}

impl World {
    pub(crate) fn combat_items(&mut self, h: &Impact, e: &Applied, bonus: &mut Vec<Impact>) {
        use crate::periodic::Effect;
        if e.loss == 0. {
            return;
        }
        let Some(a) = self.s.units.get(h.owner) else {
            return;
        };
        let Some(i) = a.seat.map(usize::from) else {
            return;
        };
        let u = &self.s.units[h.target];
        let t = self.s.tick;
        if u.kind == Kind::Ward || u.kind.structure() || u.team == a.team {
            return;
        }
        let enemy = u.kind == Kind::Hero;
        let p = u.pos;
        let team = a.team;
        let basic = matches!(h.tag, AttackTag::Basic | AttackTag::Echo)
            || h.skill.is_some_and(|key| {
                self.rules
                    .spell(key.champion, key.slot)
                    .unwrap()
                    .has(Modifier::OnHit)
            });
        let ability = h.skill.is_some() || matches!(h.tag, AttackTag::Volley | AttackTag::Spell);
        let hero = &mut self.s.heroes[i];
        let g = &mut hero.gear;
        if g.jungle != 0 && u.kind == Kind::Monster {
            if g.monster_next_ms <= elapsed_ms(t) {
                g.monster_next_ms = elapsed_ms(t + 1)
            }
            g.pet_until = t + sec(2) + 1;
        }
        if enemy && hero.items.contains(&3145) && g.active_until(3145) <= t {
            let d = &self.rules.items[&3145];
            bonus.push(Self::proc(h, d.number("revved"), DamageType::Magic));
            g.ready.insert(3145, t + at(d.number("cooldown")));
        }
        if basic && (hero.items.contains(&3077) || hero.items.contains(&6631)) {
            let amount = a.ad * if a.missile > 0. { 0.2 } else { 0.4 };
            for (id, v) in self.s.units.iter() {
                if id == h.target
                    || !v.alive()
                    || v.team == team
                    || v.kind.structure()
                    || v.kind == Kind::Ward
                    || v.untargetable > t
                    || v.pos.distance(p) > 350. + v.radius
                {
                    continue;
                }
                let mut extra = Self::proc(h, amount, DamageType::Physical);
                extra.target = id;
                bonus.push(extra);
            }
        }
        let mut slow = false;
        if basic && enemy && hero.items.contains(&3153) && g.active_until(3153) <= t {
            let count = g
                .mist
                .filter(|(target, when, _)| *target == h.target && t < *when)
                .map_or(1, |a| a.2 + 1);
            if count >= 3 {
                g.mist = None;
                g.ready.insert(3153, t + sec(15));
                slow = true
            } else {
                g.mist = Some((h.target, t + sec(6), count))
            }
        }
        if enemy && hero.items.contains(&6692) && g.active_until(6692) <= t {
            if g.moon.is_some_and(|(id, when)| id == h.target && t < when) {
                let ranged = a.missile > 0.;
                let damage = u.max_hp * if ranged { 0.05 } else { 0.08 };
                bonus.push(Self::proc(h, damage, DamageType::Physical));
                g.ready.insert(6692, t + sec(6));
                g.moon = None;
                let amount = (150. + 0.4 * hero.bonus_ad) * if ranged { 0.5 } else { 1. };
                let u = &mut self.s.units[h.owner];
                self.s
                    .effects
                    .apply(h.owner, u, h.owner, t, Status::Shield, t + sec(2), amount)
            } else {
                g.moon = Some((h.target, t + sec(2)))
            }
        }
        let ignite = enemy && g.jungle == 1101 && g.treats >= 35 && g.embers >= 100;
        if ignite {
            g.embers = 0
        }
        if slow {
            let v = &mut self.s.units[h.target];
            if v.magic_shield <= 0. || v.magic_until <= t {
                self.s
                    .effects
                    .slow(h.target, v, h.owner, t, 0.3, sec(1), SlowCurve::Constant)
            }
        }
        let held = hero.items;
        if ability && hero.items.contains(&6655) && g.active_until(6655) <= t {
            let d = &self.rules.items[&6655];
            let amount = d.number("echo") + d.number("echo_ap") * hero.ap;
            g.ready.insert(6655, t + at(d.number("cooldown")));
            let mut orbs = self
                .s
                .units
                .iter()
                .filter_map(|(id, u)| {
                    if id == h.target
                        || u.team == team
                        || !u.alive()
                        || u.kind.structure()
                        || u.untargetable > t
                        || u.kind == Kind::Ward
                    {
                        return None;
                    }
                    let dist = p.distance(u.pos);
                    (dist <= 600.).then_some((dist, u.serial, id))
                })
                .collect::<Vec<_>>();
            orbs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let unused = 5 - usize::min(orbs.len(), 5);
            bonus.push(Self::proc(
                h,
                amount * (1. + 0.2 * unused as f64),
                DamageType::Magic,
            ));
            for (_, _, id) in orbs.into_iter().take(5) {
                self.pulse(h.owner, id, Effect::Echo, amount, [0.528, 0., 0.528])
            }
        }
        if ability && held.iter().any(|i| matches!(i, 6653 | 2508)) {
            let v = &self.s.units[h.target];
            let key = if held.contains(&6653) { 6653 } else { 2508 };
            let effect = self.rules.items[&key].effect(Trigger::OnAbilityDamage);
            let actor = &self.s.heroes[i];
            let amount = effect.damage(Inputs {
                level: actor.level,
                ad: self.s.units[h.owner].ad,
                ap: actor.ap,
                bonus_ad: actor.bonus_ad,
                max_hp: v.max_hp,
                missing_fraction: 1. - v.hp / v.max_hp,
                monster: v.kind == Kind::Monster,
                ..Default::default()
            });
            let times = [
                effect.first_pulse_ms,
                effect.interval_ms,
                effect.duration_ms,
            ];
            self.pulse_ms(h.owner, h.target, Effect::Torment, amount, times)
        }
        if ignite {
            let mut nearby: Vec<_> = self
                .s
                .units
                .iter()
                .filter_map(|(id, v)| {
                    (v.alive()
                        && v.kind == Kind::Hero
                        && v.team != team
                        && v.pos.distance(p) <= 250.)
                        .then_some((id, v.max_hp))
                })
                .collect();
            nearby.sort_unstable_by_key(|(id, _)| *id);
            for (id, hp) in nearby {
                self.pulse(h.owner, id, Effect::Scorch, hp * 0.0125, [1., 1., 4.]);
                self.s.effects.slow(
                    id,
                    &mut self.s.units[id],
                    h.owner,
                    t,
                    0.3,
                    sec(2),
                    SlowCurve::Constant,
                );
            }
        }
    }
    pub(crate) fn gear_timers(&mut self, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        let avg = self.average_level();
        for i in 0..SEATS {
            if self.s.heroes[i].gear.spirits > 0 && self.s.heroes[i].gear.steady_until <= t {
                self.s.heroes[i].gear.spirits = 0;
                self.refresh_stats(i)
            }
            if self.s.heroes[i].buffs.combat_until <= t {
                self.s.heroes[i].gear.madness_start = None
            }
            let h = &mut self.s.heroes[i];
            let g = &mut h.gear;
            let id = h.id;
            if g.jungle != 0 && elapsed_ms(t) >= g.next_treat_ms {
                g.next_treat_ms += if g.treats == 35 { 90_000 } else { 60_000 };
                g.bonus_treats = g.bonus_treats.saturating_add(1);
            }
            let u = &mut self.s.units[id];
            if !u.alive() {
                continue;
            }
            u.flat_speed = g.amount;
            u.flat_until = g.movement;
            if h.items.contains(&3142) && h.buffs.combat_until.saturating_sub(sec(2)) <= t {
                if t >= g.movement {
                    u.flat_speed = 0.
                }
                u.flat_speed += if u.missile == 0. { 20. } else { 10. };
                u.flat_until = t + 2
            }
            let p = u.pos;
            if g.jungle != 0 && t == g.meal && t != 0 {
                let health =
                    (90. + 20. * (avg - 1.).min(8.)) * (1. + 1.25 * (1. - u.hp / u.max_hp));
                u.hp = (u.hp + health).min(u.max_hp);
                if h.max_mana > 0. {
                    let mana = (19. + 4. * (avg - 1.)) * (1. + 1.25 * (1. - h.mana / h.max_mana));
                    h.mana = (h.mana + mana).min(h.max_mana)
                }
            }
            if g.jungle != 0 && g.treats >= 35 {
                match g.jungle {
                    1101 if due(t, 500) => g.embers = (g.embers + 3).min(100),
                    1102 if rift().brush(p) => {
                        self.s
                            .effects
                            .apply(h.id, u, h.id, t, Status::Haste, t + at(1.5), 0.3)
                    }
                    1103 if t == g.meal || t >= g.damaged + sec(2) && u.shield <= 0. => {
                        let extra = 200. + 20. * h.level.saturating_sub(10) as f64 - u.shield;
                        if extra > 0. {
                            self.s
                                .effects
                                .apply(h.id, u, h.id, t, Status::Shield, u32::MAX, extra);
                        }
                    }
                    _ => {}
                }
            }
            if t > 0 && due(t, 1000) {
                if h.items.contains(&1056) {
                    let amount = if g.drain > t { 2. } else { 1. };
                    if h.max_mana == 0. {
                        u.hp = (u.hp + 0.45 * amount).min(u.max_hp)
                    } else {
                        h.mana = (h.mana + amount).min(h.max_mana)
                    }
                }
                if h.items.contains(&1054) {
                    let bonus = if g.damaged > t {
                        (1. - u.hp / u.max_hp) * if u.missile > 0. { 3.75 } else { 5. }
                    } else {
                        0.
                    };
                    u.hp = (u.hp + 0.8 + bonus).min(u.max_hp)
                }
            }
            let aura = if g.immolate > t && due(t, 1000) {
                h.items
                    .iter()
                    .find(|&&key| matches!(key, 6660 | 3068))
                    .copied()
            } else {
                None
            };
            let pet =
                g.jungle != 0 && t > 0 && t <= g.pet_until && elapsed_ms(t) >= g.monster_next_ms;
            if !pet && aura.is_none() {
                continue;
            }
            let team = u.team;
            let d = &self.rules.champions[h.champion as usize];
            let growth = self.rules.general.growth(h.level);
            let bonus_armor = (u.armor - d.armor - d.armor_up * growth).max(0.);
            let bonus_mr = (u.mr - d.mr - d.mr_up * growth).max(0.);
            let level = (h.level - 1) as f64 / 17.;
            let power = 20.
                + level * 130.
                + h.bonus_ad * 0.10
                + h.ap * 0.16
                + 0.25 * (bonus_armor + bonus_mr)
                + 0.04 * h.bonus_hp;
            let mut fed = false;
            if pet {
                g.monster_next_ms += 1000;
            }
            for (key, v) in self.s.units.iter() {
                if v.team == team
                    || !v.alive()
                    || v.kind.structure()
                    || v.kind == Kind::Ward
                    || v.untargetable > t
                {
                    continue;
                }
                let distance = v.pos.distance(p);
                if pet
                    && v.kind == Kind::Monster
                    && distance <= 650. + v.radius
                    && v.site.is_some_and(|k| {
                        self.s
                            .battle
                            .as_ref()
                            .is_some_and(|b| b.jungle.camps[k as usize].aggro == Some(id))
                    })
                {
                    let amount = if v.monster.is_some_and(|k| k.epic()) {
                        power.min((v.hp - 1.).max(0.))
                    } else {
                        power
                    };
                    let mut hit = Impact::spell(id, key, amount, DamageType::True);
                    hit.tag = AttackTag::Companion;
                    hits.push(hit);
                    fed = true
                }
                if let Some(item) = aura
                    && distance <= 325. + v.radius
                {
                    let it = &self.rules.items[&item];
                    let multiplier = if v.kind == Kind::Monster {
                        it.number("immolate_monster")
                    } else if v.kind.minion() {
                        1.5
                    } else {
                        1.
                    };
                    let raw = (it.number("immolate") + it.number("immolate_ratio") * h.bonus_hp)
                        * multiplier;
                    let mut hit = Impact::spell(id, key, raw, DamageType::Magic);
                    hit.tag = AttackTag::Proc;
                    hits.push(hit)
                }
            }
            if fed {
                let u = &mut self.s.units[id];
                u.hp = (u.hp + 6. + 30. * level).min(u.max_hp)
            }
        }
    }
}

impl World {
    /// Approximation of the unpublished smoothing rule: draw from 100
    /// equally weighted outcomes without replacement. One deck per champion.
    pub(crate) fn roll_critical(&mut self, owner: EntityId) -> bool {
        let Some(i) = self.s.units[owner].seat else {
            return false;
        };
        self.s.heroes[i as usize].gear.roll(&mut self.s.rng)
    }
}
impl Gear {
    pub(crate) fn roll(&mut self, rng: &mut u64) -> bool {
        let g = self;
        if g.crit <= 0. {
            return false;
        }
        let chance = (100. * g.crit).round() as u8;
        if g.deck == 0 || g.chance != chance {
            g.chance = chance;
            g.deck = 100;
            g.wins = chance
        }
        let hit = crate::jungle::sample(rng, g.deck as usize) < g.wins as usize;
        g.deck -= 1;
        g.wins -= u8::from(hit);
        hit
    }
}

impl World {
    pub(crate) fn gear_reactions(&mut self, h: &Impact, e: &Applied) {
        let t = self.s.tick;
        let Some(user) = self.s.units.get(h.owner).and_then(|u| u.seat) else {
            return;
        };
        let Some(victim) = self.s.units[h.target].seat else {
            return;
        };
        if user == victim {
            return;
        }
        if e.loss > 0. {
            for j in [user, victim] {
                let g = &mut self.s.heroes[j as usize].gear;
                g.madness_start.get_or_insert(t);
                if g.steady_until > t {
                    g.steady_until = t + sec(7)
                }
            }
        }
        let i = victim as usize;
        let hero = &mut self.s.heroes[i];
        if hero.gear.thorns > 0.
            && (matches!(h.tag, AttackTag::Basic | AttackTag::Echo)
                || h.skill.is_some_and(|k| {
                    self.rules
                        .spell(k.champion, k.slot)
                        .unwrap()
                        .has(Modifier::OnHit)
                }))
        {
            self.s.effects.apply(
                h.owner,
                &mut self.s.units[h.owner],
                h.target,
                t,
                Status::Wounds,
                t + sec(3),
                0.,
            )
        }
        if hero.items.contains(&4401) {
            let g = &mut hero.gear;
            let old = g.spirits;
            if h.damage_type == DamageType::Magic && e.loss > 0. && t >= g.last_magic {
                g.spirits = (g.spirits + 1).min(8);
                g.last_magic = t + sec(1);
            }
            if !e.cc_blocked
                && (h.stun != 0
                    || h.skill.is_some_and(|s| {
                        self.rules
                            .spell(s.champion, s.slot)
                            .unwrap()
                            .controls(definitions::ControlKind::Root)
                    }))
            {
                g.spirits = (g.spirits + 2).min(8)
            }
            if g.spirits > 0 && g.spirits != old {
                g.steady_until = t + sec(7);
                if g.spirits == 8 {
                    self.refresh_stats(i)
                }
            }
        }
    }
}
