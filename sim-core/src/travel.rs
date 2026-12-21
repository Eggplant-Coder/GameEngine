//! Fountain movement effects. Only base-Rift matches use them. The variable
//! boundary is a lane projection because the supplied nav grid has no guard arcs.
use crate::{state::*, *};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub(crate) struct Travel {
    pub opening: bool,
    pub buff: bool,
    pub respawn: bool,
    pub depart: Option<u32>,
    pub fade: Option<u32>,
    pub open_until: u32,
    pub blocked: u32,
}
// Distance measured on the lane centre line, plus perpendicular distance.
fn project(lane: &[Point], p: Point, team: Team) -> (f64, f64) {
    let (mut length, mut pos, mut closest) = (0., 0., f64::INFINITY);
    for seg in lane.windows(2) {
        let d = seg[1] - seg[0];
        let len = d.len();
        if len == 0. {
            continue;
        }
        let k = ((p - seg[0]).dot(d) / (len * len)).clamp(0., 1.);
        let d2 = (p - (seg[0] + d * k)).len2();
        if d2 < closest {
            pos = length + k * len;
            closest = d2
        }
        length += len;
    }
    (
        if team == Team::Red { length - pos } else { pos },
        closest.sqrt(),
    )
}
impl World {
    fn beyond_guard(&self, u: &Unit, opening: bool) -> bool {
        let p = u.pos;
        let team = u.team;
        let rules = &self.rules.general.homeguard;
        if p.distance(rift().geo.spawns[team.side()]) <= rules.base_radius_estimate {
            return false;
        }
        let Some(b) = &self.s.battle else {
            return false;
        };
        let lanes = &rift().geo.paths;
        let Some((i, (progress, offset))) = lanes
            .iter()
            .enumerate()
            .map(|(k, path)| (k, project(path, p, team)))
            .min_by(|a, b| a.1.1.total_cmp(&b.1.1))
        else {
            return false;
        };
        if !opening && offset > rules.lane_width_estimate {
            return true;
        }
        let path = &lanes[i];
        let mut threshold = 0.;
        let mut destroyed = false;
        let mut last_up: f64 = 0.;
        let mut enemy_base = f64::INFINITY;
        for f in &b.forts {
            let v = &self.s.units[f.id];
            if v.lane != Some(i as u8) {
                continue;
            }
            if f.tier == 0 && !v.alive() {
                destroyed = true
            }
            if v.team == team {
                let at = project(path, v.pos, team).0;
                if f.tier == 0 {
                    threshold = at
                }
                if v.alive() {
                    last_up = last_up.max(at)
                }
            } else if f.tier == 2 {
                enemy_base = project(path, v.pos, team).0
            }
        }
        if opening {
            return progress >= threshold;
        }
        if !destroyed && self.s.tick < at(rules.upgrade) {
            return progress >= threshold - rules.outer_gap;
        }
        let front = b
            .march
            .iter()
            .map(|m| &self.s.units[m.id])
            .filter(|v| v.team == team && v.lane == Some(i as u8) && v.alive())
            .map(|v| project(path, v.pos, team).0)
            .fold(0., f64::max);
        let mid = project(path, Point::ZERO, team).0;
        let cap = if front > mid {
            enemy_base - rules.front_gap
        } else {
            last_up - rules.outer_gap
        };
        progress >= (front - rules.front_gap).min(cap).max(0.)
    }
    pub(crate) fn break_travel(&mut self, id: EntityId) {
        if let Some(i) = self.s.units.get(id).and_then(|v| v.seat) {
            let h = &mut self.s.heroes[i as usize];
            self.s.units[id].travel_speed = 0.;
            h.travel = Travel {
                blocked: self.s.tick + at(self.rules.general.homeguard.lock),
                ..Default::default()
            };
        }
    }
    pub(crate) fn travel_upkeep(&mut self) {
        if self.s.cfg.map != MapKind::Rift {
            return;
        }
        let t = self.s.tick;
        let d = &self.rules.general.homeguard;
        for i in 0..SEATS {
            let id = self.s.heroes[i].id;
            let u = &self.s.units[id];
            if !u.alive() {
                continue;
            }
            let home = u.pos.distance(rift().geo.spawns[u.team.side()]) <= d.spawn_radius_estimate;
            let mut tr = self.s.heroes[i].travel;
            let mut bonus = 0.;
            if home && tr.depart.is_none() && tr.opening && t < at(d.refresh) {
                tr.open_until = t + at(d.persist)
            }
            if !home && tr.depart.is_none() {
                tr.depart = Some(t)
            }
            if tr.opening {
                if t.is_multiple_of(3) && tr.fade.is_none() && self.beyond_guard(u, true) {
                    tr.fade = Some(t)
                }
                let factor = tr
                    .fade
                    .map_or(1., |f| 1. - (t - f) as f64 / at(d.fade) as f64);
                if t >= tr.open_until || factor <= 0. {
                    tr.opening = false
                } else {
                    bonus = d.opening * factor
                }
            }
            if !tr.opening && t >= tr.blocked {
                if home && t >= at(d.available) {
                    tr.buff = true;
                    tr.depart = None
                }
                if tr.buff {
                    if !home && t.is_multiple_of(6) && self.beyond_guard(u, false) {
                        tr.buff = false;
                        tr.blocked = t + at(d.lock)
                    } else {
                        let since = t - tr.depart.unwrap_or(t);
                        let start = if t >= at(d.upgrade) { d.late } else { d.early };
                        bonus = if tr.respawn && t < at(d.upgrade) {
                            d.reborn
                        } else {
                            d.end
                                + (start - d.end) * (1. - since as f64 / at(d.decay) as f64).max(0.)
                        };
                        if self.s.heroes[i].buffs.baron > t {
                            bonus += 0.5
                        }
                    }
                }
            }
            // Homeguard's departure timer is separate from the healing area.
            let restore = tr.buff && t.is_multiple_of(HZ / 2) && self.in_fountain(i);
            let h = &mut self.s.heroes[i];
            let u = &mut self.s.units[id];
            if restore {
                u.hp += (u.max_hp - u.hp) * d.regen;
                h.mana += (h.max_mana - h.mana) * d.regen;
            }
            u.travel_speed = bonus;
            h.travel = tr;
        }
    }
}
