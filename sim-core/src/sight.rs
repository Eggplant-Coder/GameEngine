//! Per-team visibility and last known hero positions. Visible references use arena handles.
use crate::{state::*, *};
impl World {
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
        for team in [Team::Blue, Team::Red] {
            let side = team.side();
            for (seat, h) in self.s.heroes.iter().enumerate() {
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
                    if a.index.as_ref().is_none_or(|ir| ir.incomplete) {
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
        let jungle = matches!(i, 2 | 7);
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
            revealed: active(v.revealed_until[team.side()]).max(if self.dash_reveals(team, v) {
                t + 1
            } else {
                0
            }),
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
                let who = match z.kind {
                    ZoneKind::Reveal(who) => who,
                    ZoneKind::Sight => self.s.units.get(z.owner)?.team,
                };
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
