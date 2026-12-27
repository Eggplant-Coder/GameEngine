//! Shared movement and active windows. Recasts consume their own charges and
//! never run initial-cast payment twice.
use crate::{combat::Impact, spellbook::*, *};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Dash {
    pub source: Invocation,
    pub end: Point,
    pub speed: f64,
    pub target: Option<EntityId>,
    pub follow_life: Option<u32>,
    pub gain: f64,
    pub contacts: crate::hit_history::HitHistory,
}
impl World {
    pub(crate) fn dash_to(&mut self, inv: Invocation, destination: Point, speed: f64) {
        let u = &mut self.s.units[inv.owner];
        let end = if self.s.battle.is_some() {
            rift().reachable(destination, u.path_radius, u.team)
        } else {
            destination
        };
        let Some(seat) = u.seat else { return };
        u.swing = None;
        u.path = Default::default();
        u.ghost = self.s.tick + at(u.pos.distance(end) / speed) + 1;
        let h = &mut self.s.heroes[seat as usize];
        h.runtime.dash = Some(Dash {
            source: inv,
            end,
            speed,
            target: None,
            follow_life: None,
            gain: 1.,
            contacts: Default::default(),
        })
    }
    /// A collision can pull its caster even if a spell shield cancels damage.
    /// This branch never broadcasts a skill key to matching heroes.
    pub(crate) fn follow_contact(&mut self, inv: Invocation, target: EntityId) {
        let Some(owner) = self.s.units.get(inv.owner) else {
            return;
        };
        let Some(seat) = owner.seat else {
            return;
        };
        if !owner.alive()
            || owner.life != inv.owner_life
            || owner.stunned > self.s.tick
            || owner.root > self.s.tick
        {
            return;
        }
        let end = self.s.units[target].pos;
        let life = self.s.units[target].life;
        let inv = Invocation {
            producer: inv.read(&self.rules).producer(Trigger::OnProjectileHit),
            ..inv
        };
        self.dash_to(inv, end, inv.stat(&self.rules, "dash_speed"));
        self.s.units[target].tracked = true;
        if let Some(dash) = &mut self.s.heroes[seat as usize].runtime.dash {
            dash.target = Some(target);
            dash.follow_life = Some(life);
        }
    }
    pub(crate) fn dash_reveals(&self, team: Team, v: &state::Unit) -> bool {
        v.tracked
            && v.alive()
            && self.s.heroes.iter().any(|hero| {
                let Some(d) = &hero.runtime.dash else {
                    return false;
                };
                d.source.team == team
                    && d.follow_life == Some(v.life)
                    && self
                        .s
                        .units
                        .get(hero.id)
                        .is_some_and(|a| a.alive() && a.life == d.source.owner_life)
                    && d.target
                        .and_then(|id| self.s.units.get(id))
                        .is_some_and(|u| u.serial == v.serial)
            })
    }
    pub(crate) fn follow_blade(&mut self, inv: Invocation, target: EntityId) {
        let u = &self.s.units[inv.owner];
        if !u.alive() || u.root > self.s.tick || u.stunned > self.s.tick {
            return;
        }
        let origin = u.pos;
        let v = &mut self.s.units[target];
        let t = self.s.tick;
        if !v.alive() || origin.distance(v.pos) > inv.stat(&self.rules, "follow_limit") {
            return;
        }
        if v.immune_until <= t && (v.magic_shield <= 0. || v.magic_until <= t) {
            self.s.effects.apply(
                target,
                v,
                inv.owner,
                t,
                Status::Root,
                t + v.control(
                    t,
                    inv.read(&self.rules)
                        .effect(Trigger::OnLastChampionHit)
                        .duration_at(inv.key.rank),
                ),
                0.,
            );
        }
        let end = v.pos + inv.dir * inv.stat(&self.rules, "offset");
        let inv = Invocation {
            producer: inv.read(&self.rules).producer(Trigger::OnLastChampionHit),
            ..inv
        };
        self.dash_to(inv, end, inv.stat(&self.rules, "dash_estimate"));
    }
    pub(crate) fn move_skills(&mut self, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        for i in 0..SEATS {
            let id = self.s.heroes[i].id;
            let u = &self.s.units[id];
            if !u.alive() {
                continue;
            }
            if let Some((charmed, until)) = u.charm
                && until > t
                && let Some(a) = self.s.units.get(charmed)
            {
                let goal = a.pos;
                self.s.heroes[i].runtime.dash = None;
                self.walk(id, goal);
                continue;
            }
            let Some(mut dash) = self.s.heroes[i].runtime.dash.take() else {
                continue;
            };
            let spell = dash.source;
            let champ = spell.key.champion;
            if spell.owner != id || spell.owner_life != u.life {
                continue;
            }
            let def = spell.read(&self.rules);
            let permissions =
                spell
                    .producer
                    .and_then(|id| match &def.effects[id as usize].basic_effects[0] {
                        BasicEffect::Dash { permissions, .. } => permissions.as_ref(),
                        _ => None,
                    });
            if u.stunned > t
                && u.immune_until <= t
                && !permissions.is_some_and(|p| p.displacement_immune)
            {
                continue;
            }
            if champ == Champion::Vi {
                if !self.vi_dash(i, &mut dash, hits) {
                    self.s.heroes[i].runtime.dash = Some(dash)
                }
                continue;
            }
            if let (Some(target), Some(life)) = (dash.target, dash.follow_life) {
                let Some(v) = self
                    .s
                    .units
                    .get(target)
                    .filter(|v| v.alive() && v.life == life && v.untargetable <= t)
                else {
                    continue;
                };
                if v.pos.distance(spell.pos) > spell.stat(&self.rules, "follow_limit_estimate") {
                    continue;
                }
                dash.end = v.pos;
            }
            if permissions.is_some_and(|p| p.stop_on_enemy_collision) {
                let start = u.pos;
                let end = start.towards(dash.end, dash.speed * DT);
                let radius = spell.stat(&self.rules, "radius");
                let collision = self
                    .s
                    .units
                    .iter()
                    .filter(|(_, unit)| self.spell_candidate(unit, spell.team, Applies::Enemies))
                    .filter_map(|(_, unit)| {
                        contact(start - unit.previous, end - unit.pos, radius + unit.radius)
                    })
                    .min_by(f64::total_cmp);
                if let Some(fraction) = collision {
                    let pos = start + (end - start) * fraction;
                    self.s.units[id].pos = pos;
                    let center = pos + spell.dir * spell.value(&self.rules, "end_collision_offset");
                    self.s.magic.areas.push(Area {
                        spell,
                        point: center,
                        start: t,
                        until: t + 1,
                        pulses: None,
                        manual: false,
                    });
                    for rule in def.listeners(spell.producer, &[Trigger::OnDashHit]) {
                        if let BasicEffect::CooldownRefund {
                            fraction,
                            once_per_cast: true,
                            ..
                        } = rule.basic_effects[0]
                        {
                            let deadline = &mut self.s.heroes[i].ready[spell.key.slot.index()];
                            *deadline = deadline
                                .saturating_sub(
                                    (def.cooldown(spell.key.rank) as f64 * fraction) as u32,
                                )
                                .max(t)
                        }
                    }
                    continue;
                }
            }
            let u = &mut self.s.units[id];
            u.pos = u.pos.towards(dash.end, dash.speed * DT);
            u.ghost = t + 2;
            let landed = u.pos == dash.end;

            if landed {
                if let (Some(target), Some(_)) = (dash.target, dash.follow_life) {
                    u.order = Order::Attack(target);
                }
                self.movement_arrived(Invocation {
                    pos: self.s.units[id].pos,
                    ..spell
                });
            } else {
                self.s.heroes[i].runtime.dash = Some(dash)
            }
        }
    }
    pub(crate) fn start_data_dash(&mut self, i: usize, inv: Invocation) {
        let t = self.s.tick;
        let a = inv.read(&self.rules);
        let BasicEffect::Dash {
            range: Some(range),
            speed: Some(speed),
            ..
        } = &a.effects[inv.producer.unwrap() as usize].basic_effects[0]
        else {
            return;
        };
        if let Some(recast) = a.recast {
            let r = &mut self.s.heroes[i].runtime;
            if r.recast_until <= t {
                r.recasts = recast.initial_recasts;
                r.recast_until = t + ms(recast.window_ms);
            } else {
                r.recasts = r.recasts.saturating_sub(1)
            }
            r.recast_ready = t + ms(recast.period_ms);
        }
        let velocity = speed.base
            + if speed.add.is_some() {
                self.s.units[inv.owner].moving_speed(t)
            } else {
                0.
            };
        self.dash_to(inv, inv.pos.towards(inv.point, *range), velocity);
    }
    pub(crate) fn shoot_nearby(&mut self, inv: Invocation) -> bool {
        use definitions::Priority;
        let a = inv.read(&self.rules);
        let p = a.projectile().unwrap();
        let Selection::Priority(plan) = &p.selection else {
            return false;
        };
        let mut targets = Vec::new();
        let t = self.s.tick;
        let power = inv.power(&self.rules);
        // Both acquisition deadlines are relative to the original release.
        // Retrying on subsequent ticks must not restart the priority window.
        let (allow_other, recent) = if let Some(acquire) = p.acquire {
            let Some(seat) = self.s.units[inv.owner].seat else {
                return false;
            };
            let runtime = &self.s.heroes[seat as usize].runtime;
            let start = runtime.expires.saturating_sub(ms(acquire.deadline_ms));
            let recent = runtime
                .recent_basic
                .filter(|&(_, _, at)| t >= at && t - at < ms(acquire.recent_attack_ms));
            (t >= start + ms(acquire.fallback_ms), recent)
        } else {
            (true, None)
        };
        for (id, v) in self.s.units.iter() {
            if !self.spell_candidate(v, inv.team, Applies::Enemies) {
                continue;
            }
            let distance = inv.pos.distance(v.pos);
            let Some((priority, group)) =
                plan.priority
                    .iter()
                    .enumerate()
                    .find(|(_, group)| match group {
                        Priority::CharmedByOwner => v
                            .charm
                            .is_some_and(|(owner, until)| owner == inv.owner && t < until),
                        Priority::Hero => v.kind == Kind::Hero,
                        Priority::MinionBelowBaseHit => v.kind.minion() && v.hp <= power,
                        Priority::RecentAttack => {
                            recent.is_some_and(|(target, life, _)| target == id && life == v.life)
                        }
                        Priority::Other => allow_other,
                    })
            else {
                continue;
            };
            let radius = if plan.priority_groups.contains(group) {
                plan.priority_radius.unwrap()
            } else {
                plan.radius
            };
            if distance <= radius && self.visible(inv.team, v) {
                targets.push((priority, distance, v.serial, id))
            }
        }
        if targets.is_empty() {
            return false;
        }
        targets.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut left = p.count.unwrap();
        let cap = p.max_per_target.unwrap();
        let repeat = p.repeat_multiplier.unwrap_or(1.);
        let minion = p.minion_below_hp;
        for (_, _, _, target) in targets {
            let unit = &self.s.units[target];
            let base = power
                * minion
                    .filter(|b| unit.kind.minion() && unit.hp < unit.max_hp * b.fraction)
                    .map_or(1., |b| b.multiplier);
            for n in 0..left.min(cap) {
                self.launch(inv, Some(target), if n == 0 { base } else { base * repeat });
                left -= 1;
            }
            if left == 0 {
                break;
            }
        }
        true
    }
    pub(crate) fn hero_timers(&mut self, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        for i in 0..SEATS {
            let h = &self.s.heroes[i];
            let id = h.id;
            let u = &self.s.units[id];
            if !u.alive() {
                continue;
            }
            if h.champion == Champion::Vi {
                self.vi_clock(i, hits);
                continue;
            }
            if h.champion == Champion::MasterYi {
                self.yi_clock(i, hits);
                continue;
            }
            let pos = u.pos;
            let r = &h.runtime;
            if let Some((inv, when)) = r.pending
                && when <= t
            {
                self.s.heroes[i].runtime.pending = None;
                match inv.key.champion {
                    _ if inv
                        .read(&self.rules)
                        .projectile()
                        .is_some_and(|p| p.acquire.is_some()) =>
                    {
                        let mut flame = inv;
                        flame.pos = pos;
                        if !self.shoot_nearby(flame) && t < self.s.heroes[i].runtime.expires {
                            self.s.heroes[i].runtime.pending = Some((inv, t + 1))
                        }
                    }
                    Champion::Darius => self.decimate(inv, hits),
                    Champion::Leona => {
                        let mut landed = false;
                        let radius = inv.stat(&self.rules, "radius");
                        for (target, v) in self.s.units.iter() {
                            if self.spell_candidate(v, inv.team, Applies::Enemies)
                                && v.pos.distance(pos) <= radius + v.radius
                            {
                                hits.push(inv.hit(&self.rules, target));
                                landed = true
                            }
                        }
                        if landed {
                            self.s.heroes[i].runtime.guard =
                                t + inv.read(&self.rules).effect(Trigger::OnHit).extension()
                        }
                    }
                    _ => {}
                }
            }
            let h = &mut self.s.heroes[i];
            if let Some((_, until)) = h.runtime.empowered
                && until <= t
            {
                h.runtime.empowered = None;
            }
            let mut update = false;
            if h.champion == Champion::Ezreal && h.runtime.expires == t && h.runtime.stacks > 0 {
                h.runtime.stacks = 0;
                update = true
            }
            if h.champion == Champion::Leona && h.runtime.guard != 0 && h.runtime.guard <= t {
                h.runtime.guard = 0;
                update = true
            }
            if h.champion == Champion::Darius && h.runtime.expires == t && t > 0 {
                update = true
            }
            if update {
                self.refresh_stats(i)
            }
        }
    }
    pub(crate) fn essence(&mut self, i: usize, champion: bool) {
        let h = &mut self.s.heroes[i];
        let u = &mut self.s.units[h.id];
        let Some(p) = self
            .rules
            .try_passive(h.champion)
            .filter(|p| p.collects_fragments())
        else {
            return;
        };
        if !u.alive() {
            return;
        }
        let t = self.s.tick;
        let r = &mut h.runtime;
        let heal = if champion {
            let a = self.rules.spell(h.champion, Slot::R).unwrap();
            for rule in a
                .listeners(None, &[Trigger::OnTakedown])
                .filter(|_| a.recast.is_some())
            {
                // The takedown caller has already checked the passive credit deadline.
                if !rule.conditions.iter().all(|c| match c {
                    Condition::OwnerAlive => u.alive(),
                    Condition::CreditWithin { .. } => champion,
                    Condition::RecastWindowActive => r.recast_until > t,
                    _ => false,
                }) {
                    continue;
                }
                for op in &rule.basic_effects {
                    match op {
                        BasicEffect::ExtendDuration { ms: duration, .. } => {
                            r.recast_until = r.recast_until.max(t + ms(*duration))
                        }
                        BasicEffect::GrantRecast { amount } => {
                            r.recasts = r
                                .recasts
                                .saturating_add(*amount)
                                .min(a.recast.unwrap().max_recasts)
                        }
                        _ => unreachable!("validated recast operation"),
                    }
                }
            }
            p.effect(Trigger::OnTakedown).amount().eval(Inputs {
                level: h.level,
                ap: h.ap,
                ..Default::default()
            })
        } else {
            let fragment = p.effect(Trigger::OnMinionOrMonsterKill);
            r.stacks = r.stacks.saturating_add(1);
            if r.stacks < fragment.threshold() {
                return;
            }
            r.stacks = 0;
            fragment.amount().eval(Inputs {
                level: h.level,
                ap: h.ap,
                ..Default::default()
            })
        };
        u.hp = (u.hp + heal * u.healing(t)).min(u.max_hp)
    }
    pub(crate) fn enhanced_basic(&mut self, h: &mut Impact, hits: &mut Vec<Impact>) {
        let Some(i) = self.s.units[h.owner].seat else {
            return;
        };
        let Some((inv, until)) = self.s.heroes[i as usize].runtime.empowered.take() else {
            return;
        };
        if self.s.tick >= until {
            return;
        }
        let def = inv.read(&self.rules);
        let victim = &self.s.units[h.target];
        let permissions =
            inv.producer
                .and_then(|id| match &def.effects[id as usize].basic_effects[0] {
                    BasicEffect::EmpowerAttack { permissions, .. } => permissions.as_ref(),
                    _ => None,
                });
        if let Some(p) = permissions {
            let excluded=victim.kind==Kind::Ward || victim.kind.structure()
                && def.listeners(inv.producer,&[Trigger::OnEmpoweredHit]).any(|r|r.conditions.iter().any(|c|
                    matches!(c,Condition::Exclude(v) if v.contains(&parameters::Exclusion::Structure))));
            if excluded || p.consume_only_if.is_some() {
                self.s.heroes[i as usize].runtime.empowered = Some((inv, until));
                if excluded || victim.kind.structure() {
                    return;
                }
            }
        }
        let hero = &self.s.heroes[i as usize];
        let mut empowered = if let Some(rule) = def
            .listeners(inv.producer, &[Trigger::OnEmpoweredHit])
            .find(|e| matches!(e.basic_effects[0], BasicEffect::Damage { .. }))
        {
            let amount = rule.damage(Inputs {
                counter: hero.permanent_stacks,
                max_hp: victim.max_hp,
                monster: victim.kind == Kind::Monster,
                ..inv.inputs()
            });
            let mut hit = Impact::spell(h.owner, h.target, amount, rule.damage_school().into());
            hit.skill = Some(inv.key);
            hit.cast = Some(inv.cast);
            hit.producer = inv.producer;
            hit
        } else {
            inv.hit(&self.rules, h.target)
        };
        if inv.read(&self.rules).cone() {
            self.vi_cone(inv, h, hits);
            return;
        }
        if def
            .listeners(inv.producer, &[Trigger::OnEmpoweredHit])
            .next()
            .is_some()
        {
            h.contact_event = Some(Trigger::OnEmpoweredHit);
            empowered.contact_event = h.contact_event;
        }
        if inv.key.champion == Champion::Leona || empowered.damage_type != h.damage_type {
            hits.push(empowered)
        } else {
            h.skill = empowered.skill;
            h.cast = empowered.cast;
            h.producer = empowered.producer;
            h.damage += empowered.damage;
        }
    }
}

impl World {
    pub(crate) fn empower_range(&self, seat: Option<u8>) -> f64 {
        seat.and_then(|s| self.s.heroes[s as usize].runtime.empowered)
            .filter(|(_, until)| *until > self.s.tick)
            .map_or(0., |(inv, _)| inv.value(&self.rules, "range_bonus"))
    }
}

impl World {
    pub(crate) fn push_unit(
        &mut self,
        source: EntityId,
        id: EntityId,
        end: Point,
        ticks: u32,
    ) -> bool {
        let u = &mut self.s.units[id];
        let t = self.s.tick;
        if let Some(i) = u.seat
            && let Some(dash) = &self.s.heroes[i as usize].runtime.dash
            && let Some(rule) = dash.source.producer
            && let BasicEffect::Dash {
                permissions: Some(p),
                ..
            } = &dash.source.read(&self.rules).effects[rule as usize].basic_effects[0]
            && p.displacement_immune
        {
            return false;
        }
        if u.immune_until > t
            || u.magic_until > t && u.magic_shield > 0.
            || u.monster.is_some_and(|m| m.epic())
            || !u.alive()
            || u.kind.structure()
        {
            return false;
        }
        let p = if self.s.battle.is_some() {
            rift().reachable(end, u.path_radius, u.team)
        } else {
            end
        };
        let until = t + ticks.max(1);
        u.pushed = Some((p, until));
        u.interrupt_basic();
        self.s
            .effects
            .apply(id, u, source, t, Status::Stun, until, 0.);
        u.ghost = u.ghost.max(until);
        u.path = Default::default();
        if let Some(i) = u.seat {
            self.s.heroes[i as usize].runtime.dash = None
        }
        true
    }
    pub(crate) fn displacements(&mut self) {
        let t = self.s.tick;
        for (_, u) in self.s.units.iter_mut() {
            if !u.alive() {
                continue;
            }
            if let Some((p, end)) = u.pushed {
                let left = end.saturating_sub(t).max(1);
                let next = u.pos + (p - u.pos) * (1. / left as f64);
                if self.s.battle.is_none() || rift().walkable(next, u.path_radius, u.team) {
                    u.pos = next
                } else {
                    u.pushed = None
                }
                if left == 1 {
                    u.pushed = None
                }
            } else if let Some((center, end)) = u.fear {
                if t >= end {
                    u.fear = None;
                    continue;
                }
                let next = u.pos + (u.pos - center).unit() * (u.moving_speed(t) * DT);
                if self.s.battle.is_none() || rift().walkable(next, u.path_radius, u.team) {
                    u.pos = next
                }
            }
        }
    }
}
