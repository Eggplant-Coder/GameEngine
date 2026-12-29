//! Cast-local defenses. Dodge, prevention and mitigation are mutually distinct.
use crate::{
    combat::Impact,
    definitions::EndReason,
    parameters::{DamageSource, DodgeSource},
    spellbook::{Area, Invocation},
    *,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Defense {
    pub inv: Invocation,
    pub until: u32,
    pub count: u8,
}
impl Defense {
    fn binding<'a>(&self, rules: &'a Rules) -> &'a EffectDefinition {
        &self.inv.read(rules).effects[self.inv.producer.expect("validated defense") as usize]
    }
    pub fn manual(self, rules: &Rules, t: u32) -> Option<(bool, f64)> {
        let def = self.inv.read(rules);
        for d in def.listeners(None, &[Trigger::OnRecast]) {
            if let BasicEffect::EndEffect {
                enable_after_ms,
                mana_cost,
                ..
            } = d.basic_effects[0]
                && def.index.as_ref()?.rules[def.rule_id(d) as usize].target_ref
                    == self.inv.producer
            {
                let start = self
                    .until
                    .saturating_sub(self.binding(rules).duration_at(self.inv.key.rank));
                return Some((
                    t >= start + ms(enable_after_ms) && t < self.until,
                    mana_cost,
                ));
            }
        }
        None
    }
}
impl World {
    pub(crate) fn start_defense(&mut self, i: usize, inv: Invocation) -> bool {
        let def = inv.read(&self.rules);
        for d in def.listeners(None, &[Trigger::OnRelease]) {
            let dodge = matches!(d.basic_effects[0], BasicEffect::Dodge { .. });
            if dodge || matches!(d.basic_effects[0], BasicEffect::PreventDamage { .. }) {
                self.s.heroes[i].runtime.defense = Some(Defense {
                    inv: Invocation {
                        producer: Some(def.rule_id(d)),
                        ..inv
                    },
                    until: self.s.tick + d.duration_at(inv.key.rank),
                    count: 0,
                });
                return dodge;
            }
        }
        false
    }
    pub(crate) fn end_defense(&mut self, i: usize, reason: EndReason) {
        let Some(d) = self.s.heroes[i].runtime.defense.take() else {
            return;
        };
        let inv = d.inv;
        let t = self.tick();
        let def = inv.read(&self.rules);
        if !self
            .s
            .units
            .get(inv.owner)
            .is_some_and(|u| u.life == inv.owner_life && u.alive())
        {
            return;
        }
        if reason == EndReason::Expired
            && def.listeners(None, &[Trigger::OnRecast]).any(|rule| {
                matches!(
                    rule.basic_effects[0],
                    BasicEffect::EndEffect {
                        auto_at_expiration: false,
                        ..
                    }
                )
            })
        {
            return;
        }
        if def.value("cd_starts_post_effect", inv.key.rank) == Some(1.) {
            let start = d
                .until
                .saturating_sub(d.binding(&self.rules).duration_at(inv.key.rank));
            let h = &mut self.s.heroes[i];
            h.restart_spell(
                inv.key.slot,
                t,
                h.ready[inv.key.slot.index()].saturating_sub(start),
            );
        }
        for rule in def.listeners(inv.producer, &[Trigger::OnEffectEnd]) {
            if !rule
                .conditions
                .iter()
                .all(|c| matches!(c,Condition::EndReasonIn(v) if v.contains(&reason)))
            {
                continue;
            }
            if matches!(rule.basic_effects[0], BasicEffect::QueryArea { .. }) {
                let point = self.s.units[inv.owner].pos;
                let spell = Invocation {
                    pos: point,
                    producer: Some(def.rule_id(rule)),
                    precast_stacks: d.count,
                    ..inv
                };
                self.s.magic.areas.push(Area {
                    spell,
                    point,
                    start: t,
                    until: t + 1,
                    manual: false,
                    pulses: None,
                });
            }
        }
    }
    fn active_defense(&self, id: EntityId) -> Option<(usize, Defense)> {
        let u = self.s.units.get(id)?;
        let i = u.seat? as usize;
        let d = self.s.heroes[i].runtime.defense?;
        (u.alive() && u.life == d.inv.owner_life && self.s.tick < d.until).then_some((i, d))
    }
    pub(crate) fn area_factor(&self, h: &Impact) -> f64 {
        let Some((_, d)) = self.active_defense(h.target) else {
            return 1.;
        };
        if !(h.area || matches!(h.window, Some(hit_history::Window::Area { .. })))
            || !self
                .s
                .units
                .get(h.owner)
                .is_some_and(|u| u.kind == Kind::Hero)
        {
            return 1.;
        }
        for op in &d.binding(&self.rules).basic_effects {
            if let BasicEffect::ModifyStat {
                stat: StatChange::DamageReduction,
                scaling: Some(s),
                values,
            } = op
                && s.source == Some(DamageSource::ChampionAreaAbility)
            {
                return 1.
                    - values[usize::from(d.inv.key.rank - 1).min(values.len() - 1)].clamp(0., 1.);
            }
        }
        1.
    }
    pub(crate) fn avoid_contact(&mut self, h: &Impact) -> bool {
        let Some((i, d)) = self.active_defense(h.target) else {
            return false;
        };
        let Some(a) = self.s.units.get(h.owner) else {
            return false;
        };
        if a.team == d.inv.team || !self.exposed(&self.s.units[h.target]) {
            return false;
        }
        match &d.binding(&self.rules).basic_effects[0] {
            BasicEffect::PreventDamage {
                source: DamageSource::EnemyChampion,
                min_source_distance,
                include_indirect_sources,
                check_at_damage_time: true,
            } => {
                let source = if *include_indirect_sources && a.kind != Kind::Hero {
                    a.owner.and_then(|id| self.s.units.get(id)).unwrap_or(a)
                } else {
                    a
                };
                source.kind == Kind::Hero
                    && source.team == d.inv.team.opp()
                    && source.pos.distance(self.s.units[h.target].pos) > *min_source_distance
            }
            BasicEffect::Dodge { sources } => {
                let eligible = sources.iter().any(|s| match s {
                    DodgeSource::NonTurretBasicAttack => {
                        a.kind != Kind::Turret
                            && matches!(
                                h.tag,
                                AttackTag::Basic | AttackTag::Echo | AttackTag::Flurry
                            )
                    }
                    DodgeSource::EligibleOnHitAbility => h.skill.is_some_and(|k| {
                        self.rules
                            .spell(k.champion, k.slot)
                            .is_some_and(|s| s.on_hit())
                    }),
                });
                if !eligible {
                    return false;
                }
                let Some(inv) = self.local_event(d.inv) else {
                    return true;
                };
                let def = inv.read(&self.rules);
                for effect in def.listeners(inv.producer, &[Trigger::OnDodge]) {
                    if let BasicEffect::UpdateCounter(c) = &effect.basic_effects[0] {
                        let counter = &mut self.s.heroes[i].runtime.defense.as_mut().unwrap().count;
                        *counter = (*counter as u16)
                            .saturating_add(c.add.unwrap_or_default())
                            .min(c.max.unwrap_or(255))
                            .min(255) as u8;
                    }
                }
                true
            }
            _ => false,
        }
    }
}

// A qualifying hit permits a transfer immediately. Only an actual return
// grants the caster's health discount. A missing speed never creates a hit.
impl World {
    pub(crate) fn start_return(&mut self, mut inv: Invocation, at: Point) {
        let d = inv.read(&self.rules);
        let Some(e)=d.listeners(inv.producer,&[Trigger::OnChampionHit]).find(|e|{
            matches!(e.basic_effects.first(),Some(BasicEffect::SendProjectile(p)) if p.return_path.is_some())
        }) else{return};
        let BasicEffect::SendProjectile(spec) = &e.basic_effects[0] else {
            return;
        };
        let Some(seat) = self
            .s
            .units
            .get(inv.owner)
            .filter(|a| a.life == inv.owner_life && a.alive())
            .and_then(|a| a.seat)
        else {
            return;
        };
        let state = &mut self.s.heroes[seat as usize].runtime;
        if state.returning.is_some_and(|r| r.cast == inv.cast)
            || state
                .rejuvenation
                .is_some_and(|r| r.source.cast == inv.cast)
        {
            return;
        }
        inv.producer = Some(d.rule_id(e));
        inv.pos = at;
        state.returning = Some(inv);
        state.return_until = self.s.tick
            + d.listeners(inv.producer, &[Trigger::OnReturnHit])
                .next()
                .map_or(0, |r| r.duration_at(inv.key.rank));
        if spec.speed.is_some() {
            self.launch(inv, Some(inv.owner), 0.);
        }
    }
    pub(crate) fn finish_return(&mut self, inv: Invocation, intercepted: bool) {
        let Some(seat) = self
            .s
            .units
            .get(inv.owner)
            .filter(|u| u.alive() && u.life == inv.owner_life)
            .and_then(|u| u.seat)
        else {
            return;
        };
        let state = &mut self.s.heroes[seat as usize].runtime;
        if !state.returning.is_some_and(|r| {
            r.cast == inv.cast && r.producer == inv.producer && r.owner_life == inv.owner_life
        }) {
            return;
        }
        state.returning = None;
        if intercepted {
            return;
        }
        let Some(d) = inv
            .read(&self.rules)
            .listeners(inv.producer, &[Trigger::OnReturnHit])
            .next()
        else {
            return;
        };
        self.install_copy(seat as usize, inv, d.duration_at(inv.key.rank));
    }
    fn install_copy(&mut self, seat: usize, source: Invocation, ticks: u32) {
        let h = &mut self.s.heroes[seat];
        let u = &mut self.s.units[h.id];
        let t = self.s.tick;
        if !u.alive() || u.team != source.team {
            return;
        }
        let def = source.read(&self.rules);
        let Some(grant) = def
            .listeners(source.producer, &[Trigger::OnReturnHit])
            .next()
        else {
            return;
        };
        let haste = grant.modifier(StatChange::MoveSpeed, source.key.rank);
        self.s.effects.linear(
            h.id,
            u,
            source.owner,
            Status::Haste,
            t,
            t + ticks,
            haste,
            ticks,
            0.,
        );
        h.runtime.rejuvenation = Some(crate::fields::Rejuvenation {
            start: t,
            until: t + ticks,
            source,
            next: 0,
        });
    }
    pub(crate) fn transfer_effect(&mut self, i: usize, slot: Slot, target: Option<EntityId>) {
        let Some(v) = target
            .and_then(|id| self.s.units.get(id))
            .and_then(|u| u.seat)
        else {
            return;
        };
        let h = &self.s.heroes[i];
        let Some(d) = self.rules.spell(h.champion, slot) else {
            return;
        };
        let Some(BasicEffect::CopyEffect {
            spell,
            effect,
            duration_ms,
            ..
        }) = d
            .listeners(None, &[Trigger::OnCast])
            .flat_map(|e| &e.basic_effects)
            .find(|op| matches!(op, BasicEffect::CopyEffect { .. }))
        else {
            return;
        };
        let state = &h.runtime;
        let t = self.tick();
        let Some(source) = state
            .returning
            .filter(|_| t < state.return_until)
            .or_else(|| {
                state
                    .rejuvenation
                    .filter(|b| b.until > t && b.source.owner == h.id)
                    .map(|b| b.source)
            })
        else {
            return;
        };
        let source_def = source.read(&self.rules);
        if source_def.name == *spell
            && source_def
                .listeners(source.producer, &[Trigger::OnReturnHit])
                .any(|d| d.key == *effect)
        {
            self.install_copy(v as usize, source, ms(*duration_ms));
        }
    }
    pub(crate) fn reaction_clocks(&mut self) {
        let t = self.s.tick;
        for i in 0..SEATS {
            let h = &mut self.s.heroes[i];
            let r = &mut h.runtime;
            if r.returning.is_some() && t >= r.return_until {
                r.returning = None
            }
            if let Some(b) = &mut r.rejuvenation {
                let def = b.source.read(&self.rules);
                if let Some(e) = def
                    .listeners(b.source.producer, &[Trigger::OnReturnHit])
                    .next()
                    && let Some(heal) = def
                        .listeners(Some(def.rule_id(e)), &[Trigger::OnEffectPulse])
                        .next()
                    && let BasicEffect::Heal {
                        policy: Some(weights),
                        ..
                    } = &heal.basic_effects[0]
                    && let (Some(count), Some(group)) =
                        (weights.tick_count, weights.ticks_per_group)
                    && group > 0
                    && b.next < count
                    && t >= b.start
                        + ms(heal.first_pulse_ms() + u32::from(b.next) * heal.interval_ms)
                    && let Some(weight) = weights
                        .weights_by_tick_group
                        .get(usize::from(b.next / group))
                {
                    let u = &mut self.s.units[h.id];
                    let amount = heal.amount().eval(b.source.inputs()) * weight;
                    if u.alive() {
                        u.hp = (u.hp + u.healing(t) * amount).min(u.max_hp)
                    }
                    b.next += 1;
                }
                if t >= b.until {
                    r.rejuvenation = None
                }
            }
            if r.defense.is_some_and(|d| d.until <= t) {
                self.end_defense(i, EndReason::Expired)
            }
        }
    }
}

/// One exclusive target per owner. The definition, both lives and the target's
/// generation are checked again when another action consumes the mark.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Challenge {
    pub key: spellbook::SpellKey,
    pub rule: u8,
    pub life: u32,
    pub target: EntityId,
    pub target_life: u32,
    pub until: u32,
}
impl World {
    pub(crate) fn has_exclusive_mark(&self, i: usize, id: EntityId, name: &str) -> bool {
        let h = &self.s.heroes[i];
        h.runtime.challenge.is_some_and(|c| c.target==id && c.until>self.tick() && self.s.units[h.id].life==c.life &&
       self.s.units.get(id).is_some_and(|v|v.life==c.target_life && v.alive()) &&
       self.rules.spell(c.key.champion,c.key.slot).and_then(|a|a.effects.get(c.rule as usize))
       .is_some_and(|r| matches!(&r.basic_effects[0],BasicEffect::Mark{name:key,mode:policies::MarkMode::Exclusive,..} if key==name)))
    }
    pub(crate) fn end_contact_mark(&mut self, i: usize, inv: Invocation, target: EntityId) {
        let def = inv.read(&self.rules);
        for r in def.listeners(inv.producer, &[Trigger::OnProjectileEnd]) {
            if !matches!(
                r.basic_effects[0],
                BasicEffect::Mark {
                    mode: policies::MarkMode::Exclusive,
                    ..
                }
            ) || !r.conditions.iter().all(|c| match c {
                Condition::Select(parameters::HitSelection::FarthestThrustHit) => true,
                Condition::TargetKinds(allowed) => {
                    allowed.contains(&if self.s.units[target].kind == Kind::Hero {
                        parameters::HitGroup::Hero
                    } else {
                        parameters::HitGroup::LargeMonster
                    })
                }
                _ => false,
            }) {
                continue;
            }
            let end = self.s.tick + r.duration_at(inv.key.rank);
            self.s.heroes[i].runtime.challenge = Some(Challenge {
                key: inv.key,
                rule: def.rule_id(r),
                life: inv.owner_life,
                target,
                target_life: self.s.units[target].life,
                until: end,
            });
            if r.basic_effects.iter().any(|op| {
                matches!(
                    op,
                    BasicEffect::Control {
                        kind: ControlKind::Reveal,
                        ..
                    }
                )
            }) {
                let seen = &mut self.s.units[target].revealed_until[inv.team.side()];
                *seen = (*seen).max(end);
            }
        }
    }
}

impl World {
    /// The source slot emits one contact. Only an explicitly linked, learned
    /// rule on the same caster can replace its designated target.
    pub(crate) fn contact_mark(&mut self, i: usize, target: EntityId, source: Option<Slot>) {
        let h = &mut self.s.heroes[i];
        let victim = &self.s.units[target];
        if !victim.alive() || victim.kind != Kind::Hero || !self.s.units[h.id].alive() {
            return;
        }
        let event = if source.is_some() {
            Trigger::OnSpellHit
        } else {
            Trigger::OnHit
        };
        for slot in Slot::ALL {
            let rank = h.rank[slot.index()];
            if rank == 0 {
                continue;
            }
            let Some(d) = self.rules.spell(h.champion, slot) else {
                continue;
            };
            for rule in d.listeners(None, &[event]) {
                if rule.target != definitions::Recipient::EnemyHero
                    || !matches!(
                        rule.basic_effects[0],
                        BasicEffect::Mark {
                            mode: policies::MarkMode::Exclusive,
                            ..
                        }
                    )
                {
                    continue;
                }
                if !rule.conditions.iter().all(|c| match c {
                    Condition::BasicAttack => source.is_none(),
                    Condition::SpellLearned => true,
                    Condition::FromSpell(name) => source
                        .and_then(|s| self.rules.spell(h.champion, s))
                        .is_some_and(|a| a.name == *name),
                    Condition::Select(
                        parameters::HitSelection::PrimaryIfChampionElseFarthestChampion,
                    ) => source.is_some(),
                    _ => false,
                }) {
                    continue;
                }
                h.runtime.challenge = Some(Challenge {
                    key: spellbook::SpellKey {
                        champion: h.champion,
                        slot,
                        rank,
                    },
                    rule: d.rule_id(rule),
                    life: self.s.units[h.id].life,
                    target,
                    target_life: victim.life,
                    until: self.s.tick + rule.duration_at(rank),
                });
            }
        }
    }
}
