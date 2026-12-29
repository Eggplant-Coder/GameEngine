//! Inventory operations, active items and passive attack hooks. Prices
//! and modifiers live in the compiled content table.
use crate::{
    combat::{AttackTag, DamageType, Impact},
    definitions::{Recipient, Trigger::*},
    item_runtime as items,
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
    pub aura_contact: Option<u32>,
    pub drain: u32,
    pub movement: u32,
    pub amount: f64,
    pub last_damage: Option<u32>,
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
    pub moon: Option<(EntityId, u32, u8)>,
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
        let def = d.effect_for(OnPhysicalDamage, Recipient::EnemyHero);
        Self {
            kind: Status::Carve,
            limit: def.limit(),
            duration: def.duration(),
            per_stack: def.stat(1),
        }
    }
}
/// A target switch or the exact expiry boundary starts a new chain.
fn stack_hit(
    chain: &mut Option<(EntityId, u32, u8)>,
    target: EntityId,
    now: u32,
    rule: &EffectDefinition,
) -> bool {
    let count = chain
        .filter(|(id, until, _)| *id == target && now < *until)
        .map_or(1, |(_, _, n)| n.saturating_add(1));
    let complete = count >= rule.limit();
    *chain = (!complete).then_some((target, now + rule.duration(), count));
    complete
}

impl Gear {
    pub fn active_until(&self, item: u16) -> u32 {
        self.ready.get(&item).copied().unwrap_or(0)
    }
    fn item_ready(&self, item: u16, now: u32) -> bool {
        cooldown::ready(self.active_until(item), now)
    }
    fn start_item_cooldown(&mut self, item: u16, now: u32, ticks: u32) {
        self.ready.insert(item, cooldown::start(now, ticks));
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
        let rule = item
            .effects
            .iter()
            .find(|e| e.listens(OnUse))
            .ok_or(Reject::Unavailable)?;
        if !h.gear.item_ready(number, t) {
            return Err(Reject::Cooldown);
        }
        let cooldown_ticks = rule.cooldown();
        match rule.basic_effects[0] {
            BasicEffect::Heal { .. } => {
                self.s.effects.use_regeneration(i, t, rule);
                self.s.heroes[i].items[slot as usize] = 0;
            }
            BasicEffect::PlaceWard(spec) => {
                if self.s.battle.is_none() {
                    return Err(Reject::Unavailable);
                }
                let p = rift().reachable(point, 1., team);
                if pos.distance(point) > spec.range || pos.distance(p) > spec.range {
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
                ward.hp = spec.health;
                ward.max_hp = ward.hp;
                ward.owner = Some(id);
                ward.radius = 1.;
                let BasicEffect::Vision {
                    radius: Some(radius),
                    ..
                } = rule.basic_effects[1]
                else {
                    unreachable!()
                };
                ward.sight = radius;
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
            BasicEffect::ModifyStat {
                stat: StatChange::MoveSpeed,
                ..
            } => {
                let u = &mut self.s.units[id];
                let ranged = u.missile > 0.;
                let Some(policies::Adjustment::DurationRanged { ms: duration }) = rule.adjustment
                else {
                    unreachable!()
                };
                let end = t + if ranged {
                    ms(duration)
                } else {
                    rule.duration()
                };
                self.s.effects.apply(
                    id,
                    u,
                    id,
                    t,
                    Status::Haste,
                    end,
                    rule.stat(1 + u8::from(ranged)),
                );
                u.ghost = u.ghost.max(end);
            }
            BasicEffect::Control {
                policy: None,
                kind: ControlKind::Stasis,
            } => {
                let Some(policies::Adjustment::Consumption { once }) = rule.adjustment else {
                    unreachable!()
                };
                let a = &mut self.s.heroes[i];
                if once && a.gear.spent_armguard {
                    return Err(Reject::Unavailable);
                }
                a.gear.spent_armguard |= once;
                let end = t + rule.duration();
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
            BasicEffect::Shield { .. } => {
                for h in &self.s.heroes {
                    let ally = &mut self.s.units[h.id];
                    if ally.team == team && ally.alive() && ally.pos.distance(pos) <= rule.radius {
                        let n = rule.level_shield(h.level);
                        self.s.effects.decaying(
                            h.id,
                            ally,
                            id,
                            t,
                            Status::Shield,
                            n,
                            rule.duration(),
                        );
                    }
                }
            }
            BasicEffect::Damage { .. } => {
                let damage = rule.damage(Inputs {
                    ad: u.ad,
                    ..Default::default()
                });
                let mut champs = 0;
                let center = pos.towards(point, 1.);
                let mut targets = Vec::new();
                for (key, v) in self.s.units.iter() {
                    if !v.alive()
                        || team == v.team
                        || v.kind.structure()
                        || v.kind == Kind::Ward
                        || v.untargetable > t
                        || center.distance(v.pos) > rule.radius + v.radius
                    {
                        continue;
                    }
                    targets.push(key);
                }
                targets.sort_unstable();
                for key in targets {
                    let v = &mut self.s.units[key];
                    let mut h = Impact::spell(id, key, damage, rule.damage_school().into());
                    h.tag = AttackTag::Proc;
                    self.s.magic.immediate.push(h);
                    if let Some(BasicEffect::ModifyStat {
                        scaling: None,
                        stat: StatChange::Slow,
                        values,
                    }) = rule.basic_effects.get(1)
                    {
                        if v.magic_shield <= 0. || v.magic_until <= t {
                            self.s.effects.slow(
                                key,
                                v,
                                id,
                                t,
                                values[0],
                                rule.duration(),
                                SlowCurve::Constant,
                            )
                        }
                        if v.kind == Kind::Hero {
                            champs += 1
                        }
                    }
                }
                if champs > 0 {
                    let boost = item.effect(OnChampionHit);
                    let u = &mut self.s.units[id];
                    self.s.effects.apply(
                        id,
                        u,
                        id,
                        t,
                        Status::Haste,
                        t + boost.duration(),
                        boost.stat(1) * f64::from(champs),
                    );
                }
            }
            _ => return Err(Reject::Unavailable),
        }
        let a = &mut self.s.heroes[i];
        if cooldown_ticks > 0 {
            a.gear.start_item_cooldown(number, t, cooldown_ticks);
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
            let rule = self.rules.items[&3153].effect_for(OnHit, Recipient::HitTarget);
            let Some(policies::Curve::CurrentHealth {
                melee,
                ranged,
                non_hero_cap,
            }) = rule.amount().curve
            else {
                unreachable!()
            };
            let amount = (if actor.missile > 0. { ranged } else { melee }) * defender.hp;
            n += if defender.kind == Kind::Hero {
                amount
            } else {
                amount.min(non_hero_cap)
            };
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
            || h.skill
                .is_some_and(|k| self.rules.spell(k.champion, k.slot).unwrap().on_hit());
        if v.kind == Kind::Ward {
            return;
        }
        if let Some(i) = v.seat {
            let hero = &mut self.s.heroes[i as usize];
            let g = &mut hero.gear;
            if e.loss > 0. {
                g.aura_contact = Some(t);
                g.last_damage = Some(t)
            }
            if on_hit
                && g.thorns > 0.
                && a.alive()
                && !a.kind.structure()
                && let Some(id) = items::thorns(&hero.items)
            {
                let rule = self.rules.items[&id].effect(OnHitReceived);
                let mut thorn =
                    Impact::spell(h.target, h.owner, g.thorns, rule.damage_school().into());
                thorn.reflected = true;
                thorn.tag = AttackTag::Proc;
                bonus.push(thorn);
            }
        }
        let Some(i) = a.seat.map(usize::from) else {
            return;
        };
        let hero = &mut self.s.heroes[i];
        let g = &mut hero.gear;
        if on_hit
            && g.blade > 0.
            && g.blade_ready <= t
            && g.charged > t
            && let Some(id) = items::spellblade(&hero.items)
        {
            g.charged = 0;
            g.blade_ready = cooldown::start(t, self.rules.items[&id].effect(OnCast).cooldown())
        }
        if e.loss > 0. {
            g.aura_contact = Some(t);
            if v.kind == Kind::Hero {
                g.drain = t + self.rules.items[&1056].effect(OnRegenPulse).duration()
            }
        }
        if let Some((id, event)) =
            items::rage(&hero.items, on_hit, h.damage_type == DamageType::Physical)
        {
            let rule = self.rules.items[&id].effect_for(event, Recipient::Owner);
            g.amount = rule.stat(1 + u8::from(a.missile > 0.));
            g.movement = t + rule.duration();
        }
        if on_hit && hero.items.contains(&6672) {
            let item = &self.rules.items[&6672];
            let counter = item.effect(OnHit);
            if g.kraken_until <= t {
                g.kraken = 0
            }
            if g.kraken.saturating_add(1) >= counter.limit() {
                g.kraken = 0;
                let rule = item.effect(OnMaxStacks);
                let damage_type = rule.damage_school();
                let Some(policies::Curve::Level {
                    low: kraken_low,
                    high: kraken_high,
                    from_level,
                    to_level,
                    missing_hp_multiplier,
                }) = rule.amount().curve
                else {
                    unreachable!()
                };
                let amount =
                    items::scaled(hero.level, from_level, to_level, kraken_low, kraken_high)
                        * rule.ranged_scale(a.missile > 0.);
                bonus.push(Self::proc(
                    h,
                    amount * (1. + missing_hp_multiplier * (1. - v.hp / v.max_hp)),
                    damage_type.into(),
                ));
            } else {
                g.kraken += 1;
                g.kraken_until = t + counter.duration()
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
            || h.skill
                .is_some_and(|key| self.rules.spell(key.champion, key.slot).unwrap().on_hit());
        let ability = h.skill.is_some() || matches!(h.tag, AttackTag::Volley | AttackTag::Spell);
        let hero = &mut self.s.heroes[i];
        let g = &mut hero.gear;
        if g.jungle != 0 && u.kind == Kind::Monster {
            if g.monster_next_ms <= elapsed_ms(t) {
                g.monster_next_ms =
                    elapsed_ms(t) + self.rules.jungle.companion(OnMonsterHit).first_pulse_ms()
            }
            g.pet_until = t + self.rules.jungle.companion(OnMonsterHit).duration() + 1;
        }
        if enemy && hero.items.contains(&3145) && g.item_ready(3145, t) {
            let rule = self.rules.items[&3145].effect(OnDamage);
            bonus.push(Self::proc(
                h,
                rule.damage(Inputs::default()),
                rule.damage_school().into(),
            ));
            g.start_item_cooldown(3145, t, rule.cooldown());
        }
        if basic && let Some(id) = [6631, 3077].into_iter().find(|n| hero.items.contains(n)) {
            let rule = self.rules.items[&id].effect(OnHit);
            let amount = rule.damage(Inputs {
                ad: a.ad,
                ..Default::default()
            }) * rule.ranged_scale(a.missile > 0.);
            for (id, v) in self.s.units.iter() {
                if id == h.target
                    || !v.alive()
                    || v.team == team
                    || v.kind.structure()
                    || v.kind == Kind::Ward
                    || v.untargetable > t
                    || v.pos.distance(p) > rule.radius + v.radius
                {
                    continue;
                }
                let mut extra = Self::proc(h, amount, rule.damage_school().into());
                extra.target = id;
                bonus.push(extra);
            }
        }
        let slow = if basic && enemy && hero.items.contains(&3153) && g.item_ready(3153, t) {
            let item = &self.rules.items[&3153];
            if stack_hit(
                &mut g.mist,
                h.target,
                t,
                item.effect_for(OnHit, Recipient::EnemyHero),
            ) {
                let rule = item.effect(OnMaxStacks);
                g.start_item_cooldown(3153, t, rule.cooldown());
                Some((rule.stat(1), rule.duration()))
            } else {
                None
            }
        } else {
            None
        };
        if enemy && hero.items.contains(&6692) && g.item_ready(6692, t) {
            let item = &self.rules.items[&6692];
            if stack_hit(&mut g.moon, h.target, t, item.effect(OnDamage)) {
                let ranged = a.missile > 0.;
                let damage = item.effect(OnMaxStacks);
                // Combine percentage modifiers before multiplying health.
                // This preserves the exact 5% ranged result in recorded fights.
                let rate = damage.amount().target_max_hp * damage.ranged_scale(ranged);
                let n = u.max_hp * rate;
                bonus.push(Self::proc(h, n, damage.damage_school().into()));
                g.start_item_cooldown(6692, t, damage.cooldown());
                let rule = item.effect(OnProc);
                let amount = rule.amount().eval(Inputs {
                    bonus_ad: hero.bonus_ad,
                    ..Default::default()
                }) * rule.ranged_scale(ranged);
                self.s.effects.apply(
                    h.owner,
                    &mut self.s.units[h.owner],
                    h.owner,
                    t,
                    Status::Shield,
                    t + rule.duration(),
                    amount,
                );
            }
        }
        let ignite = enemy
            && g.jungle == 1101
            && g.treats >= self.rules.jungle.progress_rule().evolve
            && g.embers >= self.rules.items[&1101].effect(OnRegenPulse).recharge().1;
        if ignite {
            g.embers = 0
        }
        if let Some((amount, duration)) = slow {
            let v = &mut self.s.units[h.target];
            if v.magic_shield <= 0. || v.magic_until <= t {
                self.s.effects.slow(
                    h.target,
                    v,
                    h.owner,
                    t,
                    amount,
                    duration,
                    SlowCurve::Constant,
                )
            }
        }
        let held = hero.items;
        if ability && hero.items.contains(&6655) && g.item_ready(6655, t) {
            let rule = self.rules.items[&6655].effect(OnAbilityDamage);
            let amount = rule.damage(Inputs {
                ap: hero.ap,
                ..Default::default()
            });
            let school = rule.damage_school();
            let radius = rule.radius;
            let cap = usize::from(rule.threshold());
            let BasicEffect::Bounce {
                unused_bonus,
                delay_ms,
            } = rule.basic_effects[1]
            else {
                unreachable!()
            };
            g.start_item_cooldown(6655, t, rule.cooldown());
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
                    (dist <= radius).then_some((dist, u.serial, id))
                })
                .collect::<Vec<_>>();
            orbs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let unused = cap.saturating_sub(orbs.len());
            bonus.push(Self::proc(
                h,
                amount * (1. + unused_bonus * unused as f64),
                school.into(),
            ));
            for (index, (_, _, id)) in orbs.into_iter().take(cap).enumerate() {
                self.schedule_damage(
                    e,
                    h.owner,
                    id,
                    delay_ms,
                    scheduled::DelayedDamage::Echo {
                        index: index as u8,
                        school,
                        amount,
                    },
                );
            }
        }
        if ability && let Some(key) = items::burn(&held) {
            let v = &self.s.units[h.target];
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
            self.pulse_ms(
                h.owner,
                h.target,
                Effect::Torment(effect.damage_school()),
                amount,
                effect.clocks(),
            )
        }
        if ignite {
            let item = &self.rules.items[&1101];
            let damage = item.effect(OnChargedHit);
            let debuff = item.effect(OnProc);
            let slow = debuff.stat(1);
            let duration = debuff.duration();
            let mut nearby: Vec<_> = self
                .s
                .units
                .iter()
                .filter(|(_, v)| {
                    v.alive()
                        && v.kind == Kind::Hero
                        && v.team != team
                        && v.pos.distance(p) <= damage.radius
                })
                .map(|(id, v)| {
                    (
                        id,
                        damage.damage(Inputs {
                            max_hp: v.max_hp,
                            ..Default::default()
                        }),
                    )
                })
                .collect();
            nearby.sort_unstable_by_key(|(id, _)| *id);
            let school = damage.damage_school();
            let clocks = damage.clocks();
            for (id, amount) in nearby {
                self.pulse_ms(h.owner, id, Effect::Scorch(school), amount, clocks);
                self.s.effects.slow(
                    id,
                    &mut self.s.units[id],
                    h.owner,
                    t,
                    slow,
                    duration,
                    SlowCurve::Constant,
                );
            }
        }
    }
    pub(crate) fn gear_timers(&mut self, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        let avg = self.average_level();
        let progression = *self.rules.jungle.progress_rule();
        let hunting = self.rules.jungle.companion(OnMonsterHit);
        let BasicEffect::CompanionStrike(strike) = hunting.basic_effects[0] else {
            unreachable!()
        };
        let (attack_interval, attack_range) = (hunting.interval_ms, hunting.radius);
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
                g.next_treat_ms += if g.treats >= progression.evolve {
                    progression.evolved_ms
                } else {
                    progression.interval_ms
                };
                g.bonus_treats = g.bonus_treats.saturating_add(1);
            }
            let u = &mut self.s.units[id];
            if !u.alive() {
                continue;
            }
            u.flat_speed = g.amount;
            u.flat_until = g.movement;
            if h.items.contains(&3142) {
                let rule = self.rules.items[&3142].effect(OutOfCombat);
                let Some(policies::Adjustment::CombatGrace { ms: grace }) = rule.adjustment else {
                    unreachable!()
                };
                if h.buffs.combat_until.saturating_sub(ms(grace)) <= t {
                    if t >= g.movement {
                        u.flat_speed = 0.
                    }
                    u.flat_speed += rule.stat(1 + u8::from(u.missile > 0.));
                    u.flat_until = t + 2;
                }
            }
            let p = u.pos;
            if g.jungle != 0 && t == g.meal && t != 0 {
                let meal = self.rules.jungle.reward();
                let health = (meal.hp
                    + meal.hp_per_level * (avg - 1.).min(f64::from(meal.hp_max_level - 1)))
                    * (1. + meal.missing_multiplier * (1. - u.hp / u.max_hp));
                u.hp = (u.hp + health).min(u.max_hp);
                if h.max_mana > 0. {
                    let mana = (meal.mana + meal.mana_per_level * (avg - 1.))
                        * (1. + meal.missing_multiplier * (1. - h.mana / h.max_mana));
                    h.mana = (h.mana + mana).min(h.max_mana);
                }
            }
            if g.jungle != 0 && g.treats >= progression.evolve {
                let item = &self.rules.items[&g.jungle];
                match g.jungle {
                    1101 => {
                        let (amount, limit, interval) = item.effect(OnRegenPulse).recharge();
                        if due(t, interval) {
                            g.embers = g.embers.saturating_add(amount).min(limit)
                        }
                    }
                    1102 if rift().brush(p) => {
                        let rule = item.effect(InBrush);
                        self.s.effects.apply(
                            id,
                            u,
                            id,
                            t,
                            Status::Haste,
                            t + rule.duration(),
                            rule.stat(1),
                        )
                    }
                    1103 => {
                        let rule = item.effect(OutOfCombat);
                        let Some(policies::Adjustment::Rearm {
                            ms: delay,
                            initial_ms,
                        }) = rule.adjustment
                        else {
                            unreachable!()
                        };
                        let ready = g.last_damage.map_or(ms(initial_ms), |at| at + ms(delay));
                        if t == g.meal || t >= ready && u.shield <= 0. {
                            let extra = rule.level_shield(h.level) - u.shield;
                            if extra > 0. {
                                self.s
                                    .effects
                                    .apply(id, u, id, t, Status::Shield, u32::MAX, extra);
                            }
                        }
                    }
                    _ => {}
                }
            }
            if t > 0 && h.items.contains(&1056) {
                let rule = self.rules.items[&1056].effect(OnRegenPulse);
                let BasicEffect::ResourceRegen(policies::Regeneration::Mana {
                    mana,
                    in_combat,
                    no_mana_ratio,
                    interval_ms,
                }) = rule.basic_effects[0]
                else {
                    unreachable!()
                };
                if due(t, interval_ms) {
                    let amount = if g.drain > t { in_combat } else { mana };
                    if h.max_mana == 0. {
                        u.hp = (u.hp + no_mana_ratio * amount).min(u.max_hp)
                    } else {
                        h.mana = (h.mana + amount).min(h.max_mana)
                    }
                }
            }
            if t > 0 && h.items.contains(&1054) {
                let rule = self.rules.items[&1054].effect(OnRegenPulse);
                let BasicEffect::ResourceRegen(policies::Regeneration::Health {
                    hp5,
                    melee,
                    ranged,
                    interval_ms,
                }) = rule.basic_effects[0]
                else {
                    unreachable!()
                };
                if due(t, interval_ms) {
                    let bonus = if g.last_damage.is_some_and(|at| at + rule.duration() > t) {
                        (1. - u.hp / u.max_hp) * if u.missile > 0. { ranged } else { melee }
                    } else {
                        0.
                    };
                    let pulse = f64::from(interval_ms) / 1000.;
                    u.hp = (u.hp + hp5 / 5. * pulse + bonus * pulse).min(u.max_hp);
                }
            }
            // Auras use the match clock. A hit refreshes eligibility without
            // resetting the phase or giving an extra pulse on every attack.
            let aura = g.aura_contact.and_then(|last| {
                let id = h.items.iter().find(|&&id| matches!(id, 3068 | 6660))?;
                let rule = self.rules.items[id].effect(OnCombat);
                (t < last + rule.duration() && due(t, rule.interval_ms)).then_some(rule)
            });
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
            let power = strike.base
                + level * strike.growth
                + h.bonus_ad * strike.bonus_ad
                + h.ap * strike.ap
                + strike.bonus_resist * (bonus_armor + bonus_mr)
                + strike.bonus_hp * h.bonus_hp;
            let mut fed = false;
            if pet {
                g.monster_next_ms += attack_interval;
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
                    && distance <= attack_range + v.radius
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
                    let mut hit = Impact::spell(id, key, amount, strike.damage_type.into());
                    hit.tag = AttackTag::Companion;
                    hits.push(hit);
                    fed = true
                }
                if let Some(rule) = aura
                    && distance <= rule.radius + v.radius
                {
                    let Some(policies::Adjustment::Minion { ratio }) = rule.adjustment else {
                        unreachable!()
                    };
                    let power = rule.damage(Inputs {
                        bonus_hp: h.bonus_hp,
                        monster: v.kind == Kind::Monster,
                        ..Default::default()
                    });
                    let raw = if v.kind.minion() {
                        power * ratio
                    } else {
                        power
                    };
                    let mut hit = Impact::spell(id, key, raw, rule.damage_school().into());
                    hit.tag = AttackTag::Proc;
                    hits.push(hit)
                }
            }
            if fed {
                let u = &mut self.s.units[id];
                u.hp = (u.hp + strike.heal + strike.heal_growth * level).min(u.max_hp)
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
                    g.steady_until = t + self.rules.items[&4401].effect(OnDamageReceived).duration()
                }
            }
        }
        let i = victim as usize;
        let hero = &mut self.s.heroes[i];
        if hero.gear.thorns > 0.
            && (matches!(h.tag, AttackTag::Basic | AttackTag::Echo)
                || h.skill
                    .is_some_and(|k| self.rules.spell(k.champion, k.slot).unwrap().on_hit()))
            && let Some(item) = items::thorns(&hero.items)
        {
            let wounds = self.rules.items[&item].effect(OnHitReceived);
            self.s.effects.apply(
                h.owner,
                &mut self.s.units[h.owner],
                h.target,
                t,
                Status::Wounds,
                t + wounds.duration(),
                wounds.modifier(StatChange::HealingReduction, 1),
            )
        }
        if hero.items.contains(&4401) {
            let g = &mut hero.gear;
            let old = g.spirits;
            let rule = self.rules.items[&4401].effect(OnDamageReceived);
            let BasicEffect::UpdateCounter(counter) = &rule.basic_effects[0] else {
                unreachable!()
            };
            let Some(policies::ContactCharge {
                magic,
                control,
                magic_lockout_ms,
            }) = counter.contact
            else {
                unreachable!()
            };
            if h.damage_type == DamageType::Magic && e.loss > 0. && t >= g.last_magic {
                g.spirits = g.spirits.saturating_add(magic).min(rule.limit());
                g.last_magic = t + ms(magic_lockout_ms);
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
                g.spirits = g.spirits.saturating_add(control).min(rule.limit())
            }
            if g.spirits > 0 && g.spirits != old {
                g.steady_until = t + self.rules.items[&4401].effect(OnDamageReceived).duration();
                if g.spirits == rule.limit() {
                    self.refresh_stats(i)
                }
            }
        }
    }
}
