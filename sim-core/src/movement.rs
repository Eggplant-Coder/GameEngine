use crate::{state::*, *};

// Capture the target before movement. A later seat must not chase a position
// the earlier seat has already reached during this tick.
#[derive(Clone, Copy)]
pub(crate) struct Approach {
    pub target: EntityId,
    pub center: Point,
    pub reach: f64,
}

impl World {
    fn basic_reach(&self, u: &Unit, v: &Unit) -> f64 {
        u.range + u.radius + v.radius + self.empower_range(u.seat)
    }

    pub(crate) fn movement(&mut self) {
        let t = self.tick();
        // A small preference for the previous tangent prevents changing sides
        // every tick inside a row of minions. No persistent path state is needed.
        let mut incoming = [Point::ZERO; SEATS];
        for (_, u) in self.s.units.iter_mut() {
            if let Some(seat) = u.seat {
                incoming[seat as usize] = u.pos - u.previous;
            }
            u.previous = u.pos;
        }
        // Resolve attack eligibility on the same positions for both teams.
        // Apply walks only after every seat chose its action for this tick.
        let mut goals = [None; SEATS];
        let mut approaches = [None; SEATS];
        for (seat, goal) in goals.iter_mut().enumerate() {
            let hero = &self.s.heroes[seat];
            let id = hero.id;
            let u = &self.s.units[id];
            if !u.alive()
                || hero.cast.is_some_and(|c| {
                    !self
                        .rules
                        .spell(hero.champion, c.slot)
                        .is_some_and(|s| s.can_move_during_cast)
                })
                || hero.runtime.lock > t
                || hero.runtime.dash.is_some()
                || (self.blocked(seat, parameters::Action::Move, false)
                    && self.blocked(seat, parameters::Action::Attack, false))
                || hero.recall_until != 0
                || u.stunned > t
                || u.swing.is_some()
            {
                continue;
            }
            if hero.cast.is_some() || self.blocked(seat, parameters::Action::Attack, false) {
                // Walking through a windup does not authorize a basic attack.
                *goal = match u.order {
                    Order::Move(p) | Order::AttackMove(p) => Some(p),
                    _ => None,
                };
                continue;
            }
            *goal = match u.order {
                Order::Idle => None,
                Order::Move(p) => Some(p),
                Order::Attack(target) => {
                    let p = self.engage(id, target);
                    if p.is_some() {
                        let v = &self.s.units[target];
                        approaches[seat] = Some(Approach {
                            target,
                            center: v.pos,
                            reach: self.basic_reach(&self.s.units[id], v),
                        });
                    }
                    p
                }
                Order::AttackMove(dest) => {
                    let pos = u.pos;
                    let pick = self
                        .s
                        .units
                        .iter()
                        .filter(|(_, v)| {
                            v.team == u.team.opp()
                                && v.alive()
                                && (pos - v.pos).len2() <= self.basic_reach(u, v).powi(2)
                                && self.exposed(v)
                                && self.visible(u.team, v)
                        })
                        .min_by(|(_, a), (_, b)| {
                            a.pos
                                .distance(dest)
                                .total_cmp(&b.pos.distance(dest))
                                .then(a.serial.cmp(&b.serial))
                        })
                        .map(|(i, _)| i);
                    if let Some(b) = pick {
                        self.engage(id, b)
                    } else {
                        Some(dest)
                    }
                }
            };
            if self.blocked(seat, parameters::Action::Move, false) {
                *goal = None;
            }
        }
        // Evaluate directional bonuses against one pre-move snapshot so
        // team order cannot change which low-health allies are in range.
        for (i, goal) in goals.iter().enumerate() {
            let h = &self.s.heroes[i];
            let Some(p) = self.rules.try_passive(h.champion) else {
                continue;
            };
            let Some(rule) = p.listeners(None, &[Trigger::OnStats]).find(|rule| {
                matches!(
                    rule.conditions.first(),
                    Some(Condition::MovingTowardLowAlly { .. })
                )
            }) else {
                continue;
            };
            let Condition::MovingTowardLowAlly { below, radius } = rule.conditions[0] else {
                continue;
            };
            let u = &self.s.units[h.id];
            let near = goal.is_some_and(|p| {
                self.s.heroes.iter().any(|ally| {
                    let a = &self.s.units[ally.id];
                    a.team == u.team
                        && a.alive()
                        && a.hp < a.max_hp * below
                        && a.pos.distance(u.pos) <= radius
                        && (p - u.pos).dot(a.pos - u.pos) > 0.
                })
            });
            self.s.units[h.id].directional_speed = if near { rule.stat(1) } else { 0. };
        }
        for (i, point) in goals.into_iter().enumerate() {
            if let Some(p) = point {
                self.walk_with_heading(self.s.heroes[i].id, p, incoming[i], approaches[i])
            }
        }
    }
    pub(crate) fn walk(&mut self, id: EntityId, p: Point) {
        self.walk_with_heading(id, p, Point::ZERO, None);
    }

    fn walk_with_heading(
        &mut self,
        id: EntityId,
        p: Point,
        incoming: Point,
        attack: Option<Approach>,
    ) {
        let u = &mut self.s.units[id];
        if u.root > self.s.tick {
            return;
        }
        let t = self.s.tick;
        let step = u.moving_speed(t) * DT;
        if self.s.battle.is_none() {
            u.pos = u.pos.towards(p, step);
            if u.pos == p && matches!(u.order, Order::Move(_)) {
                u.order = Order::Idle
            }
            return;
        }
        let nav = rift();
        let r = u.path_radius;
        let change = u.path.goal != p
            && (!matches!(u.order, Order::Attack(_))
                || (u.path.goal - p).len2() > 45. * 45.
                || u.path.next == u.path.points.len());
        if change || u.path.points.is_empty() && t >= u.path.retry {
            u.path.goal = p;
            u.path.next = 0;
            let dest = nav.reachable(p, r, u.team);
            if nav.clear(u.pos, dest, r, u.team) {
                u.path.points.clear();
                u.path.points.push(dest);
            } else {
                u.path.points = nav.path(u.pos, dest, r, u.team);
            }
            u.path.retry = t + sec(1);
        }
        // A path corner is a guide, not a tile that every unit must occupy.
        // Cut the corner only when the entire swept disc clears the next leg.
        while u.path.next + 1 < u.path.points.len()
            && u.pos.distance(u.path.points[u.path.next]) < r * 3. + 20.
            && nav.clear(u.pos, u.path.points[u.path.next + 1], r, u.team)
        {
            u.path.next += 1;
        }
        if let Some(&point) = u.path.points.get(u.path.next) {
            let q = if u.kind == Kind::Hero {
                // Preserve intermediate navigation corners around terrain.
                let approach = attack.filter(|_| u.path.next + 1 == u.path.points.len());
                self.steer_wave(id, point, step, incoming, approach)
            } else {
                u.pos.towards(point, step)
            };
            let u = &mut self.s.units[id];
            if nav.walkable(q, r, u.team) {
                u.pos = q;
                if u.pos == point {
                    u.path.next += 1;
                    u.path.retry = t + sec(1);
                }
            } else {
                u.path.next = 0;
                u.path.points.clear();
                u.path.retry = t + 1;
                return;
            }
        }
        let u = &mut self.s.units[id];
        if u.path.next >= u.path.points.len() && matches!(u.order, Order::Move(_)) {
            u.order = Order::Idle
        }
    }
    pub(crate) fn pursue(&mut self, id: EntityId, target: EntityId) {
        if let Some(p) = self.engage(id, target) {
            self.walk(id, p)
        }
    }
    /// Start a windup or return a chase point, without moving either unit.
    pub(crate) fn engage(&mut self, id: EntityId, target: EntityId) -> Option<Point> {
        let u = &self.s.units[id];
        let Some(v) = self.s.units.get(target).filter(|v| {
            v.alive()
                && v.team != u.team
                && self.exposed(v)
                && (u.team == Team::Neutral || self.visible(u.team, v))
        }) else {
            self.s.units[id].order = Order::Idle;
            return None;
        };
        let r = self.basic_reach(u, v);
        if (u.pos - v.pos).len2() > r * r {
            if u.ms > 0. {
                let goal = if v.kind.structure() {
                    v.pos.towards(u.pos, 0.92 * r)
                } else {
                    v.pos
                };
                return Some(goal);
            }
            return None;
        }
        if u.seat.is_some_and(|s| {
            let h = &self.s.heroes[s as usize];
            h.spin.is_some() || h.champion == Champion::Darius && h.runtime.pending.is_some()
        }) {
            return None;
        }
        let target_life = v.life;
        let u = &mut self.s.units[id];
        if u.attacks_at <= self.s.tick && u.attack_speed > 0. {
            let strike = u
                .seat
                .and_then(|s| self.s.heroes[usize::from(s)].armed_strike(&self.rules, self.s.tick));
            let garen_q_rank = u.seat.and_then(|i| {
                let h = &self.s.heroes[i as usize];
                (h.champion == Champion::Garen && h.q_until > self.s.tick).then_some(h.rank[0])
            });
            // Match the supplied Web-LOL Q cycle, using current attack speed.
            // A strike committed just before the buff expires remains empowered.
            let (windup, period) = if let Some(rank) = garen_q_rank {
                let q = self.rules.spell(Champion::Garen, Slot::Q).unwrap();
                let duration = q.stat("attack_period", rank)
                    - q.stat("attack_speed_reduction", rank) * u.attack_speed;
                let ticks = |seconds: f64| at(seconds).max(1);
                (
                    ticks(duration * q.stat("windup_ratio", rank)),
                    ticks(duration),
                )
            } else {
                (at(u.windup).max(1), at(1. / u.attack_speed).max(1))
            };
            u.swing = Some(Windup {
                target,
                finish: self.s.tick + windup,
                garen_q_rank,
            });
            if let Some(seat) = u.seat {
                let h = &mut self.s.heroes[seat as usize];
                if (h.champion == Champion::Vi || strike.is_some())
                    && let Some((inv, end)) = &mut h.runtime.empowered
                    && *end > self.s.tick
                {
                    if strike.is_some() {
                        inv.selected = Some((target, target_life));
                    }
                    *end = (*end).max(self.s.tick + windup + 1);
                }
            }
            u.attacks_at = self.s.tick + period.max(windup);
            self.emit(EventKind::Basic, id, Some(target), 0.)
        }
        None
    }
}
