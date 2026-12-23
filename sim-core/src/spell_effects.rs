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
    pub puddle_cooldown: u32,
    pub empowered: Option<(Invocation, u32)>,
    pub lock: u32,
    pub stacks: u8,
    pub dash: Option<crate::mobility::Dash>,
    pub recasts: u8,
    pub recast_until: u32,
    pub recast_ready: u32,
    pub pending: Option<(Invocation, u32)>,
    pub guard: u32,
    pub expires: u32,
    pub charge: Option<(Invocation, u32)>,
    pub grab: Option<(Invocation, EntityId, u32, u32)>,
    pub execution: Option<(EntityId, u32)>,
    pub alpha: Option<crate::yi::Alpha>,
    pub echo: Option<(EntityId, u32, u32)>,
    pub wuju: u32,
    pub ultimate: u32,
    pub meditation: Option<(Invocation, u32)>,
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
        if inv.key.champion == Champion::Ahri && c.slot == Slot::W {
            let r = &mut self.s.heroes[i].runtime;
            r.pending = Some((inv, t + at(inv.stat(&self.rules, "delay"))));
            r.expires = t + at(inv.stat(&self.rules, "orbit"));
            let a = &mut self.s.units[inv.owner];
            self.s.effects.decaying(
                inv.owner,
                a,
                inv.owner,
                t,
                Status::Haste,
                inv.read(&self.rules)
                    .modifier(StatChange::DecayingMoveSpeed, inv.key.rank),
                inv.read(&self.rules)
                    .effect(Trigger::OnRelease)
                    .duration_at(inv.key.rank),
            );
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
        let Some(BasicEffect::SendProjectile(p)) = inv.read(&self.rules).action(Trigger::OnArrival)
        else {
            return;
        };
        match p.selection {
            Selection::Nearby => {
                self.shoot_nearby(inv, true);
                return;
            }
            Selection::MarkedFirst => {}
            Selection::Collision => return,
        }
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
    pub(crate) fn skill_clocks(&mut self, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        self.blood_ticks(hits);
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
                v.revealed_until[inv.team.side()] = t + h.stun;
                return false;
            }
            v.revealed_until[inv.team.side()] = t + 1;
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
    fn mark(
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
        p.at = h.at;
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
            if let BasicEffect::GainStacks {
                amount,
                large_amount,
            } = e.basic_effects[0]
            {
                bonus += u32::from(if large {
                    large_amount.unwrap_or(amount)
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
        let target = h.target;
        let v = &self.s.units[target];
        if v.kind == Kind::Ward || v.team == team {
            return;
        }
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
            let hero_hit = v.kind == Kind::Hero;
            if hero_hit {
                self.gain_stacks(i, None, Trigger::OnSpellHit, false);
            }
            if e.lethal && h.projectile {
                self.gain_stacks(i, Some(key.slot), Trigger::OnKill, large);
            }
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
            let events = if h.projectile && d.on_hit() {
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
            for rule in d.matching(events) {
                if !rule.conditions.iter().all(|c| match c {
                    Condition::HealthLost => e.loss > 0.,
                    Condition::Hero => vkind == Kind::Hero,
                    Condition::Monster => vkind == Kind::Monster,
                    Condition::Minion => vkind.minion(),
                }) {
                    continue;
                }
                if rule.target == definitions::Recipient::Owner
                    && rule.listens(Trigger::OnSpellHit)
                    && let BasicEffect::CooldownRefund { flat_ms, .. } = rule.basic_effects[0]
                {
                    for ready in &mut self.s.heroes[i].ready {
                        *ready = ready.saturating_sub(ms(flat_ms)).max(t)
                    }
                    continue;
                }
                if rule.target != definitions::Recipient::HitTarget
                    || rule.timing != Timing::Duration
                {
                    continue;
                }
                let duration = rule.duration_at(key.rank);
                for op in &rule.basic_effects {
                    match *op {
                        BasicEffect::Control {
                            kind: ControlKind::Reveal,
                        } => {
                            u.revealed_until[team.side()] =
                                u.revealed_until[team.side()].max(t + duration);
                        }
                        BasicEffect::Control { kind } if can_control => {
                            let status = match kind {
                                ControlKind::Root => Status::Root,
                                ControlKind::Stun => Status::Stun,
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
                            if matches!(status, Status::Stun | Status::Charm) {
                                u.interrupt_basic();
                            }
                            if status == Status::Charm
                                && let Some(seat) = u.seat
                            {
                                self.s.heroes[seat as usize].cast = None;
                            }
                        }
                        BasicEffect::ModifyStat {
                            stat: StatChange::Slow,
                            ..
                        } if can_control => {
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
        }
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
            Champion::Lux if valid_passive => {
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
                if a.ready[1] > t && a.rank[1] > 0 {
                    let w = self.rules.spell(champ, Slot::W).unwrap();
                    let refund = a.runtime.puddle_cooldown as f64
                        * w.effect(Trigger::OnSiphon).refund_fraction();
                    a.ready[1] = a.ready[1].saturating_sub(refund.round() as u32).max(t);
                }
            }
            _ => {}
        }
    }
}
