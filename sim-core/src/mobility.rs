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
        let v = &mut self.s.units[target];
        let t = self.s.tick;
        if !v.alive() {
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
            if u.stunned > t && u.immune_until <= t {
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
    pub(crate) fn spirit_rush(&mut self, i: usize, inv: Invocation) {
        let t = self.s.tick;
        let r = &mut self.s.heroes[i].runtime;
        if r.recast_until <= t {
            r.recasts = inv.stat(&self.rules, "charges") as u8;
            r.recast_until = t + at(inv.stat(&self.rules, "window"))
        } else {
            r.recasts = r.recasts.saturating_sub(1)
        }
        r.recast_ready = t + at(inv.stat(&self.rules, "period"));
        let speed = inv.stat(&self.rules, "dash") + self.s.units[inv.owner].moving_speed(t);
        self.dash_to(
            inv,
            inv.pos.towards(inv.point, inv.stat(&self.rules, "range")),
            speed,
        );
    }
    pub(crate) fn shoot_nearby(&mut self, inv: Invocation, rush: bool) -> bool {
        let radius = inv.stat(&self.rules, "radius");
        let mut targets = Vec::new();
        let t = self.s.tick;
        for (id, v) in self.s.units.iter() {
            if !self.spell_candidate(v, inv.team, Applies::Enemies) {
                continue;
            }
            let d = inv.pos.distance(v.pos);
            let charmed = v
                .charm
                .is_some_and(|(o, until)| o == inv.owner && t < until);
            let priority = if charmed {
                0
            } else if v.kind == Kind::Hero {
                1
            } else if v.kind.minion() && v.hp < inv.power(&self.rules) {
                2
            } else {
                3
            };
            let bound = if !rush && priority <= 1 {
                inv.stat(&self.rules, "priority_range")
            } else {
                radius
            };
            if d <= bound && self.visible(inv.team, v) {
                targets.push((priority, d, v.serial, id))
            }
        }
        if targets.is_empty() {
            return false;
        }
        targets.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let count = inv.stat(&self.rules, "count") as usize;
        for k in 0..count {
            if rush && k >= targets.len() {
                break;
            }
            let target = targets[if rush { k } else { 0 }].3;
            let v = &self.s.units[target];
            let mut power = inv.power(&self.rules);
            if !rush {
                if k > 0 {
                    power *= inv.stat(&self.rules, "repeat")
                }
                if v.kind.minion() && v.hp < v.max_hp * inv.stat(&self.rules, "minion_hp") {
                    power *= inv.stat(&self.rules, "minion_multiplier")
                }
            }
            self.launch(inv, Some(target), power);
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
                    Champion::Ahri => {
                        let mut flame = inv;
                        flame.pos = pos;
                        if !self.shoot_nearby(flame, false) && t < self.s.heroes[i].runtime.expires
                        {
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
        if !u.alive() || h.champion != Champion::Ahri {
            return;
        }
        let t = self.s.tick;
        let p = self.rules.passive(h.champion);
        let r = &mut h.runtime;
        let heal = if champion {
            let a = self.rules.spell(h.champion, Slot::R).unwrap();
            if r.recast_until > t {
                r.recast_until = r
                    .recast_until
                    .max(t + a.effect(Trigger::OnTakedown).extension());
                r.recasts = (r.recasts + 1).min(a.stat("limit", 1) as u8);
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
        let empowered = inv.hit(&self.rules, h.target);
        if inv.read(&self.rules).cone() {
            self.vi_cone(inv, h, hits);
            return;
        }
        if inv.key.champion == Champion::Leona {
            hits.push(empowered)
        } else {
            h.skill = empowered.skill;
            h.damage += empowered.damage;
        }
    }
}

impl World {
    pub(crate) fn empower_range(&self, seat: Option<u8>) -> f64 {
        seat.and_then(|s| self.s.heroes[s as usize].runtime.empowered)
            .filter(|(_, until)| *until > self.s.tick)
            .map_or(0., |(inv, _)| inv.stat(&self.rules, "range_bonus"))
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
