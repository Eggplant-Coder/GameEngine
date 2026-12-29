use crate::{
    combat::{AttackTag, DamageType, Impact},
    resolution::Applied,
    spellbook::*,
    state::CastState,
    *,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Runtime {
    // Changes only for accepted orders, never for queued or rejected input.
    pub order_revision: u64,
    /// Last completed basic attack, bound to the original target's life.
    pub recent_basic: Option<(EntityId, u32, u32)>,
    pub puddle_cooldown: u32,
    pub empowered: Option<(Invocation, u32)>,
    pub empowered_used: u8,
    /// Empowered attack slot and unmodified milliseconds, held until consumption.
    pub delayed_cooldown: Option<(Slot, u32)>,
    pub attack_speed_source: Option<(Slot, u8, u32)>,
    pub challenge: Option<crate::reactions::Challenge>,
    pub lock: u32,
    pub locks: Vec<crate::phase_runtime::ActionLease>,
    pub stacks: u8,
    pub dash: Option<crate::mobility::Dash>,
    pub recasts: u8,
    pub recast_until: u32,
    pub recast_ready: u32,
    pub pending: Option<(Invocation, u32)>,
    pub guard: u32,
    pub expires: u32,
    pub phase: Option<crate::phase_runtime::ActivePhase>,
    pub rejuvenation: Option<crate::fields::Rejuvenation>,
    pub defense: Option<crate::reactions::Defense>,
    pub returning: Option<Invocation>,
    pub return_until: u32,
    pub toggle: Option<Invocation>,
    pub toggle_paid_at: Option<u32>,
    pub last_toggle_end: Option<(u64, crate::fields::ToggleEnd)>,
    pub form: Option<crate::fields::Form>,
    pub grab: Option<(Invocation, EntityId, u32, u32)>,
    pub execution: Option<(EntityId, u32)>,
    pub alpha: Option<crate::yi::Alpha>,
    pub echo: Option<(EntityId, u32, u32)>,
    pub wuju: u32,
    pub ultimate: u32,
}
impl World {
    pub(crate) fn custom_spell(
        &mut self,
        i: usize,
        c: CastState,
        inv: Invocation,
        hits: &mut Vec<Impact>,
    ) {
        let t = self.s.tick;
        if inv.key.champion == Champion::Vi {
            self.vi_spell(i, c, inv);
            return;
        }
        if inv.key.champion == Champion::Darius {
            self.darius_spell(i, c, inv, hits);
            return;
        }
        if inv.key.champion == Champion::MasterYi {
            self.yi_spell(i, c, inv);
            return;
        }
        if inv.key.champion == Champion::Morgana && c.slot == Slot::R {
            let v = |name| inv.stat(&self.rules, name);
            let tether = inv.read(&self.rules).effect(Trigger::OnRelease);
            let until = t + tether.duration_at(inv.key.rank);
            let u = &mut self.s.units[inv.owner];
            self.s.effects.apply(
                inv.owner,
                u,
                inv.owner,
                t,
                Status::Haste,
                until,
                tether.modifier(StatChange::MoveSpeed, inv.key.rank),
            );
            for h in &self.s.heroes {
                let b = &self.s.units[h.id];
                if b.alive()
                    && b.team != inv.team
                    && b.untargetable <= t
                    && inv.pos.distance(b.pos) <= v("radius")
                {
                    let link = Link {
                        spell: inv,
                        owner: inv.owner,
                        victim: h.id,
                        until,
                        life: b.life,
                    };
                    self.s.magic.links.push(link);
                    hits.push(inv.hit(&self.rules, h.id))
                }
            }
        }
        if inv.key.champion == Champion::Leona && c.slot == Slot::W {
            let r = &mut self.s.heroes[i].runtime;
            r.guard = t + inv
                .read(&self.rules)
                .effect(Trigger::OnRelease)
                .duration_at(inv.key.rank);
            r.pending = Some((inv, r.guard));
            self.refresh_stats(i);
        }
    }
    pub(crate) fn blink(&mut self, mut inv: Invocation) {
        let range = inv.stat(&self.rules, "range");
        let u = &mut self.s.units[inv.owner];
        let mut p = inv.pos.towards(inv.point, range);
        if self.s.battle.is_some() {
            p = rift().reachable(p, u.path_radius, u.team)
        }
        u.pos = p;
        u.previous = p;
        u.path = Default::default();
        inv.pos = p;
        self.rebuild_index();
        self.movement_arrived(inv);
    }
    pub(crate) fn movement_arrived(&mut self, inv: Invocation) {
        if !self
            .s
            .units
            .get(inv.owner)
            .is_some_and(|u| u.alive() && u.life == inv.owner_life)
        {
            return;
        }
        if inv
            .read(&self.rules)
            .listeners(inv.producer, &[Trigger::OnArrival])
            .any(|rule| {
                matches!(
                    rule.basic_effects.first(),
                    Some(BasicEffect::SendProjectile(_))
                )
            })
        {
            self.route_ops(inv, Trigger::OnArrival, dispatch::Payload::Launch, None);
            self.flush_launch();
        }
        let def = inv.read(&self.rules);
        if def
            .listeners(inv.producer, &[Trigger::OnArrival])
            .any(|r| r.target == definitions::Recipient::AreaEnemies)
        {
            let t = self.tick();
            self.s.magic.areas.push(Area {
                spell: inv,
                point: inv.pos,
                start: t,
                until: t + 1,
                pulses: None,
                manual: false,
            });
        }
        if let Some(seat) = self.s.units[inv.owner].seat {
            let mut dirty = false;
            for rule in def.listeners(inv.producer, &[Trigger::OnArrival]) {
                if let Some(BasicEffect::ModifyStat {
                    stat: StatChange::AttackSpeed,
                    scaling,
                    ..
                }) = rule.basic_effects.first()
                    && rule.target == definitions::Recipient::Owner
                    && rule.conditions.is_empty()
                {
                    let h = &mut self.s.heroes[seat as usize];
                    let t = self.s.tick;
                    let until = t + rule.duration_at(inv.key.rank);
                    let base = &self.rules.champions[h.champion as usize];
                    let bonus = base.as_up * self.rules.general.growth(h.level) + h.item_as;
                    let amount = rule.stat(inv.key.rank)
                        + scaling.as_ref().map_or(0., |s| {
                            inv.ap * s.ap_ratio.unwrap_or(0.)
                                + bonus * s.non_buff_bonus_attack_speed_ratio.unwrap_or(0.)
                        });
                    self.s.effects.apply(
                        inv.owner,
                        &mut self.s.units[inv.owner],
                        inv.owner,
                        t,
                        Status::AttackSpeed,
                        until,
                        amount,
                    );
                    h.runtime.attack_speed_source = Some((inv.key.slot, def.rule_id(rule), until));
                    dirty = true;
                }
                if let Some(BasicEffect::UpdateCounter(counter)) = rule.basic_effects.first()
                    && let Some(amount) = counter.add
                    && let Some(stacking) = rule.stacking
                {
                    let r = &mut self.s.heroes[seat as usize].runtime;
                    r.stacks = inv
                        .precast_stacks
                        .saturating_add(amount.min(255) as u8)
                        .min(stacking.max);
                    r.expires = self.s.tick + rule.duration_at(inv.key.rank);
                }
            }
            if dirty {
                self.refresh_stats(seat as usize);
            }
        }
    }
    pub(crate) fn launch_marked(&mut self, inv: Invocation) {
        let p = inv.pos;
        let radius = inv.stat(&self.rules, "radius");
        let target = self
            .s
            .units
            .iter()
            .filter_map(|(id, v)| {
                if !self.spell_candidate(v, inv.team, Applies::Enemies) {
                    return None;
                }
                let d = p.distance(v.pos);
                let marked = self.mark_index(inv.owner, id, MarkKind::Flux).is_some();
                (d <= radius).then_some((!marked, d, v.serial, id))
            })
            .min_by(|a, b| a.partial_cmp(b).unwrap());
        if let Some((_, _, _, id)) = target {
            self.launch(inv, Some(id), inv.power(&self.rules))
        }
    }
    // A new hit extends the existing schedule, never restarting its phase.
    fn add_charge(&mut self, owner: EntityId, target: EntityId, slot: Slot, period: u32) {
        let kind = MarkKind::PulseCharges(slot);
        let t = self.s.tick;
        let index = self.mark_index(owner, target, kind);
        if let Some(i) = index {
            let m = &mut self.s.effects.marks.get_mut(&target).unwrap()[i];
            if let Some(n) = m.stacks.checked_add(1)
                && let Some(clock) = &mut m.pulses
            {
                m.stacks = n;
                clock.extend_ms(period);
                m.until = clock.end();
            }
        } else {
            let clock = clock::PulseSchedule::from_ms(t, period, period, period);
            self.s.effects.write_mark(
                Mark {
                    id: 0,
                    start: t,
                    owner,
                    target,
                    life: self.s.units[target].life,
                    kind,
                    until: clock.end(),
                    stacks: 1,
                    amount: 0.,
                    pulses: Some(clock),
                },
                None,
            );
        }
    }

    fn pulse_charges(&mut self, hits: &mut Vec<Impact>) {
        for m in self.s.effects.marks.values_mut().flatten() {
            let MarkKind::PulseCharges(slot) = m.kind else {
                continue;
            };
            let Some(tick) = m.pulses.as_mut().and_then(|clock| clock.pop(self.s.tick)) else {
                continue;
            };
            let Some(owner) = self.s.units.get(m.owner).and_then(|u| u.seat) else {
                continue;
            };
            if !self
                .s
                .units
                .get(m.target)
                .is_some_and(|u| u.life == m.life && u.alive())
            {
                continue;
            }
            let hero = &self.s.heroes[owner as usize];
            let rank = hero.rank[slot.index()];
            let def = self.rules.spell(hero.champion, slot).unwrap();
            let pulse = def.effect(Trigger::OnMarkPulse);
            let damage = pulse.damage(Inputs {
                rank,
                ap: hero.ap,
                max_mana: hero.max_mana,
                ..Default::default()
            });
            let mut h = Impact::periodic(
                m.owner,
                m.target,
                damage,
                pulse.damage_school().into(),
                m.id,
                tick,
            );
            h.tag = AttackTag::Spell;
            h.skill = Some(SpellKey {
                champion: hero.champion,
                slot,
                rank,
            });
            h.contact_event = Some(Trigger::OnMarkPulse);
            h.producer = Some(def.rule_id(def.effect(Trigger::OnHit)));
            hits.push(h);
            m.stacks -= 1;
        }
    }
    pub(crate) fn skill_clocks(&mut self, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        self.blood_ticks(hits);
        self.pulse_charges(hits);
        self.expire_attached(hits);
        let units = &mut self.s.units;
        self.s.effects.marks.retain(|&target, list| {
            list.retain(|m| {
                m.until > t
                    && units
                        .get(target)
                        .is_some_and(|u| u.alive() && u.life == m.life)
            });
            !list.is_empty()
        });
        self.s.magic.links.retain(|link| {
            let Some(source) = units.get(link.owner) else {
                return false;
            };
            if !source.alive() {
                return false;
            }
            let pos = source.pos;
            let Some(v) = units.get_mut(link.victim) else {
                return false;
            };
            let inv = link.spell;
            let d = |k| inv.stat(&self.rules, k);
            if !v.alive() || v.life != link.life || v.pos.distance(pos) > d("tether") {
                return false;
            }
            if t >= link.until {
                let mut h = inv.hit(&self.rules, link.victim);
                h.stun = inv
                    .read(&self.rules)
                    .effect(Trigger::OnTetherEnd)
                    .duration_at(inv.key.rank);
                hits.push(h);
                if let Some(mode) = inv
                    .read(&self.rules)
                    .effect(Trigger::WhileTethered)
                    .unit_detection()
                {
                    sight::grant(
                        &mut self.s.sight_sources,
                        link.victim,
                        v,
                        inv.team,
                        mode,
                        t + h.stun,
                    );
                }
                return false;
            }
            if v.magic_until <= t || v.magic_shield == 0. {
                self.s.effects.slow(
                    link.victim,
                    v,
                    link.owner,
                    t,
                    inv.read(&self.rules)
                        .effect(Trigger::WhileTethered)
                        .stat(inv.key.rank),
                    2,
                    SlowCurve::Constant,
                )
            }
            true
        });
    }
    pub(crate) fn mark_index(
        &self,
        owner: EntityId,
        target: EntityId,
        kind: MarkKind,
    ) -> Option<usize> {
        self.s.effects.marks_on(target).iter().position(|m| {
            m.target == target
                && m.owner == owner
                && m.kind == kind
                && m.until > self.s.tick
                && self.s.units.get(target).is_some_and(|u| u.life == m.life)
        })
    }
    pub(crate) fn mark(
        &mut self,
        owner: EntityId,
        target: EntityId,
        kind: MarkKind,
        duration: u32,
        amount: f64,
    ) {
        if !self.s.units[target].alive() {
            return;
        }
        let value = Mark {
            id: 0,
            start: self.s.tick,
            owner,
            target,
            kind,
            life: self.s.units[target].life,
            until: self.s.tick + duration,
            stacks: 1,
            amount,
            pulses: None,
        };
        let index = self.mark_index(owner, target, kind);
        self.s.effects.write_mark(value, index);
    }
    pub(crate) fn proc(h: &Impact, amount: f64, school: DamageType) -> Impact {
        let mut p = Impact::spell(h.owner, h.target, amount, school);
        p.tag = AttackTag::Proc;
        p
    }
    pub(crate) fn gain_stacks(
        &mut self,
        i: usize,
        slot: Option<Slot>,
        event: Trigger,
        large: bool,
    ) {
        let c = self.s.heroes[i].champion;
        let Some(def) = (match slot {
            Some(s) => self.rules.spell(c, s),
            None => self.rules.try_passive(c),
        }) else {
            return;
        };
        let mut bonus = 0;
        for e in def.matching(&[event]) {
            if let BasicEffect::UpdateCounter(c) = &e.basic_effects[0]
                && c.permanent == Some(true)
                && c.max.is_none()
                && let Some(amount) = c.add
            {
                bonus += u32::from(if large {
                    c.hero_large_minion_or_large_monster_add.unwrap_or(amount)
                } else {
                    amount
                });
            }
        }
        if bonus > 0 {
            let hero = &mut self.s.heroes[i];
            hero.permanent_stacks = hero.permanent_stacks.saturating_add(bonus);
            self.refresh_stats(i);
        }
    }
    /// Read all marks from the pre-reaction state. Allied magic triggers
    /// damage credited to the mark owner, never to the last magic attacker.
    pub(crate) fn marked_magic(&self, entry: &Applied, h: &Impact, out: &mut Vec<Impact>) {
        let Some(ctx) = entry.context.filter(|ctx| {
            ctx.damage_type == DamageType::Magic && !ctx.reflected && ctx.pre_mitigation > 0.
        }) else {
            return;
        };
        for mark in self.s.effects.marks_on(h.target) {
            let MarkKind::Passive(key) = mark.kind else {
                continue;
            };
            if mark.until <= self.tick() || mark.life != ctx.target_life {
                continue;
            }
            let Some(caster) = self.s.units.get(mark.owner) else {
                continue;
            };
            let Some(seat) = caster.seat else { continue };
            if self
                .s
                .units
                .get(h.owner)
                .is_none_or(|u| u.team != caster.team)
            {
                continue;
            }
            let Some(passive) = self
                .rules
                .try_passive(self.s.heroes[seat as usize].champion)
            else {
                continue;
            };
            let Some(BasicEffect::Mark { name, .. }) = passive
                .effects
                .get(key as usize)
                .and_then(|d| d.basic_effects.first())
            else {
                continue;
            };
            for rule in passive.listeners(None, &[Trigger::OnIncomingMagicDamage]) {
                if !matches!(rule.conditions.as_slice(),[Condition::HasMark(required)] if name==required)
                {
                    continue;
                }
                let amount = rule.damage(Inputs {
                    pre_mitigation_magic: ctx.pre_mitigation,
                    ..Default::default()
                });
                let mut hit = Self::proc(h, amount, rule.damage_school().into());
                hit.owner = mark.owner;
                hit.cause = Some(resolution::DamageCause {
                    root: entry.root_event_id,
                    parent: entry.event_id,
                    depth: entry.depth + 1,
                });
                out.push(hit);
            }
        }
    }
    fn refresh_passive_marks(&mut self, champ: Champion, h: &Impact) {
        let Some(passive) = self.rules.try_passive(champ) else {
            return;
        };
        let event = if h.tag == AttackTag::Basic {
            Trigger::OnHit
        } else if h.skill.is_some() {
            Trigger::OnAbilityDamage
        } else {
            return;
        };
        let Some(def) = passive
            .listeners(None, &[Trigger::OnHit])
            .find(|d| matches!(d.basic_effects.first(), Some(BasicEffect::Mark { .. })))
        else {
            return;
        };
        let BasicEffect::Mark { name, .. } = &def.basic_effects[0] else {
            return;
        };
        let kind = MarkKind::Passive(passive.rule_id(def));
        let apply = passive.listeners(None, &[event]).any(|rule| {
            let supported = match &rule.basic_effects[0] {
                BasicEffect::Mark {
                    name: key, mode, ..
                } => {
                    key == name
                        && (*mode != policies::MarkMode::Refresh
                            || self.mark_index(h.owner, h.target, kind).is_some())
                }
                _ => false,
            };
            supported
                && rule.conditions.iter().all(|c| match c {
                    Condition::BasicAttack | Condition::BeforeOnHit => h.tag == AttackTag::Basic,
                    Condition::AfterDamage => true,
                    Condition::FromSpell(n) => h.skill.is_some_and(|key| {
                        self.rules
                            .spell(key.champion, key.slot)
                            .is_some_and(|a| a.name == *n)
                    }),
                    Condition::HasMark(n) => {
                        n == name && self.mark_index(h.owner, h.target, kind).is_some()
                    }
                    _ => false,
                })
        });
        if apply {
            self.mark(h.owner, h.target, kind, def.duration(), 0.)
        }
    }
    pub(crate) fn skill_contact(&mut self, e: &Applied, h: &Impact, bonus: &mut Vec<Impact>) {
        let Some(i) = self
            .s
            .units
            .get(h.owner)
            .and_then(|a| a.seat)
            .map(usize::from)
        else {
            return;
        };
        let t = self.s.tick;
        let team = Team::of(i as u8);
        // Keep damage and target control from an already launched spell. Its
        // owner-side refunds must not modify a later life in the same slot.
        let same_life = h
            .cast_life
            .is_none_or(|life| life == self.s.units[h.owner].life);
        let target = h.target;
        let v = &self.s.units[target];
        if v.team == team || (v.kind == Kind::Ward && h.strike.is_none()) {
            return;
        }
        let ward = v.kind == Kind::Ward;
        if let Some(key) = h.skill {
            let large = matches!(v.kind, Kind::Siege | Kind::Super)
                || v.monster.is_some_and(|m| {
                    !matches!(
                        m,
                        MonsterKind::Pup
                            | MonsterKind::Chick
                            | MonsterKind::Krug
                            | MonsterKind::MiniKrug
                    )
                });
            let vkind_for_counter = v.kind;
            let hero_hit = v.kind == Kind::Hero;
            if hero_hit {
                self.gain_stacks(i, None, Trigger::OnSpellHit, false);
            }
            if e.lethal
                && same_life
                && key.champion == self.s.heroes[i].champion
                && let Some(def) = self.rules.spell(key.champion, key.slot)
                && let Some(plan) = def.strike()
            {
                let rule = &def.effects[usize::from(plan.kill)];
                if rule.conditions.iter().all(|condition| match condition {
                    Condition::KilledWith(parameters::AttackSource::EmpoweredBasicAttack) => {
                        h.tag == AttackTag::Basic
                            && h.contact_event == Some(Trigger::OnEmpoweredHit)
                            && h.cast.is_some()
                            && h.producer == Some(plan.source)
                            && h.strike.is_some()
                    }
                    Condition::Exclude(kinds) => kinds.iter().all(|exclude| match exclude {
                        parameters::Exclusion::NonTurretStructure => {
                            !vkind_for_counter.structure() || vkind_for_counter == Kind::Turret
                        }
                        parameters::Exclusion::SecondaryDamage => {
                            e.parent_event_id.is_none()
                                && h.cause.is_none()
                                && !h.area
                                && !h.reflected
                                && h.strike.is_some_and(|s| !s.needed_item_damage)
                        }
                        // Plants aren't represented by any current unit group.
                        // An unknown future kind must opt in to kill credit.
                        parameters::Exclusion::JunglePlant => {
                            vkind_for_counter.minion()
                                || vkind_for_counter.structure()
                                || matches!(
                                    vkind_for_counter,
                                    Kind::Hero | Kind::Monster | Kind::Summon | Kind::Ward
                                )
                        }
                        _ => false,
                    }),
                    _ => false,
                }) && let BasicEffect::UpdateCounter(c) = &rule.basic_effects[0]
                {
                    let add = if large || hero_hit {
                        c.hero_large_minion_or_large_monster_add
                    } else {
                        c.add
                    };
                    let stacks = &mut self.s.heroes[i].permanent_stacks;
                    *stacks = stacks.saturating_add(u32::from(add.expect("compiled stack count")));
                }
            }
            if e.lethal && h.projectile {
                self.gain_stacks(i, Some(key.slot), Trigger::OnKill, large);
            }
        }
        if ward {
            return;
        }
        self.refresh_passive_marks(self.s.heroes[i].champion, h);
        if same_life && h.tag == AttackTag::Basic && self.s.units[target].kind == Kind::Hero {
            self.contact_mark(i, target, None);
        }
        let v = &self.s.units[target];
        let hero = &self.s.heroes[i];
        let champ = hero.champion;
        let rank = hero.level;
        let ap = hero.ap;
        let bad = hero.bonus_ad;
        let spell = h.skill.map(|k| k.slot);
        let basic = h.tag == AttackTag::Basic;
        let vkind = v.kind;
        let monster = v.monster;
        let valid_passive = !vkind.structure() && v.alive();
        // Settle this only on a landed ordinary attack. An empower may
        // already have been consumed at release, so consult the hit tag.
        let mut charge = None;
        if basic && same_life && valid_passive {
            for slot in Slot::ALL {
                let rank = hero.rank[slot.index()];
                if rank == 0 {
                    continue;
                }
                let Some(d) = self.rules.spell(champ, slot) else {
                    continue;
                };
                use crate::composition::{Plan, reactive::Contract};
                match d.composition() {
                    Some(Plan::Reactive(Contract::PulseCharges))
                        if hero.ready[slot.index()] <= t =>
                    {
                        charge = Some((slot, d.effect(Trigger::OnMarkPulse).interval_ms));
                    }
                    Some(Plan::Reactive(Contract::EmpoweredMana))
                        if h.contact_event != Some(Trigger::OnEmpoweredHit) =>
                    {
                        let rule = d.effect(Trigger::OnHit);
                        let amount = rule.damage(Inputs {
                            rank,
                            ap,
                            ..Default::default()
                        });
                        bonus.push(Self::proc(h, amount, rule.damage_school().into()));
                    }
                    _ => {}
                }
            }
        }
        if let Some((slot, period)) = charge {
            self.add_charge(h.owner, target, slot, period)
        }
        if let Some(key) = h.skill {
            let d = self.rules.spell(key.champion, key.slot).unwrap();
            let u = &mut self.s.units[target];
            let can_control = !e.cc_blocked
                && u.alive()
                && u.immune_until <= t
                && !u.kind.structure()
                && !u.monster.is_some_and(|m| m.epic());
            // Contact effects share one resolution point. A blocked control
            // does not prevent an independent reveal or a caster-side refund.
            let before = u.raw_speed(t);
            let events = if let Some(event) = h.contact_event {
                &[event, Trigger::OnSpellHit][..]
            } else if h.projectile && d.on_hit() {
                &[
                    Trigger::OnProjectileHit,
                    Trigger::OnSpellHit,
                    Trigger::OnHit,
                ][..]
            } else if h.projectile {
                &[Trigger::OnProjectileHit, Trigger::OnSpellHit][..]
            } else {
                &[Trigger::OnSpellHit][..]
            };
            let producer = h.producer.or_else(|| d.producer(Trigger::OnRelease));
            for rule in d.listeners(producer, events) {
                if !rule.conditions.iter().all(|c| match c {
                    Condition::HealthLost => e.loss > 0.,
                    Condition::AttackNumber(n) => h.attack_number == *n,
                    Condition::Exclude(exclude) => exclude.iter().all(|v| match v {
                        parameters::Exclusion::Structure => !vkind.structure(),
                        parameters::Exclusion::Ward => vkind != Kind::Ward,
                        parameters::Exclusion::JunglePlant => true,
                        _ => false,
                    }),
                    Condition::Hero => vkind == Kind::Hero,
                    Condition::Monster => vkind == Kind::Monster,
                    Condition::Minion => vkind.minion(),
                    _ => false,
                }) {
                    continue;
                }
                if rule.target == definitions::Recipient::Owner
                    && let BasicEffect::RestoreMana(policies::Mana::Missing {
                        missing_mana_by_rank,
                        vs_champion_multiplier,
                    }) = &rule.basic_effects[0]
                {
                    let hero = &mut self.s.heroes[i];
                    let fraction = missing_mana_by_rank[key.rank as usize - 1]
                        * if vkind == Kind::Hero {
                            *vs_champion_multiplier
                        } else {
                            1.
                        };
                    hero.mana =
                        (hero.mana + (hero.max_mana - hero.mana) * fraction).min(hero.max_mana);
                    continue;
                }
                if rule.target == definitions::Recipient::Owner
                    && rule.listens(Trigger::OnSpellHit)
                    && let BasicEffect::CooldownRefund { flat_ms, .. } = rule.basic_effects[0]
                {
                    if same_life {
                        for slot in Slot::ALL {
                            self.s.heroes[i].refund_spell(slot, ms(flat_ms), t);
                        }
                    }
                    continue;
                }
                if !matches!(
                    rule.target,
                    definitions::Recipient::HitTarget
                        | definitions::Recipient::AreaEnemies
                        | definitions::Recipient::EnemyHero
                ) || rule.target == definitions::Recipient::EnemyHero && vkind != Kind::Hero
                {
                    continue;
                }
                if rule.timing != Timing::Duration {
                    // Resolve only this producer's instant control. KnockDown can
                    // share a rule with Damage; the timed stun has its own rule.
                    if can_control
                        && rule.timing == Timing::Once
                        && let Some(seat) = u.seat
                        && rule.basic_effects.iter().any(|op| {
                            matches!(
                                op,
                                BasicEffect::Control {
                                    kind: ControlKind::KnockDown,
                                    policy: None
                                }
                            )
                        })
                    {
                        self.s.heroes[seat as usize].runtime.dash = None;
                    }
                    continue;
                }
                let duration = rule.duration_at(key.rank);
                for op in &rule.basic_effects {
                    match *op {
                        BasicEffect::Vision {
                            detection,
                            lifetime: None,
                            radius: None,
                            ..
                        } => {
                            sight::grant(
                                &mut self.s.sight_sources,
                                target,
                                u,
                                team,
                                detection,
                                t + duration,
                            );
                        }
                        BasicEffect::Control {
                            policy: None,
                            kind: ControlKind::Reveal,
                        } => {
                            sight::grant(
                                &mut self.s.sight_sources,
                                target,
                                u,
                                team,
                                Detection::Standard,
                                t + duration,
                            );
                        }
                        BasicEffect::Control { policy: None, kind } if can_control => {
                            let status = match kind {
                                ControlKind::Root => Status::Root,
                                ControlKind::Stun | ControlKind::KnockUp => Status::Stun,
                                ControlKind::Silence => Status::Silence,
                                ControlKind::Charm => Status::Charm,
                                _ => continue,
                            };
                            self.s.effects.apply(
                                target,
                                u,
                                h.owner,
                                t,
                                status,
                                t + u.control(t, duration),
                                0.,
                            );
                            if kind == ControlKind::KnockUp
                                && h.contact_event == Some(Trigger::OnEmpoweredHit)
                                && self.s.heroes[i]
                                    .runtime
                                    .empowered
                                    .is_some_and(|(inv, _)| Some(inv.cast) == h.cast)
                            {
                                self.s.heroes[i].runtime.empowered = None;
                                self.s.heroes[i].finish_empower_cooldown(
                                    t,
                                    &self.rules,
                                    self.s.battle.as_ref(),
                                    team,
                                );
                            }
                            if matches!(status, Status::Stun | Status::Charm)
                                && !u.locked_strike(&self.s.heroes, &self.rules, t)
                            {
                                u.interrupt_basic();
                            }
                            if status == Status::Charm
                                && let Some(seat) = u.seat
                            {
                                self.s.heroes[seat as usize].cast = None;
                            }
                        }
                        BasicEffect::ModifyStat {
                            stat: StatChange::AttackSpeedReduction,
                            ..
                        } if can_control => {
                            self.s.effects.apply(
                                target,
                                u,
                                h.owner,
                                t,
                                Status::Cripple,
                                t + u.control(t, duration),
                                rule.modifier(StatChange::AttackSpeedReduction, key.rank),
                            );
                        }
                        BasicEffect::ModifyStat {
                            stat: StatChange::Slow,
                            ref scaling,
                            ..
                        } if can_control && h.contact_event.is_none() => {
                            let duration = duration
                                + ms((ap
                                    * scaling
                                        .as_ref()
                                        .and_then(|s| s.duration_ms_per_ap)
                                        .unwrap_or(0.))
                                .ceil() as u32);
                            self.s.effects.slow(
                                target,
                                u,
                                h.owner,
                                t,
                                rule.modifier(StatChange::Slow, key.rank),
                                duration,
                                SlowCurve::Constant,
                            );
                        }
                        _ => {}
                    }
                }
            }
            let lost = (before - u.raw_speed(t)).max(0.);
            let at_target = u.pos;
            if can_control && h.projectile {
                let mut pull = None;
                for rule in d.listeners(producer, &[Trigger::OnProjectileHit]) {
                    match &rule.basic_effects[0] {
                        BasicEffect::ModifyStat {
                            scaling: Some(s), ..
                        } if lost > 0.
                            && s.transfer
                                .as_ref()
                                .is_some_and(|v| v.use_raw_speed_lost && v.snapshot_on_hit) =>
                        {
                            self.s.effects.apply(
                                h.owner,
                                &mut self.s.units[h.owner],
                                h.owner,
                                t,
                                Status::StolenSpeed,
                                t + rule.duration_at(key.rank),
                                lost,
                            );
                        }
                        BasicEffect::Displace(data) if data.kind == parameters::Movement::Pull => {
                            if let (Some(origin), Some(speed), Some(offset)) =
                                (h.origin, data.speed, data.offset_in_front_of_caster)
                            {
                                let end = origin.towards(at_target, offset);
                                let drag = at(at_target.distance(end) / speed);
                                pull = Some((
                                    end,
                                    data.max_airborne_ms.map_or(drag, |n| drag.min(ms(n))),
                                ));
                            }
                        }
                        _ => {}
                    }
                }
                if let Some((end, ticks)) = pull {
                    let reveal=d.listeners(producer,&[Trigger::OnProjectileHit]).any(|rule|rule.basic_effects.iter().any(|op|
                        matches!(op,BasicEffect::Control{kind:ControlKind::Reveal,policy:Some(p)} if p.until==Some(parameters::End::Pull))));
                    if self.push_unit(h.owner, target, end, ticks) && reveal {
                        self.mark(h.owner, target, MarkKind::PullSight, ticks.max(1), 0.);
                        self.s.index_mark_sight(target);
                    }
                }
            }
        }
        self.resolve_attached(h, e, bonus);
        if e.loss > 0.
            && let Some(index) = self.s.effects.marks_on(target).iter().position(|m| {
                m.target == target
                    && m.life == self.s.units[target].life
                    && m.owner != h.owner
                    && m.kind == MarkKind::Sunlight
                    && m.until > t
                    && self.s.units.get(m.owner).is_some_and(|a| a.team == team)
            })
        {
            let mark = self.s.effects.take_mark(target, index);
            bonus.push(Self::proc(
                h,
                mark.amount,
                self.rules
                    .passive(Champion::Leona)
                    .primary()
                    .damage_school()
                    .into(),
            ));
        }
        match champ {
            Champion::Vi => self.vi_contact(i, h, bonus),
            Champion::Darius => self.darius_contact(i, h, e.lethal),
            Champion::MasterYi => self.yi_contact(i, h, bonus),
            Champion::Lux
                if valid_passive
                    && self
                        .rules
                        .passive(champ)
                        .effects
                        .iter()
                        .any(|e| e.listens(Trigger::OnMark)) =>
            {
                if (basic || spell == Some(Slot::R))
                    && let Some(index) = self.mark_index(h.owner, target, MarkKind::Illumination)
                {
                    let mark = self.s.effects.take_mark(target, index);
                    bonus.push(Self::proc(
                        h,
                        mark.amount,
                        self.rules
                            .passive(Champion::Lux)
                            .primary()
                            .damage_school()
                            .into(),
                    ));
                }
                if spell.is_some() {
                    let d = self.rules.passive(champ);
                    self.mark(
                        h.owner,
                        target,
                        MarkKind::Illumination,
                        d.effect(Trigger::OnMark).duration(),
                        d.base_damage(Inputs {
                            level: rank,
                            ap,
                            ..Default::default()
                        }),
                    )
                }
            }
            Champion::Leona if valid_passive && spell.is_some() => {
                let d = self.rules.passive(champ);
                self.mark(
                    h.owner,
                    target,
                    MarkKind::Sunlight,
                    d.effect(Trigger::OnMark).duration(),
                    d.base_damage(Inputs {
                        level: rank,
                        ap,
                        ..Default::default()
                    }),
                )
            }
            Champion::Ezreal => {
                if let Some(slot) = spell {
                    let d = self.rules.passive(champ);
                    let r = &mut self.s.heroes[i].runtime;
                    let effect = d.effect(Trigger::OnSpellHit);
                    r.stacks = r.stacks.saturating_add(1).min(effect.limit());
                    r.expires = t + effect.duration();
                    self.refresh_stats(i);
                    if slot == Slot::W {
                        let rank = h.skill.unwrap().rank;
                        let d = self.rules.spell(champ, slot).unwrap();
                        let def = d.effect(Trigger::OnMark);
                        self.mark(
                            h.owner,
                            target,
                            MarkKind::Flux,
                            def.duration_at(rank),
                            def.damage(Inputs {
                                rank,
                                bonus_ad: bad,
                                ap,
                                ..Default::default()
                            }),
                        );
                        return;
                    }
                }
                if let Some(index) = self.mark_index(h.owner, target, MarkKind::Flux) {
                    let mark = self.s.effects.take_mark(target, index);
                    bonus.push(Self::proc(
                        h,
                        mark.amount,
                        self.rules
                            .spell(Champion::Ezreal, Slot::W)
                            .unwrap()
                            .primary()
                            .damage_school()
                            .into(),
                    ));
                    if let Some(slot) = spell {
                        let a = &mut self.s.heroes[i];
                        let cost = self
                            .rules
                            .spell(champ, slot)
                            .unwrap()
                            .mana(h.skill.unwrap().rank);
                        a.mana = (a.mana
                            + self.rules.spell(champ, Slot::W).unwrap().mana_refund(cost))
                        .min(a.max_mana)
                    }
                }
            }
            Champion::Morgana
                if spell.is_some()
                    && e.loss > 0.
                    && (matches!(vkind, Kind::Hero | Kind::Siege | Kind::Super)
                        || monster.is_some_and(|m| {
                            !matches!(
                                m,
                                MonsterKind::Pup | MonsterKind::MiniKrug | MonsterKind::Chick
                            )
                        })) =>
            {
                let u = &mut self.s.units[h.owner];
                if u.alive() {
                    u.hp = (u.hp
                        + u.healing(t)
                            * self
                                .rules
                                .passive(champ)
                                .effect(Trigger::OnAbilityDamage)
                                .amount()
                                .eval(Inputs {
                                    damage_dealt: e.loss,
                                    ..Default::default()
                                }))
                    .min(u.max_hp)
                }
                let a = &mut self.s.heroes[i];
                if same_life && a.ready[1] > t && a.rank[1] > 0 {
                    let w = self.rules.spell(champ, Slot::W).unwrap();
                    let refund = cooldown::fraction(
                        a.runtime.puddle_cooldown,
                        w.effect(Trigger::OnSiphon).refund_fraction(),
                        cooldown::Rounding::Nearest,
                    );
                    a.refund_spell(Slot::W, refund, t);
                }
            }
            _ => {}
        }
    }
}
