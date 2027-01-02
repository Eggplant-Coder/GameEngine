//! Per-team visibility and last known hero positions. Visible references use arena handles.
use crate::{state::*, *};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Sparse index of extra fixed reveals and mark hosts. The serial is a
/// lookup hint only: recycled handles and a new life must both fail closed.
pub(crate) type Sources = BTreeMap<u64, Subject>;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Subject {
    id: EntityId,
    life: u32,
    true_until: [u32; 2],
}

fn index_subject<'a>(sources: &'a mut Sources, id: EntityId, u: &Unit) -> &'a mut Subject {
    let new = || Subject {
        id,
        life: u.life,
        true_until: [0; 2],
    };
    let subject = sources.entry(u.serial).or_insert_with(new);
    if subject.id != id || subject.life != u.life {
        *subject = new();
    }
    subject
}

/// Only non-cancellable timed reveals can be merged by maximum deadline.
/// Dash and mark vision read their host instead.
pub(crate) fn grant(
    sources: &mut Sources,
    id: EntityId,
    u: &mut Unit,
    team: Team,
    kind: Detection,
    until: u32,
) {
    let deadline = match kind {
        Detection::Standard => &mut u.revealed_until[team.side()],
        Detection::TrueSight => &mut index_subject(sources, id, u).true_until[team.side()],
    };
    *deadline = (*deadline).max(until);
}

impl State {
    pub(crate) fn indexed_for_sight(&self, id: EntityId, life: u32) -> bool {
        self.units
            .get(id)
            .and_then(|u| self.sight_sources.get(&u.serial))
            .is_some_and(|s| s.id == id && s.life == life)
    }
    pub(crate) fn index_mark_sight(&mut self, target: EntityId) {
        index_subject(&mut self.sight_sources, target, &self.units[target]);
    }
    pub(crate) fn prune_sight_sources(&mut self) {
        if self.sight_sources.is_empty() {
            return;
        }
        self.sight_sources.retain(|&serial, s| {
            self.units
                .get(s.id)
                .is_some_and(|u| u.serial == serial && u.life == s.life && u.alive())
                && (s.true_until.iter().any(|&n| n > self.tick)
                    || self.effects.marks_on(s.id).iter().any(|m| {
                        matches!(
                            m.kind,
                            spellbook::MarkKind::Attached { .. }
                                | spellbook::MarkKind::Revealing { .. }
                                | spellbook::MarkKind::PullSight
                        )
                    }))
        })
    }
    pub(crate) fn valid_sight_sources(&self) -> bool {
        self.sight_sources.iter().all(|(&serial, s)| {
            self.units
                .get(s.id)
                .is_some_and(|u| u.serial == serial && u.life == s.life)
                && s.true_until
                    .iter()
                    .all(|&n| n <= self.tick.saturating_add(ms(definitions::MAX_MS)))
        })
    }
}

impl Detection {
    fn allows(self, hidden: bool) -> bool {
        !hidden || self == Detection::TrueSight
    }
}

impl EffectDefinition {
    /// A fixed-duration ground reveal starts on its own event's clock.
    /// It need not inherit the damage query's delay or radius.
    pub(crate) fn ground_sight(
        &self,
        owner: EntityId,
        center: Point,
        start: u32,
        rank: u8,
    ) -> Option<Zone> {
        let BasicEffect::Vision {
            radius: Some(radius),
            ..
        } = self.basic_effects.first()?
        else {
            return None;
        };
        Some(Zone {
            area_cast: None,
            owner,
            center,
            until: start + self.duration_at(rank),
            radius: *radius,
            kind: self.zone_kind(),
        })
    }

    pub(crate) fn unit_detection(&self) -> Option<Detection> {
        self.basic_effects.iter().find_map(|op| match op {
            BasicEffect::Vision {
                detection,
                radius: None,
                lifetime: None,
                ..
            } => Some(*detection),
            _ => None,
        })
    }
    pub(crate) fn zone_kind(&self) -> ZoneKind {
        let (d, o) = self
            .basic_effects
            .iter()
            .find_map(|op| match op {
                BasicEffect::Vision {
                    detection,
                    occlusion,
                    ..
                } => Some((*detection, occlusion.unwrap_or_default())),
                _ => None,
            })
            .expect("compiled zone must have a Vision operation");
        match (d, o) {
            (Detection::Standard, Occlusion::RadiusOnly) => ZoneKind::Sight,
            _ => ZoneKind::Field(d, o),
        }
    }
}

impl Zone {
    fn team(&self, units: &Pool<Unit>) -> Option<Team> {
        match self.kind {
            ZoneKind::Reveal(team) => Some(team),
            ZoneKind::Sight | ZoneKind::Field(..) => Some(units.get(self.owner)?.team),
        }
    }
}
#[cfg(test)]
thread_local! {
    pub(crate) static QUERIES: std::cell::Cell<u64> = const {std::cell::Cell::new(0)};
    pub(crate) static RAYS: std::cell::Cell<u64> = const {std::cell::Cell::new(0)};
}
impl World {
    pub(crate) fn visible(&self, team: Team, u: &Unit) -> bool {
        #[cfg(test)]
        crate::sight::QUERIES.with(|n| n.set(n.get() + 1));
        if u.team == team {
            return true;
        }
        if !u.alive() || u.untargetable > self.s.tick {
            return false;
        }
        if u.kind == Kind::Super && self.s.battle.is_some() {
            return true;
        }
        let hidden = u.stealth_at.is_some_and(|start| start <= self.tick());
        if team != Team::Neutral && self.unit_reveal_until(team, u, hidden) > self.tick() {
            return true;
        }
        if self.area_visible(team, u, hidden) {
            return true;
        }
        if hidden {
            return self.control_vision(team, u.pos)
                || self.vision.any(Bounds::disc(u.pos, 0.), |i| {
                    self.s.units.get(i).is_some_and(|v| {
                        v.alive()
                            && v.team == team
                            && v.kind == Kind::Turret
                            && u.pos.distance(v.pos) <= 1100.
                            && rift().sight(v.pos, u.pos)
                    })
                });
        }
        if let Some(b) = &self.s.battle
            && b.jungle.shrines.iter().any(|&(owner, p, ends)| {
                owner == team
                    && ends > self.s.tick
                    && (u.pos - p).len2() <= self.rules.jungle.assumptions.shrine_sight.powi(2)
                    && rift().sight(p, u.pos)
            })
        {
            return true;
        }
        self.vision.any(Bounds::disc(u.pos, 0.), |id| {
            let Some(v) = self.s.units.get(id) else {
                return false;
            };
            v.team == team
                && v.alive()
                && v.sight > 0.
                && !(v.kind == Kind::Ward
                    && v.stealth_at.is_some()
                    && self.control_vision(team.opp(), v.pos))
                && (v.pos - u.pos).len2() <= v.sight * v.sight
                && (self.s.battle.is_none() || {
                    let a = if v.kind.structure() {
                        v.pos.towards(u.pos, v.radius)
                    } else {
                        v.pos
                    };
                    let b = if u.kind.structure() {
                        u.pos.towards(v.pos, u.radius)
                    } else {
                        u.pos
                    };
                    rift().sight(a, b)
                })
        })
    }
    fn area_visible(&self, team: Team, u: &Unit, hidden: bool) -> bool {
        self.s.zones.iter().any(|z| {
            if z.until <= self.tick()
                || z.team(&self.s.units) != Some(team)
                || (z.center - u.pos).len2() > z.radius * z.radius
            {
                return false;
            }
            // Both requirements belong to this same source.
            let (detection, occlusion) = match z.kind {
                ZoneKind::Field(d, o) => (d, o),
                _ => (Detection::Standard, Occlusion::RadiusOnly),
            };
            detection.allows(hidden)
                && (occlusion == Occlusion::RadiusOnly
                    || self.s.battle.is_none()
                    || rift().sight(z.center, u.pos))
        })
    }

    fn unit_reveal_until(&self, team: Team, u: &Unit, hidden: bool) -> u32 {
        let mut until = if hidden {
            0
        } else {
            u.revealed_until[team.side()]
        };
        if let Some(s) = self.s.sight_sources.get(&u.serial)
            && s.life == u.life
            && self
                .s
                .units
                .get(s.id)
                .is_some_and(|v| v.serial == u.serial && v.life == u.life)
        {
            until = until.max(s.true_until[team.side()]);
            for m in self.s.effects.marks_on(s.id) {
                if m.target != s.id || m.life != s.life || m.until <= self.tick() {
                    continue;
                }
                let (key, life) = match m.kind {
                    spellbook::MarkKind::PullSight => {
                        if !hidden
                            && u.pushed.is_some_and(|(_, end)| end == m.until)
                            && self
                                .s
                                .units
                                .get(m.owner)
                                .is_some_and(|caster| caster.team == team)
                        {
                            until = until.max(m.until);
                        }
                        continue;
                    }
                    spellbook::MarkKind::Attached {
                        key, caster_life, ..
                    }
                    | spellbook::MarkKind::Revealing {
                        key, caster_life, ..
                    } => (key, caster_life),
                    _ => continue,
                };
                let Some(caster) = self.s.units.get(m.owner) else {
                    continue;
                };
                if caster.team != team || caster.life != life {
                    continue;
                }
                let detection = self
                    .rules
                    .spell(key.champion, key.slot)
                    .and_then(|d| d.index.as_ref()?.mark_sight);
                if detection.is_some_and(|d| d.allows(hidden)) {
                    until = until.max(m.until);
                }
            }
        }
        if until <= self.tick()
            && !self.s.magic.links.is_empty()
            && self.s.magic.links.iter().any(|link| {
                let inv = link.spell;
                inv.team == team
                    && link.until > self.tick()
                    && link.life == u.life
                    && self
                        .s
                        .units
                        .get(link.victim)
                        .is_some_and(|v| v.serial == u.serial)
                    && self
                        .s
                        .units
                        .get(link.owner)
                        .is_some_and(|v| v.alive() && v.life == inv.owner_life)
                    && inv
                        .read(&self.rules)
                        .listeners(None, &[Trigger::WhileTethered])
                        .any(|r| r.unit_detection().is_some_and(|d| d.allows(hidden)))
            })
        {
            until = self.tick() + 1;
        }
        if until <= self.tick() && self.follow_sight(team, u, hidden) {
            until = self.tick() + 1;
        }
        until
    }

    #[cfg(test)]
    pub(crate) fn dash_reveals(&self, team: Team, v: &Unit) -> bool {
        self.follow_sight(team, v, v.stealth_at.is_some_and(|t| t <= self.tick()))
    }

    fn follow_sight(&self, team: Team, v: &Unit, hidden: bool) -> bool {
        v.tracked
            && v.alive()
            && self.s.heroes.iter().any(|hero| {
                let Some(d) = &hero.runtime.dash else {
                    return false;
                };
                if d.source.team != team
                    || d.follow_life != Some(v.life)
                    || !d
                        .target
                        .and_then(|id| self.s.units.get(id))
                        .is_some_and(|target| target.serial == v.serial)
                    || !self.s.units.get(d.source.owner).is_some_and(|a| {
                        a.alive() && a.life == d.source.owner_life && hero.id == d.source.owner
                    })
                {
                    return false;
                }
                d.source
                    .producer
                    .and_then(|id| {
                        d.source
                            .read(&self.rules)
                            .index
                            .as_ref()?
                            .rules
                            .get(usize::from(id))?
                            .sight
                    })
                    .is_some_and(|det| det.allows(hidden))
            })
    }
    pub(crate) fn cast_pose(&self, team: Team, u: &Unit, h: &Hero) -> Option<CastPose> {
        if !u.alive() {
            return None;
        }
        if let Some(c) = h.cast {
            let def = self.rules.spell(h.champion, c.slot)?;
            let facing = match def.aim() {
                Aim::Direction | Aim::Ground => Some((c.point - u.pos).unit()),
                Aim::Enemy | Aim::Ally | Aim::Any => c
                    .target
                    .and_then(|id| self.visible_id(team, id))
                    .map(|id| (self.s.units[id].pos - u.pos).unit()),
                _ => None,
            };
            return Some(CastPose {
                slot: c.slot,
                start: c.finish.saturating_sub(at(def.cast)),
                finish: c.finish,
                facing,
            });
        }
        // Decimate is mobile while winding up, so it has no blocking CastState.
        if h.champion == Champion::Darius
            && let Some((inv, finish)) = h.runtime.pending
            && inv.key.slot == Slot::Q
        {
            return Some(CastPose {
                slot: Slot::Q,
                start: finish.saturating_sub(at(inv.stat(&self.rules, "delay"))),
                finish,
                facing: None,
            });
        }
        None
    }

    pub(crate) fn ally_ultimate_ready(&self, team: Team) -> u16 {
        let mut mask = 0;
        let tick = self.tick();
        for (seat, h) in self.s.heroes.iter().enumerate() {
            if Team::of(seat as u8) != team || h.rank[3] == 0 {
                continue;
            }
            // A ready recast replaces the initial cooldown during the recast window.
            // Mana, crowd control and valid targets are not part of the cooldown signal.
            let runtime = &h.runtime;
            let ready_at = if runtime.has_recast(tick) {
                runtime.recast_ready
            } else {
                h.ready[3]
            };
            if cooldown::ready(ready_at, tick) {
                mask |= 1 << seat;
            }
        }
        mask
    }

    pub(crate) fn record_sight(&mut self) {
        self.s.knowledge.prune(self.s.tick, &self.s.heroes);
        for team in [Team::Blue, Team::Red] {
            let side = team.side();
            for seat in 0..SEATS {
                let h = &self.s.heroes[seat];
                let u = &self.s.units[h.id];
                if u.team != team && self.visible(team, u) {
                    self.s.enemy_inventory[seat] = Some(h.items);
                    self.s.last_seen[side][seat] = Some(LastSeen {
                        seat: seat as u8,
                        pos: u.pos,
                        hp: u.hp,
                        level: h.level,
                        tick: self.s.tick,
                    });
                    self.remember_enemy(seat);
                }
            }
        }
    }
    pub(crate) fn seen_positions(&self, team: Team) -> Vec<LastSeen> {
        self.s.last_seen[team.side()]
            .iter()
            .flatten()
            .filter(|h| !self.visible(team, &self.s.units[self.actor(h.seat)]))
            .copied()
            .collect()
    }
    pub(crate) fn actions(&self, i: usize) -> Actions {
        let h = &self.s.heroes[i];
        let u = &self.s.units[h.id];
        let b = &h.buffs;
        let t = self.tick();
        let free = !self.done() && u.alive() && u.stunned <= t && h.cast.is_none();
        let cap = h.level.div_ceil(2).min(5);
        let learn = std::array::from_fn(|s| {
            h.skill_points > 0
                && h.rank[s]
                    < if s == 3 {
                        u8::from(h.level >= 6) + u8::from(h.level >= 11) + u8::from(h.level >= 16)
                    } else {
                        cap
                    }
        });
        let cast = std::array::from_fn(|s| {
            if self
                .rules
                .spell(h.champion, Slot::ALL[s])
                .is_some_and(|a| a.aim() == Aim::Passive)
            {
                return false;
            }
            if let Some(p) = h.runtime.phase
                && p.inv.key.slot == Slot::ALL[s]
                && let Some(plan) = p.channel_recast(&self.rules)
            {
                return free
                    && !p.cut(&self.rules, u, t)
                    && u.silence <= t
                    && p.shots.ready(t, plan.initial_recasts, p.window(plan));
            }
            if !self.dash_allows(i, Slot::ALL[s])
                || self.blocked(i, parameters::Action::Cast, true)
                || !free
                || u.silence > t
                || h.rank[s] == 0
            {
                return false;
            }
            if self
                .rules
                .spell(h.champion, Slot::ALL[s])
                .and_then(|rule| rule.ammo.as_ref())
                .is_some_and(|ammo| !h.stock[s].available(t, ammo.max))
            {
                return false;
            }
            if let Some(d) = h.runtime.defense.filter(|d| d.inv.key.slot == Slot::ALL[s])
                && let Some((enabled, cost)) = d.manual(&self.rules, t)
            {
                return enabled && h.mana >= cost;
            }
            if h.champion == Champion::Vi {
                if s == 0 && h.runtime.phase.is_some() {
                    return u.root <= t;
                }
                if s == 2 && h.e_charges == 0 {
                    return false;
                }
            }
            if (h.champion == Champion::Darius
                || self
                    .rules
                    .spell(h.champion, Slot::R)
                    .is_some_and(|a| a.recast.is_some()))
                && s == 3
                && h.runtime.has_recast(t)
            {
                return cooldown::ready(h.runtime.recast_ready, t) && u.root <= t;
            }
            if self
                .rules
                .spell(h.champion, Slot::ALL[s])
                .is_some_and(|a| a.recastable())
                && self.burst_cast(h.id, Slot::ALL[s]).is_some()
            {
                return true;
            }
            if h.champion == Champion::Garen
                && s == 2
                && let Some(spin) = &h.spin
            {
                return t >= self.rules.spin_recast_tick(spin);
            }
            if h.champion == Champion::Ashe
                && (s == 0
                    && h.focus
                        < self
                            .rules
                            .spell(Champion::Ashe, Slot::Q)
                            .unwrap()
                            .counter()
                            .limit()
                    || s == 2 && h.e_charges == 0)
            {
                return false;
            }
            h.runtime
                .delayed_cooldown
                .is_none_or(|(slot, _)| slot.index() != s)
                && cooldown::ready(h.ready[s], t)
                && self.rules.spell(h.champion, Slot::ALL[s]).is_some_and(|a| {
                    if a.index.as_ref().is_none_or(|ir| ir.incomplete)
                        || (a.blink_blocked_by_root() && u.root > t)
                    {
                        return false;
                    }
                    if a.toggle && h.runtime.toggle.is_some_and(|x| x.key.slot == Slot::ALL[s]) {
                        return true;
                    }
                    if a.cost
                        .health
                        .as_ref()
                        .is_some_and(|p| u.hp < u.max_hp * p.minimum_cast_health_fraction)
                    {
                        return false;
                    }
                    a.active_cost(
                        if h.runtime.expires > t {
                            h.runtime.stacks
                        } else {
                            0
                        },
                        h.rank[s],
                    ) <= h.mana
                })
        });
        let jungle = crate::seat_role(i) == crate::Role::Jungle;
        Actions {
            locomotion: !self.blocked(i, parameters::Action::Move, true)
                && (free
                    || !self.done()
                        && u.alive()
                        && u.stunned <= t
                        && h.cast.is_some_and(|c| {
                            self.rules
                                .spell(h.champion, c.slot)
                                .is_some_and(|s| s.can_move_during_cast)
                        }))
                && u.root <= t
                && h.runtime.lock <= t
                && h.runtime.dash.is_none(),
            attack: !self.blocked(i, parameters::Action::Attack, true)
                && free
                && h.spin.is_none()
                && h.runtime.dash.is_none()
                && h.runtime.lock <= t
                && u.attacks_at <= t,
            shop: self.can_trade(i),
            recall: free && h.recall_until == 0,
            learn,
            cast,
            flash: free && b.flash_ready <= t && u.root <= t,
            heal: free && !jungle && b.heal_ready <= t,
            smite: free && jungle && b.smites > 0 && b.smite_ready <= t && self.s.battle.is_some(),
            ward: free
                && self.s.battle.is_some()
                && if b.eye != 0 {
                    b.eye_lock <= t
                } else {
                    b.wards > 0 && b.ward_ready <= t
                },
        }
    }
    pub(crate) fn effects(&self, team: Team, v: &Unit, h: Option<&Hero>) -> Effects {
        let t = self.tick();
        let active = |until| if until > t { until } else { 0 };
        Effects {
            magic_shield: (if v.magic_only_until > t {
                v.magic_only
            } else {
                0.
            }) + if v.magic_until > t {
                v.magic_shield
            } else {
                0.
            },
            shield: v.stone + v.overheal + if v.shield_until > t { v.shield } else { 0. },
            stunned: active(v.stunned),
            silenced: active(v.silence),
            rooted: active(v.root),
            slowed: active(v.slow_until),
            haste: active(v.haste_until),
            red: h.map_or(0, |h| active(h.buffs.red)),
            blue: h.map_or(0, |h| active(h.buffs.blue)),
            baron: h.map_or(0, |h| active(h.buffs.baron)),
            elder: h.map_or(0, |h| active(h.buffs.elder)),
            revealed: active(self.unit_reveal_until(
                team,
                v,
                v.stealth_at.is_some_and(|start| start <= t),
            )),
        }
    }
    pub(crate) fn visible_id(&self, team: Team, id: EntityId) -> Option<EntityId> {
        let u = self.s.units.get(id)?;
        self.visible(team, u).then_some(id)
    }
    fn point_shown(&self, team: Team, p: Point) -> bool {
        let mut marker = Unit::blank(Kind::Ward, Team::Neutral, p, 0);
        marker.sight = 0.;
        self.visible(team, &marker)
    }
    pub(crate) fn projectile_view(&self, team: Team) -> Vec<ProjectileView> {
        self.s
            .shots
            .iter()
            .filter_map(|p| {
                if p.team != team && !self.point_shown(team, p.pos) {
                    return None;
                }
                let (kind, target) = match p.kind {
                    Payload::Spell(key) => {
                        let f = self.s.magic.flights.get(key)?;
                        let kind = if f.spell.read(&self.rules).mode(FlightMode::Fan) {
                            ProjectileKind::Volley
                        } else {
                            ProjectileKind::Spell(f.spell.key.champion, f.spell.key.slot)
                        };
                        (kind, f.homing.map(|t| t.0))
                    }
                    Payload::Basic { target, .. } => (ProjectileKind::Attack, Some(target)),
                    Payload::Flurry { target, .. } => (ProjectileKind::Flurry, Some(target)),
                    Payload::Hawk { .. } => (ProjectileKind::Hawk, None),
                    Payload::Crystal { .. } => (ProjectileKind::Crystal, None),
                };
                let target = target.and_then(|id| self.visible_id(team, id));
                Some(ProjectileView {
                    pos: p.pos,
                    speed: p.speed,
                    team: p.team,
                    owner: self.visible_id(team, p.owner),
                    dir: target.map_or(p.dir, |id| (self.s.units[id].pos - p.pos).unit()),
                    radius: p.radius,
                    kind,
                    target,
                })
            })
            .collect()
    }
    pub(crate) fn area_view(&self, team: Team) -> Vec<AreaView> {
        let mut areas: Vec<_> = self
            .s
            .zones
            .iter()
            .filter_map(|z| {
                let who = z.team(&self.s.units)?;
                (who == team && z.until > self.s.tick).then_some(AreaView {
                    team,
                    center: z.center,
                    until: z.until,
                    radius: z.radius,
                    kind: 0,
                })
            })
            .collect();
        if let Some(b) = &self.s.battle {
            for &(who, p, t) in &b.jungle.shrines {
                if who == team || self.point_shown(team, p) {
                    areas.push(AreaView {
                        team: who,
                        center: p,
                        until: t,
                        radius: self.rules.jungle.assumptions.shrine_sight,
                        kind: 1,
                    });
                }
            }
        }
        for f in &self.s.magic.areas {
            let Some((center, radius)) = self.field_geometry(f) else {
                continue;
            };
            if f.spell.team == team
                || (self.point_shown(team, center)
                    && (!f
                        .spell
                        .read(&self.rules)
                        .area()
                        .is_some_and(|a| a.follows())
                        || self.visible_id(team, f.spell.owner).is_some()))
            {
                let key = f.spell.key;
                areas.push(AreaView {
                    team: f.spell.team,
                    center,
                    radius,
                    until: f.until,
                    kind: 10 + key.champion as u16 * 4 + key.slot as u16,
                })
            }
        }
        areas
    }
    pub(crate) fn expose_attack(&mut self, id: EntityId, target: EntityId) {
        let Some(a) = self.s.units.get(id) else {
            return;
        };
        let v = &self.s.units[target];
        if a.team == v.team.opp()
            && v.team != Team::Neutral
            && a.kind == Kind::Hero
            && !self.visible(v.team, a)
        {
            self.s.zones.push(Zone {
                area_cast: None,
                center: a.pos,
                owner: target,
                until: self.s.tick + at(self.rules.objectives.attack_reveal),
                radius: self.rules.objectives.attack_reveal_range,
                kind: ZoneKind::Reveal(v.team),
            })
        }
    }
}

impl World {
    /// Optional UI comparison against current HP. Does not submit a damage
    /// event, consume a shield, or expose a hidden target.
    pub fn lethal_hint(&self, seat: u8, slot: Slot, target: EntityId) -> Option<bool> {
        let h = self.s.heroes.get(seat as usize)?;
        let rank = h.rank[slot.index()];
        let d = self.rules.spell(h.champion, slot)?;
        let hint = d.lethal_indicator.as_ref()?;
        if rank == 0 || !hint.indicator_only || !hint.ignores_shields_and_invulnerability {
            return None;
        }
        let victim = self.s.units.get(target)?;
        if victim.kind != Kind::Hero
            || victim.team != Team::of(seat).opp()
            || !self.visible(Team::of(seat), victim)
        {
            return None;
        }
        let rule = d.effects.iter().find(|e| e.key == hint.damage_ref)?;
        let amount = rule.damage(Inputs {
            rank,
            ap: h.ap,
            bonus_hp: h.bonus_hp,
            ..Default::default()
        });
        match hint.compares {
            parameters::CompareWith::CurrentHealth => Some(victim.hp <= amount),
        }
    }
}
