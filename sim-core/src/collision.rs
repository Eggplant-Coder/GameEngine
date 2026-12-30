//! Local avoidance complements static routing. The previous index provides
//! candidates; contacts are ordered by logical creation, never by pool rows.
use crate::{movement::Approach, state::Unit, *};
// Include neighbors that can come into contact as the crowd is separated.
const NEIGHBOR_MARGIN: f64 = 16.;
const MAX_PASSES: usize = 5;
fn solid(v: &Unit) -> bool {
    v.alive() && v.path_radius > 0. && !v.kind.structure() && v.kind != Kind::Ward
}
fn blocks_ghost(v: &Unit) -> bool {
    matches!(v.monster, Some(MonsterKind::Baron | MonsterKind::Herald))
}

// Resolve a wave as a group, including units that stopped to attack while
// ghosted. Only steer once per tick; subsequent passes correct penetration.
fn space_minions(a: &Unit, b: &Unit, first: bool, tick: u32) -> (Point, Point) {
    let delta = a.pos - b.pos;
    let center = delta.len();
    let gap = a.path_radius + b.path_radius - center;
    let n = if center > 1e-6 {
        delta * (1. / center)
    } else {
        Point::new(1., 0.)
    };
    let mut shift = n * (gap + 1e-4);
    if first {
        let relative = (a.pos - a.previous) - (b.pos - b.previous);
        let closing = -relative.dot(n);
        if closing > 0. {
            let along = relative.dot(n.perp());
            let side = if along < -0.25 * closing { -1. } else { 1. };
            shift = shift + n.perp() * (side * closing.min(gap) * 0.65);
        }
    }
    let move_by = |u: &Unit, d: Point| {
        if u.root > tick || u.stunned > tick {
            return u.pos;
        }
        // Bound displacement when several bodies become solid at the same tick.
        let p = u.previous.towards(u.pos + d, u.moving_speed(tick) * DT);
        if rift().walkable(p, u.path_radius, u.team) {
            p
        } else {
            u.pos
        }
    };
    if !b.kind.minion() {
        // Don't shove an idle champion when an overlapping minion becomes solid.
        return (move_by(a, shift), b.pos);
    }
    let p = move_by(a, shift * 0.5);
    let q = move_by(b, (p - a.pos) - shift);
    let p = move_by(a, shift + (q - b.pos));
    (p, q)
}

// Resolve a click grazing one or more bodies to a nearby free edge. Project
// only the outer half of each combined radius: a click centered on a unit
// should stop at contact, not circle it. Never overwrite the original order.
fn free_edge(requested: Point, obstacles: impl Iterator<Item = (Point, f64)> + Clone) -> Point {
    let mut aim = requested;
    for _ in 0..MAX_PASSES {
        let mut changed = false;
        for (offset, radius) in obstacles.clone() {
            let normal = aim - offset;
            let d2 = normal.len2();
            if d2 < radius * radius {
                if d2 < 0.25 * radius * radius {
                    return requested;
                }
                aim = offset + normal.unit() * (radius + 0.05);
                changed = true;
            }
        }
        if !changed {
            return aim;
        }
    }
    requested
}

impl World {
    // Choose a shared tangent around the nearby wave before entering a
    // pocket between two bodies. Endpoints alone cannot detect a blocked ray.
    pub(crate) fn steer_wave(
        &mut self,
        id: EntityId,
        goal: Point,
        step: f64,
        incoming: Point,
        attack: Option<Approach>,
    ) -> Point {
        let hero = &self.s.units[id];
        let start = hero.pos;
        let direct = start.towards(goal, step);
        let tick = self.tick();
        if direct == start || hero.ghost > tick || hero.pass_through {
            return direct;
        }
        // Roughly half a second of walking. Keep the avoidance local and
        // never look past the current static path corner.
        let lookahead = (step * 16.).clamp(140., 240.);
        let ground = matches!(hero.order, Order::Move(p) | Order::AttackMove(p) if goal == p);
        // A short radial approach can require a longer sideways step.
        let probe_range = if attack.is_some() || ground {
            lookahead
        } else {
            start.distance(goal).min(lookahead)
        };
        self.grid.query(
            Bounds::disc(start, probe_range + hero.path_radius),
            &mut self.candidates,
        );
        self.candidates.retain(|&key| {
            self.s.units.get(key).is_some_and(|u| {
                (u.kind.minion()
                    || (attack.is_some()
                        && u.kind == Kind::Hero
                        && u.team == hero.team
                        && key != id))
                    && attack.is_none_or(|a| key != a.target)
                    && solid(u)
                    && u.ghost <= tick
                    && !u.pass_through
            })
        });
        if self.candidates.is_empty() {
            return direct;
        }

        let obstacles = || {
            self.candidates.iter().map(|&key| {
                let u = &self.s.units[key];
                let pos = if u.seat.is_some() { u.previous } else { u.pos };
                (pos - start, hero.path_radius + u.path_radius)
            })
        };
        let clearance = |dir: Point, length: f64| {
            let mut free = length;
            for (offset, r) in obstacles() {
                let along = offset.dot(dir);
                if along <= 0. || along >= free + r {
                    continue;
                }
                let cross = offset.dot(dir.perp());
                let chord = r * r - cross * cross;
                if chord > 1e-6 {
                    free = free.min((along - chord.sqrt()).max(0.));
                }
            }
            free
        };
        let requested = goal - start;
        let aim = if ground && requested.len2() <= lookahead * lookahead {
            let edge = free_edge(requested, obstacles());
            if edge != requested && rift().clear(start, start + edge, hero.path_radius, hero.team) {
                if edge.len2() < 1e-6 {
                    return start;
                }
                edge
            } else {
                requested
            }
        } else {
            requested
        };
        let forward = aim.unit();
        let horizon = aim.len().min(lookahead);
        let room = clearance(forward, horizon);
        if room >= horizon {
            return if aim == requested {
                direct
            } else {
                start.towards(start + aim, step)
            };
        }
        let stop = start + forward * (room - 1e-4).clamp(0., step);
        // A ground click has a specific endpoint. A chase only needs to
        // enter the attack circle, even when the radial waypoint is occupied.
        if attack.is_none() && obstacles().any(|(delta, r)| (aim - delta).len2() < r * r) {
            return stop;
        }
        let entry = |dir: Point| {
            let a = attack?;
            let from = start - a.center;
            // Aim just inside the circle to avoid a rounding miss at contact.
            contact(from, from + dir * probe_range, a.reach - 0.01).map(|s| s * probe_range)
        };
        if let Some(length) = entry(forward)
            && length <= room
        {
            return start + forward * step.min(length);
        }
        // Bias only the choice between detours. An unobstructed command
        // always takes effect immediately, including a complete reversal.
        let preferred = forward + incoming.unit() * 0.45;
        let mut best = None;
        let mut score = (false, f64::NEG_INFINITY);
        for (offset, r) in obstacles() {
            let distance = offset.len();
            if distance < 1e-7 || distance > probe_range + r {
                continue;
            }
            let axis = offset * (1. / distance);
            let sin = ((r + 0.5) / distance).min(1.);
            let along = axis * (1. - sin * sin).sqrt();
            for sign in [1., -1.] {
                let dir = along + axis.perp() * (sign * sin);
                let hit = entry(dir);
                let length = hit.unwrap_or(horizon);
                // A reachable firing point beats any detour. Otherwise keep
                // following a consistent tangent around the blocking pack.
                let progress = (
                    hit.is_some(),
                    hit.map_or_else(|| dir.dot(preferred), |d| -d),
                );
                if progress <= score || clearance(dir, length) < length {
                    continue;
                }
                // Allow a short tangent beside a lane wall. The static route
                // still owns the next corner and is rechecked each step.
                let probe = hit.unwrap_or_else(|| (distance + step).min(horizon));
                if !rift().clear(start, start + dir * probe, hero.path_radius, hero.team) {
                    continue;
                }
                best = Some(start + dir * step.min(length));
                score = progress;
            }
        }
        best.unwrap_or(stop)
    }

    pub(crate) fn separate(&mut self) {
        if self.s.battle.is_none() {
            return;
        }
        let tick = self.s.tick;
        let mut contacts = Vec::new();
        // Extend by the largest change of center or radius since the last index.
        let padding = self
            .s
            .units
            .iter()
            .filter(|(_, u)| solid(u))
            .map(|(_, u)| (u.path_radius - u.radius).max(0.) + u.pos.distance(u.previous))
            .fold(0., f64::max);
        for (id, u) in self.s.units.iter() {
            if !solid(u) || u.pos == u.previous && !u.kind.minion() {
                continue;
            }
            self.grid.query(
                Bounds::disc(u.pos, u.path_radius + padding + NEIGHBOR_MARGIN),
                &mut self.candidates,
            );
            for &other in &self.candidates {
                let Some(v) = self.s.units.get(other) else {
                    continue;
                };
                if other == id || !solid(v) {
                    continue;
                }
                // Only the wave solver needs stationary pairs. Keep its first
                // body a minion and give moving non-minions their normal slide.
                let wave = u.kind.minion() && (v.kind.minion() || v.pos == v.previous);
                let skip = if wave {
                    v.kind.minion() && v.serial < u.serial
                } else {
                    u.pos == u.previous || v.serial < u.serial && v.pos != v.previous
                };
                if skip {
                    continue;
                }
                if (u.ghost > tick || v.ghost > tick || u.pass_through || v.pass_through)
                    && !blocks_ghost(u)
                    && !blocks_ghost(v)
                {
                    continue;
                }
                let margin = if wave { NEIGHBOR_MARGIN } else { 0. };
                if (u.pos - v.pos).len2() < (u.path_radius + v.path_radius + margin).powi(2) {
                    contacts.push((u.serial, v.serial, id, other, wave))
                }
            }
        }
        contacts.sort_unstable();
        let nav = rift();
        for pass in 0..MAX_PASSES {
            let mut changed = false;
            for &(_, _, id, other, wave) in &contacts {
                let a = &self.s.units[id];
                let b = &self.s.units[other];
                let d = a.pos - b.pos;
                let radius = a.path_radius + b.path_radius;
                if d.len2() >= radius * radius {
                    continue;
                }
                if wave {
                    let (p, q) = space_minions(a, b, pass == 0, tick);
                    changed |= (a.pos - p).len2() + (b.pos - q).len2() > 1e-6;
                    self.s.units[id].pos = p;
                    self.s.units[other].pos = q;
                    continue;
                }
                if pass > 0 {
                    continue;
                }
                let speed = (a.pos - a.previous).len();
                let movable = b.pos != b.previous && !blocks_ghost(b);
                let normal = if d.len2() > 1e-8 {
                    d.unit()
                } else if a.serial < b.serial {
                    Point::new(1., 0.)
                } else {
                    Point::new(-1., 0.)
                };
                let tangent = normal.perp();
                let step = |u: &Unit, delta: Point| {
                    let mut p = u.pos + delta;
                    // Never accumulate multiple slide impulses into a jump.
                    if (a.kind == Kind::Hero && b.kind.minion())
                        || (b.kind == Kind::Hero && a.kind.minion())
                    {
                        let budget = (u.moving_speed(tick) * DT).max(u.pos.distance(u.previous));
                        p = u.previous.towards(p, budget);
                    }
                    if nav.walkable(p, u.path_radius, u.team) {
                        p
                    } else {
                        u.previous
                    }
                };
                let dist = radius - d.len() + 1e-4;
                if movable {
                    let aside = normal * (dist * 0.5)
                        + tangent * (0.45 * speed.min(b.pos.distance(b.previous)));
                    let (p, q) = (step(a, aside), step(b, aside * (-1.)));
                    self.s.units[id].pos = p;
                    self.s.units[other].pos = q;
                } else {
                    let remaining = (speed * speed - (dist * dist)).max(0.).sqrt();
                    let lateral = (a.pos - a.previous).dot(tangent);
                    let sign = if lateral.abs() < 1e-7 {
                        if a.serial < b.serial { 1. } else { -1. }
                    } else {
                        lateral.signum()
                    };
                    let slide = (speed - remaining).max(0.);
                    let p = step(a, normal * dist + tangent * (sign * slide));
                    self.s.units[id].pos = p;
                }
            }
            if !changed {
                break;
            }
        }
    }
}
