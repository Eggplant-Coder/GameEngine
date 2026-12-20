//! Local avoidance complements static routing. The previous index provides
//! candidates; contacts are ordered by logical creation, never by pool rows.
use crate::{state::Unit, *};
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

impl World {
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
                    let p = u.pos + delta;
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
