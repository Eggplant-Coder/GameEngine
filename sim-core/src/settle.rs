//! One ledger for each causal batch. Travel fractions never cross this boundary.
use crate::{
    combat::{AttackTag, DamageType, Impact},
    resolution::*,
    *,
};
// A shared pool, a single target's balance, and the two Nexuses are
// different resources. Other simultaneous contacts keep their normal order.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
enum Claim {
    Health(EntityId),
    Shield(u64),
    Victory,
}

// SplitMix64 finalizer, used as a deterministic permutation, not as mutable
// match RNG. Ties cannot consume a future crit, path or objective roll.
pub(crate) fn permute(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

impl World {
    fn claim(&self, target: EntityId) -> Claim {
        if self
            .s
            .units
            .get(target)
            .is_some_and(|u| u.kind == Kind::Nexus)
        {
            Claim::Victory
        } else if let Some(b) = self
            .s
            .barriers
            .iter()
            .find(|b| b.expires > self.tick() && b.capacity > 0. && b.holders.contains(&target))
        {
            Claim::Shield(b.id)
        } else {
            Claim::Health(target)
        }
    }
    // Use the credited champion, not its allocated handle. The second
    // ticket distinguishes duplicate picks or matching unit types. It is
    // a seeded permutation as well, so neither team is always first.
    fn ticket(&self, id: EntityId, salt: u64) -> [u64; 3] {
        let Some(body) = self.s.units.get(id) else {
            return [u64::MAX; 3];
        };
        let u = body
            .owner
            .and_then(|owner| self.s.units.get(owner))
            .unwrap_or(body);
        let class = if let Some(n) = u.seat {
            self.s.heroes[n as usize].champion as u64
        } else {
            0x100 + (u.kind as u64) * 256 + u.monster.map_or(0, |m| 1 + m as u64)
        };
        let role = ((u.team as u64) << 32)
            | ((u.seat.map_or(0, |n| n % 5 + 1) as u64) << 24)
            | (u.lane.map_or(0, |lane| u64::from(lane) + 1) << 16)
            | u.site.map_or(0, |v| 1 + v as u64);
        let place = body.pos.x.to_bits().rotate_left(23) ^ body.pos.y.to_bits();
        [
            permute(salt ^ class),
            permute(salt ^ role),
            permute(salt ^ place),
        ]
    }
    fn order_claims(&self, group: &mut [Impact]) {
        if group.len() < 2 {
            return;
        }
        let a = &group[0];
        if group
            .iter()
            .skip(1)
            .all(|b| a.owner == b.owner && a.target == b.target)
        {
            return;
        }
        let salt =
            permute(self.s.cfg.seed ^ 0xb563_247e_2762_af91) ^ permute((self.tick() as u64) << 32);
        let priority = |hit: &Impact| {
            let nexus = self
                .s
                .units
                .get(hit.target)
                .filter(|u| u.kind == Kind::Nexus);
            // All attackers on one Nexus make the same claim on match victory.
            let finish = nexus.map_or(0, |u| permute(salt ^ u.team as u64));
            (
                finish,
                self.ticket(hit.owner, salt),
                self.ticket(hit.target, salt.rotate_left(31)),
            )
        };
        if group.len() == 2 {
            if self.claim(group[0].target) == self.claim(group[1].target)
                && priority(&group[0]) > priority(&group[1])
            {
                group.swap(0, 1)
            }
            return;
        }
        let mut pools = std::collections::BTreeMap::<Claim, Vec<usize>>::new();
        for (i, h) in group.iter().enumerate() {
            pools.entry(self.claim(h.target)).or_default().push(i);
        }
        for positions in pools.values().filter(|v| v.len() > 1) {
            let mut records: Vec<_> = positions.iter().map(|&i| group[i]).collect();
            records.sort_by_cached_key(priority);
            for (&i, hit) in positions.iter().zip(records) {
                group[i] = hit
            }
        }
    }
    fn ledger_balance(&self, id: EntityId) -> Option<Health> {
        let u = self.s.units.get(id)?;
        Some(Health {
            hp: u.hp,
            overheal: u.overheal,
            blood_cap: u
                .seat
                .map(|i| &self.s.heroes[i as usize])
                .filter(|h| h.items.contains(&3072))
                .map_or(0., |h| {
                    self.rules.items[&3072]
                        .effect(Trigger::OnLifesteal)
                        .level_shield(h.level)
                }),
            cap: u.max_hp,
            shield: u.stone
                + if u.shield_until > self.tick() {
                    u.shield
                } else {
                    0.
                },
            magic_only: if u.magic_only_until > self.tick() {
                u.magic_only
            } else {
                0.
            },
            threshold_shield: self.threshold_shield(u),
            magic_shield: if u.magic_until > self.tick() {
                u.magic_shield
            } else {
                0.
            },
            lifeline: u.seat.and_then(|i| {
                let h = &self.s.heroes[i as usize];
                if h.items.contains(&3053) && h.gear.active_until(3053) <= self.s.tick {
                    let d = self.rules.items[&3053].effect(Trigger::OnLowHealth);
                    let Some(policies::Adjustment::CrossesHealth { fraction }) = d.adjustment
                    else {
                        unreachable!()
                    };
                    Some((
                        fraction,
                        d.amount().eval(Inputs {
                            bonus_hp: h.bonus_hp,
                            ..Default::default()
                        }),
                    ))
                } else {
                    None
                }
            }),
            block: u.block_until > self.tick(),
            reflect: u.reflect,
            shared: self
                .s
                .barriers
                .iter()
                .find(|b| b.expires > self.tick() && b.holders.contains(&id))
                .map(|b| b.id),
        })
    }
    fn damage_context(&self, h: &Impact, kind: DamageType, pre: f64, post: f64) -> DamageContext {
        let source = self.s.units.get(h.owner);
        let target = &self.s.units[h.target];
        DamageContext {
            tag: h.tag,
            damage_type: kind,
            projectile: h.projectile,
            area: h.area || matches!(h.window, Some(hit_history::Window::Area { .. })),
            reflected: h.reflected,
            cast: h.cast,
            producer: h.producer,
            skill: h.skill.map(|s| (s.champion, s.slot, s.rank)),
            source_kind: source.map(|u| u.kind),
            target_kind: target.kind,
            source_position: source.map(|u| u.pos),
            target_position: target.pos,
            source_life: h.cast_life.or_else(|| source.map(|u| u.life)),
            target_life: target.life,
            raw_damage: h.damage,
            pre_mitigation: pre,
            post_mitigation: post,
        }
    }
    fn incoming(&self, h: &Impact, key: u64, include_on_hit: bool) -> Option<Proposal> {
        let u = self.s.units.get(h.target)?;
        if u.seat
            .is_some_and(|s| self.s.heroes[s as usize].gear.stasis > self.s.tick)
        {
            return None;
        }
        let caps = Capabilities::of(u.kind);
        if !caps.damage() || !u.alive() || !self.exposed(u) {
            return None;
        }
        let attacker = self
            .s
            .units
            .get(h.owner)
            .and_then(|x| x.seat)
            .map(|s| &self.s.heroes[s as usize]);
        let applies_hit = (matches!(h.tag, AttackTag::Basic | AttackTag::Echo)
            || h.skill
                .is_some_and(|k| self.rules.spell(k.champion, k.slot).unwrap().on_hit()))
            && caps.on_hit();
        let on_hit = if applies_hit && include_on_hit {
            attacker.map_or(0., |a| a.on_hit + self.item_attack(h, a, u))
        } else {
            0.
        };
        let aura = self.super_field(u);
        let mut armor = (u.armor + aura)
            * if u.shred_until > self.tick() {
                1. - u.shred
            } else {
                1.
            };
        if u.carve_until > self.s.tick {
            armor *= 1. - u.carve_reduction;
        }
        if let Some(hero) = attacker
            && hero.champion == Champion::Darius
            && hero.rank[2] > 0
            && armor > 0.
            && !u.kind.structure()
        {
            armor *= 1.
                - self
                    .rules
                    .spell(hero.champion, Slot::E)
                    .unwrap()
                    .modifier(StatChange::ArmorPenetration, hero.rank[2])
        }
        if let Some(a) = attacker
            && armor > 0.
        {
            armor = (armor * (1. - a.gear.armor_pen) - a.gear.lethality).max(0.);
        }
        let mut raw = h.damage + on_hit;
        let mut prevented = 0.;
        if !u.kind.structure()
            && let Some(a) = attacker
            && matches!(
                h.tag,
                AttackTag::Basic | AttackTag::Flurry | AttackTag::Echo
            )
        {
            let extra = self.rules.general.crit_damage - 1. + a.gear.crit_bonus;
            if a.champion == Champion::Ashe {
                raw += h.damage * a.gear.crit * extra
            } else if h.critical {
                raw += h.strike.map_or(h.damage, |s| s.crit_base) * extra
            }
        }
        let mut kind = h.damage_type;
        let l = &self.rules.lane;
        if u.kind == Kind::Ward {
            if !matches!(h.tag, AttackTag::Basic) {
                return None;
            }
            raw = 1.;
            kind = DamageType::True
        }
        if let Some(a) = self.s.units.get(h.owner) {
            if a.monster == Some(MonsterKind::Gromp) {
                kind = DamageType::Magic
            }
            if u.monster.is_some_and(|m| m.element().is_some())
                && a.seat.is_some()
                && let Some(b) = &self.s.battle
                && kind != DamageType::True
            {
                let before = raw;
                raw *= 1. - 0.15 * f64::from(b.jungle.drakes[a.team.side()].iter().sum::<u8>());
                prevented += before - raw;
            }
            if a.pet == Some(PetKind::Mercenary) && h.tag == AttackTag::Basic {
                raw += a.hp * self.rules.objectives.merc_hit
            }
            if a.kind.minion() {
                if u.kind.minion() {
                    raw += l.minions[crate::lanes::index(a.kind)].pct_hit * u.hp;
                    let (increase, reduction) = self.lane_adjustment(a, u);
                    raw *= increase;
                    prevented += reduction.min(raw);
                    raw = (raw - reduction).max(0.);
                }
                if u.kind == Kind::Hero || u.kind.structure() {
                    raw *= match (a.kind, u.kind) {
                        (Kind::Siege, Kind::Turret) => 0.84,
                        (Kind::Super, Kind::Inhibitor | Kind::Nexus) => 0.125,
                        _ => l.attack_multiplier,
                    }
                }
            }
            if a.kind == Kind::Turret
                && let (Some(b), Some(site)) = (&self.s.battle, a.site)
            {
                let f = &b.forts[site as usize];
                armor *= 1. - l.turret_pen;
                if u.kind.minion() {
                    let fraction = match (u.kind, f.tier) {
                        (Kind::Siege, 1) => 0.11,
                        (Kind::Siege, 2 | 4) => 0.08,
                        _ => l.minions[crate::lanes::index(u.kind)].tower_fraction,
                    };
                    raw = fraction * u.max_hp;
                    kind = DamageType::Physical;
                } else if u.kind == Kind::Hero && f.hot_until > self.s.tick {
                    raw *= 1. + 0.5 * f.heat as f64
                }
            }
            if u.kind.structure()
                && let Some(hero) = attacker
            {
                if h.tag == AttackTag::Basic {
                    // The larger bonus selects the damage school. Both
                    // contribute to raw structural damage even on a hybrid.
                    let magic = hero.ap * l.structure_attack_ap;
                    raw += magic;
                    if magic > hero.bonus_ad {
                        kind = DamageType::Magic;
                    }
                }
                if u.kind == Kind::Turret && a.missile == 0. {
                    raw *= 1. + l.melee_turret_bonus
                }
            }
        }
        // Capture the offensive amount before defensive modifiers. Keep the existing order for flat reductions.
        let mut pre = raw + prevented;
        if u.kind == Kind::Turret
            && let (Some(b), Some(site)) = (&self.s.battle, u.site)
            && b.forts[site as usize].unguarded_until <= self.s.tick
        {
            raw *= 1. - l.reinforced_reduction
        }
        if kind != DamageType::True
            && let Some(a) = u.seat.map(|s| &self.s.heroes[s as usize])
            && a.runtime.guard > self.s.tick
            && a.champion == Champion::Leona
        {
            let w = self.rules.spell(a.champion, Slot::W).unwrap();
            raw -= w
                .modifier(StatChange::FlatReduction, a.rank[1])
                .min(raw * w.modifier(StatChange::ReductionLimit, 1))
        }
        if kind != DamageType::True {
            if u.monster.is_some_and(|m| !m.epic()) && attacker.is_some_and(|a| a.gear.jungle != 0)
            {
                pre *= self.rules.jungle.hunt().0;
                raw *= self.rules.jungle.hunt().0
            }
            if self
                .s
                .units
                .get(h.owner)
                .and_then(|a| a.monster)
                .is_some_and(|k| !k.epic())
                && u.seat
                    .is_some_and(|i| self.s.heroes[i as usize].gear.jungle != 0)
            {
                raw *= self.rules.jungle.hunt().1
            }
        }
        if kind != DamageType::True
            && let Some(a) = attacker
            && a.items.contains(&3036)
            && let Some(i) = u.seat
        {
            let bonus = self.s.heroes[i as usize].bonus_hp;
            let rule = self.rules.items[&3036].effect(Trigger::OnDamage);
            let BasicEffect::ModifyStat { values, .. } = &rule.basic_effects[0] else {
                unreachable!()
            };
            let (per_hp, cap) = (values[0], values[1]);
            let amp = 1. + (bonus * per_hp).min(cap);
            raw *= amp;
            pre *= amp;
        }
        if kind != DamageType::True {
            if let Some(a) = attacker
                && let Some(start) = a.gear.madness_start
                && let Some(id) = item_runtime::ramp(&a.items)
            {
                let amp = 1.
                    + self.rules.items[&id]
                        .effect(Trigger::WhileInCombat)
                        .ramp(elapsed_ms(self.s.tick - start));
                raw *= amp;
                pre *= amp;
            }
            let c = &self.rules.objectives.souls;
            if let Some(attacker) = attacker
                && attacker.buffs.soul == Some(MonsterKind::Chemtech)
            {
                let src = &self.s.units[h.owner];
                if src.hp < src.max_hp * c.chem_threshold {
                    raw *= 1. + c.chem;
                    pre *= 1. + c.chem;
                }
            }
            if u.seat.is_some_and(|s| {
                self.s.heroes[s as usize].buffs.soul == Some(MonsterKind::Chemtech)
            }) && u.hp < u.max_hp * c.chem_threshold
            {
                raw *= 1. - c.chem
            }
        }
        if let Some(i) = u.seat
            && kind != DamageType::True
        {
            raw = self.incoming_modifiers(i as usize, kind, raw) * self.area_factor(h);
        }
        let mut n = match kind {
            DamageType::Physical => resisted(raw, armor),
            DamageType::Magic => resisted(
                raw,
                if aura > 0. {
                    u.mr + aura
                } else if u.mr > 0. {
                    (u.mr * attacker.map_or(1., |a| 1. - a.gear.mr_pen)
                        - attacker.map_or(0., |a| a.gear.magic_pen))
                    .max(0.)
                } else {
                    u.mr
                },
            ),
            DamageType::True => raw,
        };
        if matches!(h.tag, AttackTag::Basic | AttackTag::Echo)
            && self
                .s
                .units
                .get(h.owner)
                .is_some_and(|v| v.kind != Kind::Turret)
            && let Some(i) = u.seat
        {
            n *= 1. - self.s.heroes[i as usize].gear.plated
        }
        if h.damage_type != DamageType::True && u.reduced_until > self.tick() {
            let scale = if u
                .seat
                .is_some_and(|i| self.s.heroes[i as usize].champion == Champion::MasterYi)
                && self
                    .s
                    .units
                    .get(h.owner)
                    .is_some_and(|v| v.kind == Kind::Turret)
            {
                self.rules
                    .spell(Champion::MasterYi, Slot::W)
                    .unwrap()
                    .modifier(StatChange::TurretScale, 1)
            } else {
                1.
            };
            n *= 1. - u.reduction * scale
        }
        if u.empowered
            && matches!(u.kind, Kind::Melee | Kind::Caster)
            && kind != DamageType::True
            && let Some(a) = self.s.units.get(h.owner)
        {
            if a.kind == Kind::Hero {
                n *= 0.5 - 0.2 * ((seconds(self.s.tick) / 60. - 20.) / 20.).clamp(0., 1.)
            }
            if a.kind.minion() && u.kind == Kind::Melee {
                n *= 0.15
            }
        }
        let mut p = Proposal::hit(self.tick(), key, h.owner, h.target, n);
        p.magic = kind == DamageType::Magic;
        if let Some(owner) = self.s.units.get(h.owner).and_then(|a| a.owner) {
            p.credit = Some(owner)
        }
        p.nonlethal = h.tag == AttackTag::Companion && u.monster.is_some_and(|k| k.epic());
        p.delay_death = h.tag == AttackTag::Basic
            && u.kind.minion()
            && u.grace.is_none()
            && u.hp < u.max_hp * l.grace_health
            && n <= l.grace_cap
            && self.s.units.get(h.owner).is_some_and(|a| a.kind.minion());
        if h.tag == AttackTag::Obelisk {
            p.raw = true;
            p.amount = h.damage;
            pre = h.damage;
        }
        if let Some(a) = attacker.filter(|_| !u.kind.structure() && h.tag != AttackTag::Companion) {
            p.vamp = a.omnivamp
                + if matches!(h.tag, AttackTag::Basic | AttackTag::Flurry) {
                    a.lifesteal
                } else {
                    0.
                }
        }
        if let Some(source) = self.s.units.get(h.owner) {
            p.vamp = (p.vamp * source.healing(self.s.tick)).min(1.)
        }
        p.context = Some(self.damage_context(h, kind, pre, p.amount));
        Some(p)
    }
    pub(crate) fn settle(&mut self, mut hits: Vec<Impact>) -> Result<(), Reject> {
        while !hits.is_empty() {
            hits = self.settle_batch(hits)?;
            debug_assert!(hits.iter().all(|p| p.tag == AttackTag::Proc));
        }
        Ok(())
    }
    fn settle_batch(&mut self, mut hits: Vec<Impact>) -> Result<Vec<Impact>, Reject> {
        let serial = |id| self.s.units.get(id).map_or(u64::MAX, |u| u.serial);
        hits.sort_by_key(|h| {
            (
                serial(h.owner),
                serial(h.target),
                h.tag as u8,
                h.damage_type as u8,
                h.damage.to_bits(),
                // On a total tie a single block consumes stun before silence.
                (
                    std::cmp::Reverse(h.stun),
                    std::cmp::Reverse(h.silence),
                    h.skill.map(|k| (k.champion as u8, k.slot as u8, k.rank)),
                    h.critical,
                    h.shred.map(|(n, t)| (n.to_bits(), t)),
                    h.window,
                    h.shield_ticks,
                    (
                        h.cast,
                        h.cast_life,
                        h.producer,
                        h.projectile,
                        h.area,
                        h.reflected,
                        h.cause,
                    ),
                    h.owner,
                    h.target,
                ),
            )
        });
        // Geometry has selected the contacts within each projectile.
        // Collapse duplicate windows across the whole primary batch.
        hits.retain(|h| {
            h.window.is_none_or(|window| {
                let Some(u) = self.s.units.get(h.target) else {
                    return false;
                };
                self.s.cast_hits.claim(hit_history::HitKey {
                    window,
                    source: h.owner,
                    target: h.target,
                    life: u.life,
                })
            })
        });
        self.order_claims(&mut hits);
        // Every eligible grant is visible before any hit in this batch.
        for h in hits.iter().filter(|h| h.tag == AttackTag::Shield) {
            if let Some(u) = self.s.units.get_mut(h.target).filter(|u| u.alive()) {
                let t = self.s.tick;
                self.s.effects.grant_flying_shield(h.target, u, t, h);
            }
        }
        let mut procs = Vec::new();
        let mut ledger = Ledger::default();
        let mut batch = Vec::with_capacity(hits.len());
        for (i, h) in hits.iter().enumerate() {
            if h.tag != AttackTag::Shield
                && !self.avoid_contact(h)
                && let Some(p) = self.incoming(h, i as u64, true)
            {
                for id in [p.source, p.target] {
                    if let Some(balance) = self.ledger_balance(id) {
                        ledger.health.insert(id, balance);
                    }
                }
                batch.push(p)
            }
        }
        for b in &self.s.barriers {
            ledger.resources.insert(b.id, b.capacity);
        }
        let mut result = resolve(&ledger, &batch, Limits::default()).map_err(|e| {
            if matches!(e, Fault::Budget { .. }) {
                Reject::Capacity
            } else {
                Reject::InvalidConfig
            }
        })?;
        // Internal IDs survive bounded follow-up batches and replay. Team
        // streams retain separate counters so fog never leaks through gaps.
        let base = self.s.event_serial;
        let last = base
            .checked_add(result.entries.len() as u64)
            .ok_or(Reject::Capacity)?;
        for entry in &mut result.entries {
            entry.event_id += base;
            let impact = &mut hits[entry.root as usize];
            // A lethal basic can contain inline item damage. Compare its
            // direct part against the actual shield + HP loss before writing
            // balances back. No second proposal, crit roll or on-hit callback.
            if entry.lethal && entry.parent.is_none() && impact.strike.is_some() {
                let direct = self
                    .incoming(impact, entry.root, false)
                    .expect("admitted impact")
                    .amount;
                if let Some(strike) = &mut impact.strike {
                    strike.needed_item_damage = direct + 1e-9 < entry.absorbed + entry.loss;
                }
            }
            if let Some(local_parent) = entry.parent_event_id {
                entry.parent_event_id = Some(base + local_parent);
                entry.root_event_id = base + local_parent;
                // Reflection is a new ledger hit, not another application of the original formula.
                let amount = entry.loss + entry.absorbed + entry.overkill;
                let mut bounce =
                    Impact::spell(entry.source, entry.target, amount, DamageType::True);
                bounce.reflected = true;
                bounce.tag = AttackTag::Proc;
                entry.context =
                    Some(self.damage_context(&bounce, DamageType::True, amount, amount));
            } else {
                entry.root_event_id = entry.event_id;
            }
            if let Some(cause) = impact.cause {
                entry.root_event_id = cause.root;
                if entry.parent_event_id.is_none() {
                    entry.parent_event_id = Some(cause.parent)
                }
                entry.depth = entry
                    .depth
                    .checked_add(cause.depth)
                    .ok_or(Reject::Capacity)?;
            }
            self.dispatch.account(
                entry.root_event_id,
                entry.depth,
                self.s.tick,
                impact.producer,
                impact.cast,
            )?;
        }
        self.s.event_serial = last;
        let mut deaths = std::collections::VecDeque::new();
        // Fix event audiences before deaths change vision.
        for entry in &result.entries {
            self.emit(EventKind::Hit, entry.source, Some(entry.target), entry.loss);
            if entry.lethal
                && let Some(pending) = self.begin_death(entry)
            {
                deaths.push_back(pending)
            }
        }
        let mut stat_changes = 0u16;
        for (id, balance) in &result.ledger.health {
            let u = &mut self.s.units[*id];
            let personal = self.s.effects.personal_shield(*id, u, self.s.tick);
            self.s
                .effects
                .spend(*id, u, Status::MagicOnly, balance.magic_only, self.s.tick);
            u.magic_only = balance.magic_only;
            u.hp = balance.hp;
            u.overheal = balance.overheal;
            u.stone = u.stone.min(balance.shield);
            let ordinary = balance.shield - u.stone;
            self.s
                .effects
                .spend(*id, u, Status::Shield, ordinary, self.s.tick);
            self.s.effects.spend(
                *id,
                u,
                Status::MagicShield,
                balance.magic_shield,
                self.s.tick,
            );
            let remaining = u.shield;
            u.shield = ordinary;
            u.magic_shield = balance.magic_shield;
            if personal
                && !self.s.effects.personal_shield(*id, u, self.s.tick)
                && let Some(i) = u.seat
            {
                stat_changes |= 1 << i;
            }
            if ledger.health[id].threshold_shield.is_some()
                && balance.threshold_shield.is_none()
                && let Some(i) = u.seat
            {
                let hero = &mut self.s.heroes[i as usize];
                let passive = self.rules.passive(hero.champion);
                let rule = passive.effect(Trigger::BeforeDamage);
                let t = self.s.tick;
                hero.restart_passive(t, passive.cooldown(1));
                if ordinary > remaining {
                    self.s.effects.apply(
                        *id,
                        u,
                        *id,
                        t,
                        Status::Shield,
                        t + rule.duration(),
                        ordinary - remaining,
                    );
                }
            } else if ledger.health[id].lifeline.is_some()
                && balance.lifeline.is_none()
                && let Some(i) = u.seat
            {
                let d = self.rules.items[&3053].effect(Trigger::OnLowHealth);
                let ticks = d.duration();
                let t = self.s.tick;
                self.s.heroes[i as usize]
                    .gear
                    .ready
                    .insert(3053, t + d.cooldown());
                if ordinary > remaining {
                    self.s.effects.decaying(
                        *id,
                        u,
                        *id,
                        t,
                        Status::Shield,
                        ordinary - remaining,
                        ticks,
                    );
                }
            }
            if !balance.block {
                u.block_until = 0
            }
        }
        while stat_changes != 0 {
            self.refresh_stats(stat_changes.trailing_zeros() as usize);
            stat_changes &= stat_changes - 1;
        }
        for b in &mut self.s.barriers {
            b.capacity = result.ledger.resources[&b.id];
        }
        // A mark applied by one member of this batch cannot amplify a sibling hit.
        if !self.s.effects.marks.is_empty() {
            for entry in &result.entries {
                if !entry.blocked && entry.parent.is_none() {
                    self.marked_magic(entry, &hits[entry.root as usize], &mut procs);
                }
            }
        }
        let mut help_calls = Vec::new();
        for entry in &result.entries {
            if entry.loss + entry.absorbed > 0.
                && let Some(i) = self.s.units[entry.target].seat
            {
                self.s.heroes[i as usize].buffs.last_damage = self.s.tick;
            }
            if !entry.blocked && entry.parent.is_none() {
                let h = &hits[entry.root as usize];
                let start = procs.len();
                self.on_defense_contact(h, entry);
                // A physical bleed can stack armor reduction without
                // rerunning the on-hit or ability hooks that produced it.
                if h.damage_type == DamageType::Physical {
                    self.apply_carve(h, entry);
                }
                if !matches!(
                    h.tag,
                    AttackTag::Periodic
                        | AttackTag::Summoner
                        | AttackTag::Proc
                        | AttackTag::Companion
                        | AttackTag::Obelisk
                ) {
                    if !entry.cc_blocked {
                        self.contact_effects(h);
                    }
                    self.lane_reactions(h, entry, &mut procs);
                    self.soul_proc(h, entry, &mut procs);
                    self.objective_hits(entry, h);
                    self.item_contact(entry, h, &mut procs);
                    self.gear_reactions(h, entry);
                    self.combat_items(h, entry, &mut procs);
                    self.skill_contact(entry, h, &mut procs)
                }
                for proc in &mut procs[start..] {
                    proc.cause = Some(DamageCause {
                        root: entry.root_event_id,
                        parent: entry.event_id,
                        depth: entry.depth + 1,
                    });
                }
            }
            if entry.loss > 0. {
                if entry.parent.is_none()
                    && self.s.battle.is_some()
                    && self.s.units[entry.target].kind == Kind::Hero
                    && self.calls_for_help(entry, &hits[entry.root as usize])
                {
                    help_calls.push((entry.source, entry.target));
                }
                self.damage_event(entry, &mut deaths)
            }
        }
        debug_assert!(deaths.is_empty());
        if !help_calls.is_empty() {
            self.alert_minions(&help_calls);
        }
        self.trace.extend(result.entries);
        Ok(procs)
    }
    fn contact_effects(&mut self, h: &Impact) {
        let t = self.tick();
        let id = h.target;
        let source = self
            .s
            .units
            .get(h.owner)
            .and_then(|u| u.seat)
            .map(|i| &self.s.heroes[i as usize]);
        let u = &mut self.s.units[id];
        if !Capabilities::of(u.kind).control()
            || !u.alive()
            || u.immune_until > t
            || u.monster.is_some_and(|m| m.epic())
        {
            return;
        }
        if let Some(hero) = source.filter(|h| h.champion == Champion::Ashe)
            && u.slow_immune <= t
        {
            let def = self.rules.passive(hero.champion);
            let frost = def.effect(Trigger::OnHit);
            let min = frost.stat(1);
            let slow = min + (frost.stat(2) - min) * (hero.level - 1) as f64 / 17.;
            let curve = if h.critical || h.tag == AttackTag::Volley && u.kind == Kind::Hero {
                let rule = def.effect(Trigger::OnCriticalHit);
                let ticks = rule.duration();
                SlowCurve::Amplified {
                    until: t + ticks,
                    ticks,
                    multiplier: rule.slow_multiplier(),
                }
            } else {
                SlowCurve::Constant
            };
            self.s
                .effects
                .slow(id, u, h.owner, t, slow, frost.duration(), curve);
        }
        if let Some((shred, duration)) = h.shred {
            self.s
                .effects
                .apply(id, u, h.owner, t, Status::Shred, t + duration, shred)
        }
        if h.stun > 0
            && let Some(k) = h.skill
            && self
                .rules
                .spell(k.champion, k.slot)
                .is_some_and(|s| s.controls(ControlKind::KnockDown))
            && let Some(seat) = u.seat
        {
            self.s.heroes[seat as usize].runtime.dash = None;
        }
        if h.stun > 0 {
            self.s.effects.apply(
                id,
                u,
                h.owner,
                t,
                Status::Stun,
                t + u.control(t, h.stun),
                0.,
            );
            if !u.locked_strike(&self.s.heroes, &self.rules, t) {
                u.interrupt_basic()
            }
        }
        if h.silence > 0 {
            self.s.effects.apply(
                id,
                u,
                h.owner,
                t,
                Status::Silence,
                t + u.control(t, h.silence),
                0.,
            )
        }
        // Instant interruption is a contact, not a timed silence. This code
        // runs after the target, immunity and control shield checks.
        if h.projectile
            && let Some(k) = h.skill
            && let Some(seat) = u.seat
            && self.rules.spell(k.champion, k.slot).is_some_and(|a| {
                a.listeners(
                    h.producer.or_else(|| a.producer(Trigger::OnRelease)),
                    &[Trigger::OnProjectileHit],
                )
                .any(|r| {
                    r.conditions.is_empty()
                        && r.target == definitions::Recipient::HitTarget
                        && r.basic_effects.iter().any(|op| {
                            matches!(
                                op,
                                BasicEffect::Control {
                                    kind: ControlKind::InterruptChannel,
                                    policy: None
                                }
                            )
                        })
                })
            })
            && matches!(
                self.phase(seat as usize),
                Some(crate::phase_runtime::SpellPhase::Channel(_))
            )
        {
            self.finish_channel(seat as usize, false, true);
        }
    }
    fn calls_for_help(&self, e: &Applied, h: &Impact) -> bool {
        let Some(a) = self.s.units.get(e.source) else {
            return false;
        };
        let team = self.s.units[e.target].team;
        a.kind == Kind::Hero
            && a.team == team.opp()
            && a.alive()
            && (matches!(
                h.tag,
                AttackTag::Basic | AttackTag::Flurry | AttackTag::Echo
            ) || h.skill.is_some_and(|k| {
                self.rules.spell(k.champion, k.slot).is_some_and(|spell| {
                    matches!(spell.aim(), Aim::Enemy | Aim::Any) || spell.on_hit()
                })
            }))
            && self.visible(team, a)
    }
    fn damage_event(
        &mut self,
        e: &Applied,
        deaths: &mut std::collections::VecDeque<crate::public::PendingDeath>,
    ) {
        if self.s.cfg.map == MapKind::Rift {
            self.break_travel(e.target);
            if let Some(a) = self.s.units.get(e.source)
                && a.pos.distance(self.s.units[e.target].pos)
                    <= self.rules.general.homeguard.combat_radius
            {
                self.break_travel(e.source)
            }
        }
        let t = self.tick();
        let source = self.s.units.get(e.source);
        let interrupts = source.is_some_and(|a| {
            matches!(a.kind, Kind::Hero | Kind::Turret) || a.monster.is_some_and(|m| m.epic())
        });
        let credit = e
            .credited
            .and_then(|id| self.s.units.get(id))
            .and_then(|a| a.seat);
        if e.lethal
            && let Some(i) = credit
            && (self.s.units[e.target].kind.minion()
                || self.s.units[e.target].kind == Kind::Monster)
        {
            self.essence(i as usize, false);
        }
        if e.lethal
            && let Some(i) = credit
            && let Some(p) = self.rules.try_passive(self.s.heroes[i as usize].champion)
        {
            let h = &mut self.s.heroes[i as usize];
            let v = &self.s.units[e.target];
            if v.team != Team::of(i)
                && !matches!(v.kind, Kind::Ward | Kind::Inhibitor | Kind::Nexus)
            {
                for d in p.listeners(None, &[Trigger::OnKill]) {
                    if let [
                        BasicEffect::Heal { .. },
                        BasicEffect::RestoreMana(policies::Mana::Level { by_level }),
                    ] = d.basic_effects.as_slice()
                    {
                        let u = &mut self.s.units[h.id];
                        if u.alive() {
                            let amount = d.damage(Inputs {
                                level: h.level,
                                ..Default::default()
                            });
                            u.hp = (u.hp + amount * u.healing(t)).min(u.max_hp);
                            h.mana = (h.mana + by_level[usize::from(h.level - 1)]).min(h.max_mana);
                        }
                    }
                }
            }
        }
        if e.lethal && self.s.units[e.target].kind == Kind::Hero {
            self.on_execution(e.target)
        }
        if self.s.units[e.target].kind == Kind::Ward {
            self.s.units[e.target].regen_at_ms =
                elapsed_ms(t) + self.rules.items[&2055].ward_spec().regen_delay_ms;
        }
        self.jungle_event(e, credit);
        self.lane_event(e, credit);
        if e.lethal
            && let Some(seat) = self.s.units[e.target].seat
        {
            let i = seat as usize;
            self.close_toggle(i, fields::ToggleEnd::SourceLost);
            if let Some(b) = self.s.heroes[i].runtime.form {
                self.s.units[e.target].radius =
                    self.rules.champions[self.s.heroes[i].champion as usize].radius;
                self.s.magic.areas.retain(|a| {
                    a.spell.owner != e.target
                        || a.spell.cast != b.cast
                        || a.spell.owner_life != b.life
                });
            }
        }
        let u = &mut self.s.units[e.target];
        if let Some(v) = u.seat {
            let h = &mut self.s.heroes[v as usize];
            if let Some(source) = credit
                && source != v
                && Team::of(source) != u.team
            {
                h.contributors[source as usize] = Some(t);
                h.last_player = Some(source);
            }
            h.recall_until = 0;
            if h.champion == Champion::Garen && interrupts {
                h.restart_passive(t, self.rules.passive(h.champion).cooldown(1))
            }
            if e.lethal {
                h.deaths += 1;
                h.respawn_tick = t + crate::economy::respawn(&self.rules.general, h.level, t);
                h.cast = None;
                h.finish_empower_cooldown(t, &self.rules, self.s.battle.as_ref(), Team::of(v));
                if let Some(d) = h.runtime.defense.take() {
                    h.finish_effect_cooldown(d.inv, t, &self.rules, self.s.battle.as_ref());
                }
                if let Some(p) = h.runtime.phase.take() {
                    h.finish_effect_cooldown(p.inv, t, &self.rules, self.s.battle.as_ref());
                }
                let last_toggle_end = h.runtime.last_toggle_end;
                h.runtime = spell_effects::Runtime {
                    last_toggle_end,
                    ..Default::default()
                };
                h.spin = None;
                h.q_until = 0;
                h.focus = 0;
                self.s.effects.potions[v as usize] = None;
                u.swing = None;
                u.order = Order::Idle;
                let (killer, assists) = self.score_champion(v as usize);
                let pending = deaths.pop_front().expect("lethal hero entry");
                self.finish_death(pending, e, killer, assists);
            }
        }
        if e.lethal
            && let Some(i) = credit
        {
            let a = &mut self.s.heroes[i as usize];
            if a.champion == Champion::Garen
                && a.rank[1] > 0
                && a.courage
                    < self
                        .rules
                        .spell(a.champion, Slot::W)
                        .unwrap()
                        .effect(Trigger::OnKill)
                        .gained_resists()
                        .0
            {
                a.courage += 1;
                self.refresh_stats(i as usize)
            }
        }
    }
}
