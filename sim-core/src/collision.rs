//! Local avoidance complements static routing. The previous index provides
//! candidates; contacts are ordered by logical creation, never by pool rows.
use crate::{state::Unit, *};
fn solid(v: &Unit) -> bool {
    v.alive() && v.path_radius > 0. && !v.kind.structure() && v.kind != Kind::Ward
}
fn blocks_ghost(v: &Unit) -> bool {
    matches!(v.monster, Some(MonsterKind::Baron | MonsterKind::Herald))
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
            if !solid(u) || u.pos == u.previous {
                continue;
            }
            self.grid.query(
                Bounds::disc(u.pos, u.path_radius + padding),
                &mut self.candidates,
            );
            for &other in &self.candidates {
                let Some(v) = self.s.units.get(other) else {
                    continue;
                };
                if other == id || !solid(v) || v.serial < u.serial && v.pos != v.previous {
                    continue;
                }
                if (u.ghost > tick || v.ghost > tick || u.pass_through || v.pass_through)
                    && !blocks_ghost(u)
                    && !blocks_ghost(v)
                {
                    continue;
                }
                if (u.pos - v.pos).len2() < (u.path_radius + v.path_radius).powi(2) {
                    contacts.push((u.serial, v.serial, id, other))
                }
            }
        }
        contacts.sort_unstable();
        let nav = rift();
        for (_, _, id, other) in contacts {
            let a = &self.s.units[id];
            let b = &self.s.units[other];
            let d = a.pos - b.pos;
            let radius = a.path_radius + b.path_radius;
            if d.len2() >= radius * radius {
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
    }
}
