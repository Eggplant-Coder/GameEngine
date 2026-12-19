//! Team-local handles prevent hidden spawns or arena recycling from leaking
//! through slot numbers. Only simulation boundaries and event publication
//! mutate this book. Reading a frame is side-effect free.
use crate::{state::*, *};
use serde::{Deserialize, Serialize};
const FIRST_DYNAMIC: u32 = 40;
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Knowledge {
    pub heroes: [Option<LastSeen>; SEATS],
    slots: Vec<Option<(u32, u32)>>,
    next: u32,
}
impl Knowledge {
    pub fn name(&mut self, id: EntityId) -> EntityId {
        if id.slot < FIRST_DYNAMIC {
            return id;
        }
        let slot = (id.slot - FIRST_DYNAMIC) as usize;
        if self.slots.len() <= slot {
            self.slots.resize(slot + 1, None)
        }
        if self.slots[slot].is_none_or(|(g, _)| g != id.generation) {
            self.slots[slot] = Some((id.generation, FIRST_DYNAMIC + self.next));
            self.next += 1;
        }
        self.lookup(id).unwrap()
    }
    fn lookup(&self, id: EntityId) -> Option<EntityId> {
        if id.slot < FIRST_DYNAMIC {
            return Some(id);
        }
        let &(g, slot) = self
            .slots
            .get((id.slot - FIRST_DYNAMIC) as usize)?
            .as_ref()?;
        (g == id.generation).then_some(EntityId {
            slot,
            generation: 1,
        })
    }
    fn resolve(&self, id: EntityId) -> Option<EntityId> {
        if id.slot < FIRST_DYNAMIC {
            return Some(id);
        }
        if id.generation != 1 {
            return None;
        }
        self.slots.iter().enumerate().find_map(|(i, s)| {
            let (generation, key) = (*s)?;
            (key == id.slot).then_some(EntityId {
                generation,
                slot: FIRST_DYNAMIC + i as u32,
            })
        })
    }
}
impl World {
    pub(crate) fn public_id(&self, team: Team, id: EntityId) -> Option<EntityId> {
        if self.s.battle.is_none() {
            Some(id)
        } else {
            self.s.knowledge[team.side()].lookup(id)
        }
    }
    pub(crate) fn decode_kind(
        &self,
        seat: u8,
        mut cmd: CommandKind,
    ) -> Result<CommandKind, Reject> {
        if self.s.battle.is_none() {
            return Ok(cmd);
        }
        if let CommandKind::Attack(target)
        | CommandKind::Smite(target)
        | CommandKind::Cast {
            target: Some(target),
            ..
        } = &mut cmd
        {
            *target = self.s.knowledge[Team::of(seat).side()]
                .resolve(*target)
                .ok_or(Reject::InvalidTarget)?;
        }
        Ok(cmd)
    }
    pub(crate) fn record_sight(&mut self) {
        for team in [Team::Blue, Team::Red] {
            let side = team.side();
            for (seat, h) in self.s.heroes.iter().enumerate() {
                let u = &self.s.units[h.id];
                if u.team != team && self.visible(team, u) {
                    self.s.knowledge[side].heroes[seat] = Some(LastSeen {
                        seat: seat as u8,
                        pos: u.pos,
                        hp: u.hp,
                        level: h.level,
                        tick: self.s.tick,
                    });
                }
            }
            if self.s.battle.is_none() {
                continue;
            }
            let mut new = Vec::new();
            for (id, u) in self.s.units.iter() {
                if id.slot >= FIRST_DYNAMIC
                    && self.s.knowledge[side].lookup(id).is_none()
                    && self.visible(team, u)
                {
                    new.push((u.serial, id))
                }
            }
            new.sort_unstable();
            for (_, id) in new {
                self.s.knowledge[side].name(id);
            }
        }
    }
    pub(crate) fn seen_positions(&self, team: Team) -> Vec<LastSeen> {
        self.s.knowledge[team.side()]
            .heroes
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
                .is_some_and(|a| a.target == Aim::Passive)
            {
                return false;
            }
            if !free || u.silence > t || h.rank[s] == 0 {
                return false;
            }
            if h.champion == Champion::Vi {
                if s == 0 && h.runtime.charge.is_some() {
                    return u.root <= t;
                }
                if s == 2 && h.e_charges == 0 {
                    return false;
                }
            }
            if matches!(h.champion, Champion::Ahri | Champion::Darius)
                && s == 3
                && h.runtime.recast_until > t
                && h.runtime.recasts > 0
            {
                return h.runtime.recast_ready <= t && u.root <= t;
            }
            if self
                .rules
                .spell(h.champion, Slot::ALL[s])
                .is_some_and(|a| a.has(Modifier::Recast))
                && self.can_burst(h.id)
            {
                return true;
            }
            if h.champion == Champion::Garen
                && s == 2
                && let Some(spin) = &h.spin
            {
                return t >= spin.start + HZ;
            }
            if h.champion == Champion::Ashe && (s == 0 && h.focus < 4 || s == 2 && h.e_charges == 0)
            {
                return false;
            }
            h.ready[s] <= t
                && self
                    .rules
                    .spell(h.champion, Slot::ALL[s])
                    .is_some_and(|a| a.mana(h.rank[s]) <= h.mana)
        });
        let jungle = matches!(i, 2 | 7);
        Actions {
            locomotion: free && u.root <= t && h.runtime.lock <= t && h.runtime.dash.is_none(),
            attack: free
                && h.spin.is_none()
                && h.runtime.dash.is_none()
                && h.runtime.lock <= t
                && u.attacks_at <= t,
            shop: !u.alive() || u.pos.distance(h.home) <= self.rules.lane.assumptions.shop_radius,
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
            magic_shield: if v.magic_until > t {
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
            revealed: active(v.revealed_until[team.side()]),
        }
    }
    pub(crate) fn visible_id(&self, team: Team, id: EntityId) -> Option<EntityId> {
        let u = self.s.units.get(id)?;
        if self.visible(team, u) {
            self.public_id(team, id)
        } else {
            None
        }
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
                        (
                            ProjectileKind::Spell(f.spell.key.champion, f.spell.key.slot),
                            f.homing.map(|t| t.0),
                        )
                    }
                    Payload::Basic { target, .. } => (ProjectileKind::Attack, Some(target)),
                    Payload::Flurry { target, .. } => (ProjectileKind::Flurry, Some(target)),
                    Payload::Volley { .. } => (ProjectileKind::Volley, None),
                    Payload::Hawk { .. } => (ProjectileKind::Hawk, None),
                    Payload::Crystal { .. } => (ProjectileKind::Crystal, None),
                };
                let target = target.filter(|&id| self.visible_id(team, id).is_some());
                Some(ProjectileView {
                    pos: p.pos,
                    speed: p.speed,
                    team: p.team,
                    owner: self.visible_id(team, p.owner),
                    dir: target.map_or(p.dir, |id| (self.s.units[id].pos - p.pos).unit()),
                    radius: p.radius,
                    kind,
                    target: target.and_then(|id| self.public_id(team, id)),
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
            if f.spell.team == team || self.point_shown(team, f.point) {
                let key = f.spell.key;
                areas.push(AreaView {
                    team: f.spell.team,
                    center: f.point,
                    radius: f.spell.stat(&self.rules, "radius"),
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
                center: a.pos,
                owner: target,
                until: self.s.tick + at(self.rules.objectives.attack_reveal),
                radius: self.rules.objectives.attack_reveal_range,
                kind: ZoneKind::Reveal(v.team),
            })
        }
    }
}
