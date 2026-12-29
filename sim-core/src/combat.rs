use crate::{state::*, *};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum DamageType {
    Physical,
    Magic,
    True,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum AttackTag {
    Basic,
    Flurry,
    Volley,
    Spell,
    Periodic,
    Summoner,
    Proc,
    Companion,
    Obelisk,
    Echo,
    Repeat,
    Handle,
    Shield,
}
/// Created only on melee release, after the saved work queue was drained.
/// The direct strike and item damage still have a single ledger entry.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DirectStrike {
    pub crit_base: f64,
    pub needed_item_damage: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Impact {
    #[serde(skip)]
    pub strike: Option<DirectStrike>,
    pub projectile: bool,
    pub origin: Option<Point>,
    pub skill: Option<crate::spellbook::SpellKey>,
    pub window: Option<hit_history::Window>,
    pub shield_ticks: u32,
    pub critical: bool,
    pub owner: EntityId,
    /// A delayed cast may outlive its caster. Entity handles survive respawn.
    pub cast_life: Option<u32>,
    pub target: EntityId,
    pub damage: f64,
    pub cast: Option<u64>,
    pub producer: Option<u8>,
    pub contact_event: Option<Trigger>,
    pub attack_number: u8,
    pub area: bool,
    pub reflected: bool,
    pub cause: Option<crate::resolution::DamageCause>,
    pub damage_type: DamageType,
    pub tag: AttackTag,
    pub stun: u32,
    pub silence: u32,
    pub shred: Option<(f64, u32)>,
}
impl Impact {
    pub fn spell(owner: EntityId, target: EntityId, damage: f64, damage_type: DamageType) -> Self {
        Self {
            owner,
            strike: None,
            cast_life: None,
            target,
            damage,
            damage_type,
            projectile: false,
            origin: None,
            skill: None,
            window: None,
            shield_ticks: 0,
            critical: false,
            cast: None,
            producer: None,
            contact_event: None,
            attack_number: 0,
            area: false,
            reflected: false,
            cause: None,
            tag: AttackTag::Spell,
            stun: 0,
            silence: 0,
            shred: None,
        }
    }
    pub(crate) fn periodic(
        owner: EntityId,
        target: EntityId,
        damage: f64,
        damage_type: DamageType,
        id: u64,
        due: u32,
    ) -> Self {
        Self {
            tag: AttackTag::Periodic,
            window: Some(hit_history::Window::Pulse { id, due }),
            ..Self::spell(owner, target, damage, damage_type)
        }
    }
    pub fn basic(owner: EntityId, target: EntityId, damage: f64) -> Self {
        Self {
            tag: AttackTag::Basic,
            ..Self::spell(owner, target, damage, DamageType::Physical)
        }
    }
}
/// First contact on a relative segment. Use the more stable quadratic root near grazing angles.
pub fn contact(start: Point, end: Point, radius: f64) -> Option<f64> {
    let d = end - start;
    let a = d.len2();
    let c = start.len2() - radius * radius;
    if c <= 0. {
        return Some(0.);
    }
    if a < 1e-14 {
        return None;
    }
    let b = start.dot(d);
    let det = b * b - a * c;
    if b >= 0. || det < 0. {
        return None;
    }
    let x = c / (-b + det.sqrt());
    (x <= 1.).then_some(x)
}
impl World {
    pub(crate) fn progress(&mut self) -> Result<(), Reject> {
        let mut hits = std::mem::take(&mut self.s.magic.immediate);
        self.movement();
        self.displacements();
        self.move_skills(&mut hits);
        self.march();
        self.camp_actions();
        self.move_summons(&mut hits);
        self.pulses(&mut hits, crate::periodic::PulsePass::BeforeHits);
        self.scheduled_hits(&mut hits);
        self.separate();
        self.rebuild_index();
        self.turrets();
        self.objective_clocks(&mut hits);
        self.release_smites(&mut hits);
        self.gear_timers(&mut hits);
        self.advance_shots(&mut hits);
        self.flush_ops(dispatch::Stage::Fields, &mut hits)?;
        self.flush_ops(dispatch::Stage::Effects, &mut hits)?;
        self.release_basic(&mut hits);
        self.release_spells(&mut hits);
        self.spell_areas(&mut hits);
        self.flush_ops(dispatch::Stage::Effects, &mut hits)?;
        self.skill_clocks(&mut hits);
        self.hero_timers(&mut hits);
        self.settle(hits)?;
        let mut reactions = Vec::new();
        self.pulses(&mut reactions, crate::periodic::PulsePass::AfterHits);
        self.settle(reactions)?;
        self.s
            .cast_hits
            .retain_active(self.s.magic.flights.iter().map(|(_, f)| f.spell.cast));
        Ok(())
    }
    fn release_basic(&mut self, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        let mut launches = Vec::new();
        for (id, u) in self.s.units.iter() {
            let Some(s) = u.swing else { continue };
            let strike = u.seat.and_then(|seat| {
                let hero = &self.s.heroes[usize::from(seat)];
                let plan = hero.armed_strike(&self.rules, t)?;
                Some((plan, hero.runtime.empowered.as_ref()?.0.selected))
            });
            let valid = self.s.units.get(s.target).is_some_and(|v| {
                v.alive()
                    && u.alive()
                    && self.exposed(v)
                    && strike.is_none_or(|(_, selected)| {
                        selected == Some((s.target, v.life)) && v.untargetable <= t
                    })
                    && (s.garen_q_rank.is_some()
                        || ((u.team == Team::Neutral || self.visible(u.team, v))
                            && (u.stunned <= t || strike.is_some_and(|(p, _)| p.uncancellable))))
            });
            if !valid || s.finish <= t {
                launches.push((id, s.target, valid, s.garen_q_rank))
            }
        }
        launches.sort_unstable_by_key(|v| self.s.units[v.0].serial);
        for (id, target, valid, garen_q_rank) in launches {
            if valid {
                self.expose_attack(id, target);
                if let Some(seat) = self.s.units[id].seat {
                    let hero = &mut self.s.heroes[seat as usize];
                    if self
                        .rules
                        .spell(hero.champion, Slot::W)
                        .is_some_and(|w| w.acquires_targets())
                    {
                        hero.runtime.recent_basic = Some((target, self.s.units[target].life, t));
                    }
                }
                if self.s.units[id].kind == Kind::Hero {
                    self.emit(EventKind::BasicRelease, id, Some(target), 0.);
                }
            }
            let critical = valid
                && !self.s.units[target].kind.structure()
                && self.s.units[target].kind != Kind::Ward
                && self.roll_critical(id);
            let u = &mut self.s.units[id];
            u.swing = None;
            if !valid {
                u.attacks_at = t;
                continue;
            }
            let mut damage = u.ad;
            let mut silence = 0;
            let mut flurry = 1;
            if let Some(i) = u.seat {
                let h = &mut self.s.heroes[i as usize];
                if h.champion == Champion::Ashe && h.rank[0] > 0 {
                    let q = self.rules.spell(h.champion, Slot::Q).unwrap();
                    if h.q_until > t {
                        flurry = q.stat("arrows", 1) as u32;
                        damage *= q.primary().amount().attack_ratio(h.rank[0]) / flurry as f64
                    } else {
                        h.focus = h.focus.saturating_add(1).min(q.counter().limit());
                        h.focus_decay_ms = elapsed_ms(t) + q.counter().duration_ms;
                    }
                }
                if let Some(rank) = garen_q_rank {
                    let q = self.rules.spell(h.champion, Slot::Q).unwrap();
                    h.q_until = 0;
                    damage += q.base_damage(Inputs {
                        rank,
                        ad: u.ad,
                        ..Default::default()
                    });
                    silence = q.control_rule(ControlKind::Silence).duration_at(rank);
                }
            }
            if u.missile > 0. {
                let (team, pos, speed) = (u.team, u.pos, u.missile);
                let life = self.s.units[target].life;
                for k in 0..flurry {
                    let kind = if flurry == 1 {
                        Payload::Basic {
                            target,
                            life,
                            critical,
                        }
                    } else {
                        Payload::Flurry {
                            target,
                            life,
                            first: k == 0,
                            critical,
                        }
                    };
                    let p = Shot {
                        owner: id,
                        team,
                        pos,
                        dir: Point::ZERO,
                        speed,
                        radius: 0.,
                        damage,
                        left: 0.,
                        kind,
                    };
                    if k == 0 {
                        self.s.shots.push(p)
                    } else {
                        self.schedule_arrow(k, p);
                    }
                }
            } else {
                let mut h = Impact::basic(id, target, damage);
                h.silence = silence;
                h.critical = critical;
                self.enhanced_basic(&mut h, hits);
                hits.push(h)
            }
        }
        self.launch_scheduled_arrows();
    }
    fn advance_shots(&mut self, hits: &mut Vec<Impact>) {
        let mut shots = std::mem::take(&mut self.s.shots);
        self.prepare_barriers(&mut shots);
        let t = self.s.tick;
        shots.retain_mut(|p| {
            let units = &self.s.units;
            let step = p.speed * DT;
            match p.kind {
                Payload::Spell(id) => {
                    if let Some(end) = self.move_spell(p, id, hits) {
                        self.finish_projectile(id, end);
                        false
                    } else {
                        true
                    }
                }
                Payload::Basic {
                    target,
                    life,
                    critical,
                }
                | Payload::Flurry {
                    target,
                    life,
                    critical,
                    ..
                } => {
                    if units
                        .get(p.owner)
                        .is_some_and(|a| a.kind == Kind::Turret && !a.alive())
                    {
                        return false;
                    }
                    let Some(v) = units
                        .get(target)
                        .filter(|q| q.alive() && q.life == life && q.untargetable <= t)
                    else {
                        return false;
                    };
                    let d = p.pos.distance(v.pos);
                    if d <= step + 1e-9 {
                        let mut h = Impact::basic(p.owner, target, p.damage);
                        h.critical = critical;
                        h.projectile = true;
                        if matches!(p.kind, Payload::Flurry { first: false, .. }) {
                            h.tag = AttackTag::Flurry
                        }
                        hits.push(h);
                        false
                    } else {
                        p.pos = p.pos.towards(v.pos, step);
                        true
                    }
                }
                Payload::Hawk { mut trail } => {
                    let e = self.rules.spell(Champion::Ashe, Slot::E).unwrap();
                    let distance = p.left.min(step);
                    let spacing = e.stat("trail_step", 1);
                    let mut reveal = |center, rule: &EffectDefinition| {
                        self.s.zones.push(Zone {
                            area_cast: None,
                            center,
                            owner: p.owner,
                            kind: rule.zone_kind(),
                            until: t + rule.duration(),
                            radius: rule.radius(),
                        })
                    };
                    while trail <= distance {
                        reveal(p.pos + p.dir * trail, e.effect(Trigger::OnTrail));
                        trail += spacing
                    }
                    p.kind = Payload::Hawk {
                        trail: trail - distance,
                    };
                    p.pos = p.pos + p.dir * distance;
                    p.left -= distance;
                    if p.left <= 0. {
                        reveal(p.pos, e.effect(Trigger::OnProjectileArrival));
                        return false;
                    }
                    true
                }
                Payload::Crystal { traveled } => {
                    let r = self.rules.spell(Champion::Ashe, Slot::R).unwrap();
                    let v = |k| r.stat(k, 1);
                    let next = (p.speed + v("acceleration") * DT).min(v("max_speed"));
                    let dist = (p.speed + next) * 0.5 * DT;
                    let end = p.pos + p.dir * dist;
                    p.speed = next;
                    let mut closest = None;
                    for h in &self.s.heroes {
                        let u = &units[h.id];
                        if u.team == p.team || !u.alive() || u.untargetable > t {
                            continue;
                        }
                        if let Some(frac) =
                            contact(p.pos - u.previous, end - u.pos, p.radius + u.radius)
                        {
                            let key = (frac, h.id);
                            if closest.is_none_or(|prev| key < prev) {
                                closest = Some(key)
                            }
                        }
                    }
                    if let Some((frac, id)) = closest {
                        let distance = traveled + frac * dist;
                        let center = units[id].pos;
                        let stun = r.effect(Trigger::OnProjectileHit).distance_stun(distance);
                        self.s.zones.push(Zone {
                            area_cast: None,
                            center,
                            radius: r.effect(Trigger::OnImpact).radius(),
                            owner: p.owner,
                            kind: r.effect(Trigger::OnImpact).zone_kind(),
                            until: t + r.effect(Trigger::OnImpact).duration(),
                        });
                        for (b, u) in units.iter() {
                            if !u.alive()
                                || u.team == p.team
                                || u.kind.structure()
                                || u.kind == Kind::Ward
                                || u.untargetable > t
                            {
                                continue;
                            }
                            if u.pos.distance(center) > v("radius") {
                                continue;
                            }
                            let mut h = Impact::spell(
                                p.owner,
                                b,
                                p.damage,
                                r.primary().damage_school().into(),
                            );
                            if b == id {
                                h.stun = stun
                            }
                            h.projectile = true;
                            h.area = true;
                            hits.push(h);
                        }
                        return false;
                    }
                    p.kind = Payload::Crystal {
                        traveled: traveled + dist,
                    };
                    p.pos = end;
                    p.left -= dist;
                    p.left > 0. && p.pos.valid()
                }
            }
        });
        for p in self.s.shots.iter() {
            shots.push(p)
        }
        let magic = &mut self.s.magic;
        magic.guards.retain(|(_, g)| {
            g.remaining > 0 && g.only.is_none_or(|id| magic.flights.get(id).is_some())
        });
        self.s.shots = shots;
    }
}
