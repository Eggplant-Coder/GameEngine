//! Immutable Rift geometry, in centered Web-LOL X/Y ground coordinates.
//! Only map data is shared. Search queues and path state are never global.
use crate::{HALF, Point, Team};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{cmp::Reverse, collections::BinaryHeap, sync::OnceLock};

const BIN: &[u8] = include_bytes!("../../client/assets/maps/rift-nav.bin");
const META: &[u8] = include_bytes!("../../client/assets/maps/rift-nav.json");
const GEO: &[u8] = include_bytes!("../../content/geometry.json");
const BRUSH: u16 = 1;
const WALL: u16 = 2;
const BUILDING: u16 = 4;
const TRANSPARENT: u16 = 64;
const BLUE_GATE: u16 = 1024;
const RED_GATE: u16 = 2048;
const VISION_GATE: u16 = 4096;
#[derive(Debug, Deserialize)]
pub struct Fort {
    pub role: String,
    pub team: Team,
    pub lane: Option<u8>,
    pub pos: Point,
}
#[derive(Debug, Deserialize)]
pub struct Member {
    pub kind: String,
    pub pos: Point,
}
#[derive(Debug, Deserialize)]
pub struct Camp {
    pub id: String,
    pub members: Vec<Member>,
}
#[derive(Debug, Deserialize)]
pub struct Geometry {
    pub version: String,
    pub spawns: [Point; 2],
    /// Nexus pads by team, then top / mid / bottom. Paths start at the inhibitors.
    pub minion_spawns: [[Point; 3]; 2],
    pub paths: [Vec<Point>; 3],
    pub forts: Vec<Fort>,
    pub camps: Vec<Camp>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Metadata {
    width: usize,
    height: usize,
    cell_size: f64,
    minimum: [f64; 3],
    height_width: usize,
    height_height: usize,
    height_spacing: [f64; 2],
    output: Output,
    sections: Sections,
}
#[derive(Deserialize)]
struct Output {
    bytes: usize,
    sha256: String,
}
#[derive(Deserialize)]
struct Sections {
    flags: [usize; 2],
    heights: [usize; 2],
}

pub struct Rift {
    pub geo: Geometry,
    meta: Metadata,
    flags: Vec<u16>,
    heights: Vec<f32>,
    brush_labels: Vec<u32>,
    gate_labels: Vec<u32>,
}
pub fn rift() -> &'static Rift {
    static RIFT: OnceLock<Rift> = OnceLock::new();
    RIFT.get_or_init(Rift::load)
}
fn labels(flags: &[u16], mask: u16, w: usize) -> Vec<u32> {
    let mut out = vec![0; flags.len()];
    let mut stack = Vec::new();
    for i in 0..flags.len() {
        if flags[i] & mask == 0 || out[i] != 0 {
            continue;
        }
        stack.push(i);
        while let Some(j) = stack.pop() {
            if out[j] != 0 {
                continue;
            }
            out[j] = 1 + i as u32;
            for n in [j.wrapping_sub(1), j + 1, j.wrapping_sub(w), j + w] {
                if n < flags.len()
                    && out[n] == 0
                    && (j % w).abs_diff(n % w) <= 1
                    && flags[n] & mask != 0
                {
                    stack.push(n)
                }
            }
        }
    }
    out
}
fn mask(team: Team) -> u16 {
    WALL | BUILDING
        | match team {
            Team::Blue => RED_GATE,
            Team::Red => BLUE_GATE,
            Team::Neutral => RED_GATE | BLUE_GATE,
        }
}
impl Rift {
    fn load() -> Self {
        let m: Metadata = serde_json::from_slice(META).expect("navigation metadata");
        assert_eq!(m.output.bytes, BIN.len());
        assert_eq!(format!("{:x}", Sha256::digest(BIN)), m.output.sha256);
        let [i, n] = m.sections.flags;
        let [j, k] = m.sections.heights;
        assert_eq!(m.width * m.height * 2, n);
        assert_eq!(m.height_width * m.height_height * 4, k);
        let flags: Vec<_> = BIN[i..i + n]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|x| u16::from_le_bytes(*x))
            .collect();
        let heights = BIN[j..j + k]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|x| f32::from_le_bytes(*x))
            .collect();
        Self {
            geo: serde_json::from_slice(GEO).expect("map coordinates"),
            heights,
            brush_labels: labels(&flags, BRUSH, m.width),
            gate_labels: labels(&flags, VISION_GATE, m.width),
            flags,
            meta: m,
        }
    }
    fn local(&self, p: Point) -> Point {
        Point::new(
            p.x + HALF - self.meta.minimum[0],
            HALF - p.y - self.meta.minimum[2],
        )
    }
    pub fn center(&self, i: usize) -> Point {
        let m = &self.meta;
        Point::new(
            (i % m.width) as f64 * m.cell_size + m.cell_size * 0.5 + m.minimum[0] - HALF,
            HALF - ((i / m.width) as f64 * m.cell_size + m.cell_size * 0.5 + m.minimum[2]),
        )
    }
    fn coord(&self, p: Point) -> (i32, i32) {
        (
            (p.x / self.meta.cell_size).floor() as i32,
            (p.y / self.meta.cell_size).floor() as i32,
        )
    }
    fn index(&self, x: i32, y: i32) -> Option<usize> {
        if x >= 0 && y >= 0 && (x as usize) < self.meta.width && (y as usize) < self.meta.height {
            Some(y as usize * self.meta.width + x as usize)
        } else {
            None
        }
    }
    pub fn cell(&self, p: Point) -> Option<usize> {
        let (x, y) = self.coord(self.local(p));
        self.index(x, y)
    }
    pub fn brush(&self, p: Point) -> bool {
        self.cell(p).is_some_and(|i| self.brush_labels[i] != 0)
    }
    pub fn height(&self, p: Point) -> f64 {
        let m = &self.meta;
        let q = self.local(p);
        let x = (q.x / m.height_spacing[0]).clamp(0., (m.height_width - 1) as f64);
        let y = (q.y / m.height_spacing[1]).clamp(0., (m.height_height - 1) as f64);
        let lerp = |a: f64, b: f64, x: f64| a + (b - a) * x;
        let row = |z: usize| {
            let at = |i: usize| self.heights[z * m.height_width + i.min(m.height_width - 1)] as f64;
            lerp(at(x as usize), at(x as usize + 1), x.fract())
        };
        lerp(
            row(y as usize),
            row((y as usize + 1).min(m.height_height - 1)),
            y.fract(),
        )
    }
    pub fn sight(&self, a: Point, b: Point) -> bool {
        #[cfg(test)]
        crate::sight::RAYS.with(|n| n.set(n.get() + 1));
        let a = self.local(a);
        let b = self.local(b);
        let d = b - a;
        let (mut x, mut y) = self.coord(a);
        let (ex, ey) = self.coord(b);
        let (Some(start), Some(end)) = (self.index(x, y), self.index(ex, ey)) else {
            return false;
        };
        let ok = |x, y| {
            self.index(x, y).is_some_and(|i| {
                let f = self.flags[i];
                (i == end || f & (WALL | TRANSPARENT) != WALL)
                    && (f & BRUSH == 0 || self.brush_labels[i] == self.brush_labels[start])
                    && (f & VISION_GATE == 0
                        || self.gate_labels[i] == self.gate_labels[start]
                        || self.gate_labels[i] == self.gate_labels[end])
            })
        };
        let size = self.meta.cell_size;
        let ray = |p: f64, delta: f64, c: i32| {
            if delta == 0. {
                return (0, f64::INFINITY, f64::INFINITY);
            }
            let s = if delta > 0. { 1 } else { -1 };
            let first = ((c + i32::from(s > 0)) as f64 * size - p) / delta;
            (s, first, size / delta.abs())
        };
        let (sx, mut tx, dx) = ray(a.x, d.x, x);
        let (sy, mut ty, dy) = ray(a.y, d.y, y);
        for _ in 0..self.meta.width + self.meta.height + 2 {
            if !ok(x, y) {
                return false;
            }
            if x == ex && y == ey {
                return true;
            }
            if (tx - ty).abs() < 1e-12 {
                if !ok(x + sx, y) || !ok(x, y + sy) {
                    return false;
                }
                x += sx;
                y += sy;
                tx += dx;
                ty += dy
            } else if tx < ty {
                x += sx;
                tx += dx
            } else {
                y += sy;
                ty += dy
            }
        }
        false
    }
    pub fn walkable(&self, p: Point, r: f64, team: Team) -> bool {
        if !p.valid() || !(0.0..=HALF).contains(&r) {
            return false;
        }
        let p = self.local(p);
        let s = self.meta.cell_size;
        let lo = self.coord(p - Point::new(r, r));
        let hi = self.coord(p + Point::new(r, r));
        for y in lo.1..=hi.1 {
            for x in lo.0..=hi.0 {
                let Some(i) = self.index(x, y) else {
                    return false;
                };
                if self.flags[i] & mask(team) == 0 {
                    continue;
                }
                if box_distance(p, Point::new(x as f64 * s, y as f64 * s), s) <= r * r {
                    return false;
                }
            }
        }
        true
    }
    pub fn clear(&self, a: Point, b: Point, r: f64, team: Team) -> bool {
        if !a.valid() || !b.valid() || !(0.0..=HALF).contains(&r) {
            return false;
        }
        let a = self.local(a);
        let b = self.local(b);
        let s = self.meta.cell_size;
        let lo = self.coord(Point::new(a.x.min(b.x) - r, a.y.min(b.y) - r));
        let hi = self.coord(Point::new(a.x.max(b.x) + r, a.y.max(b.y) + r));
        if self.index(lo.0, lo.1).is_none() || self.index(hi.0, hi.1).is_none() {
            return false;
        }
        for y in lo.1..=hi.1 {
            // Bound candidates by the portion of the segment in this expanded row.
            let mut left = lo.0;
            let mut right = hi.0;
            if (a.y - b.y).abs() > s {
                let x_at = |y: f64| a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y)).clamp(0., 1.);
                let x0 = x_at(y as f64 * s - r);
                let x1 = x_at((y + 1) as f64 * s + r);
                left = left.max(((x0.min(x1) - r) / s).floor() as i32);
                right = right.min(((x0.max(x1) + r) / s).floor() as i32);
            }
            let row = y as usize * self.meta.width;
            for x in left..=right {
                if self.flags[row + x as usize] & mask(team) != 0
                    && touches(a, b, Point::new(x as f64 * s, y as f64 * s), s, r)
                {
                    return false;
                }
            }
        }
        true
    }
    pub fn reachable(&self, p: Point, r: f64, team: Team) -> Point {
        if self.walkable(p, r, team) {
            return p;
        }
        self.closest(p, r, team, false)
            .map_or(self.geo.spawns[0], |i| self.center(i))
    }
    fn closest(&self, p: Point, r: f64, team: Team, line: bool) -> Option<usize> {
        let (x, y) = self.coord(self.local(p));
        let x = x.clamp(0, self.meta.width as i32 - 1);
        let y = y.clamp(0, self.meta.height as i32 - 1);
        let mut best = None;
        for step in 0..=self.meta.width.max(self.meta.height) as i32 {
            for j in y - step..=y + step {
                for i in x - step..=x + step {
                    if (i - x).abs().max((j - y).abs()) != step {
                        continue;
                    }
                    let Some(cell) = self.index(i, j) else {
                        continue;
                    };
                    let q = self.center(cell);
                    let score = (q - p).len2();
                    if best.is_some_and(|(s, _)| score >= s) {
                        continue;
                    }
                    if self.walkable(q, r, team) && (!line || self.clear(p, q, r, team)) {
                        best = Some((score, cell))
                    }
                }
            }
            if best.is_some_and(|(d, _)| d < ((step as f64 + 0.5) * self.meta.cell_size).powi(2)) {
                break;
            }
            if line && step >= 4 {
                break;
            }
        }
        best.map(|v| v.1)
    }
    pub fn path(&self, start: Point, end: Point, r: f64, team: Team) -> Vec<Point> {
        if !start.valid() || !end.valid() || !(0.0..=200.).contains(&r) {
            return vec![];
        }
        let start = self.reachable(start, r, team);
        let end = self.reachable(end, r, team);
        if self.clear(start, end, r, team) {
            return vec![end];
        }
        let (Some(begin), Some(goal)) = (
            self.closest(start, r, team, true),
            self.closest(end, r, team, true),
        ) else {
            return vec![];
        };
        let w = self.meta.width;
        let score = |a: usize| {
            let dx = (goal % w).abs_diff(a % w) as u32;
            let dy = (goal / w).abs_diff(a / w) as u32;
            1000 * dx.max(dy) + 414 * dx.min(dy)
        };
        let mut heap = BinaryHeap::new();
        let mut cost = vec![u32::MAX; self.flags.len()];
        let mut parent = vec![0u32; self.flags.len()];
        cost[begin] = 0;
        heap.push(Reverse((score(begin), 0, begin)));
        while let Some(Reverse((_, total, i))) = heap.pop() {
            if total != cost[i] {
                continue;
            }
            if i == goal {
                let mut raw = vec![end];
                let mut node = i;
                while node != begin {
                    raw.push(self.center(node));
                    node = parent[node] as usize
                }
                raw.push(self.center(begin));
                raw.reverse();
                let mut result = Vec::new();
                let mut anchor = start;
                let mut j = 0;
                while j < raw.len() {
                    let mut k = j;
                    while k + 1 < raw.len() && self.clear(anchor, raw[k + 1], r, team) {
                        k += 1
                    }
                    anchor = raw[k];
                    result.push(anchor);
                    j = k + 1;
                }
                return result;
            }
            let here = self.center(i);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let Some(j) = self.index((i % w) as i32 + dx, (i / w) as i32 + dy) else {
                        continue;
                    };
                    let new = total + if dx == 0 || dy == 0 { 1000 } else { 1414 };
                    if new >= cost[j]
                        || self.flags[j] & mask(team) != 0
                        || !self.clear(here, self.center(j), r, team)
                    {
                        continue;
                    }
                    cost[j] = new;
                    parent[j] = i as u32;
                    heap.push(Reverse((new + score(j), new, j)))
                }
            }
        }
        vec![]
    }
}
fn box_distance(p: Point, lo: Point, s: f64) -> f64 {
    let q = Point::new(p.x.clamp(lo.x, lo.x + s), p.y.clamp(lo.y, lo.y + s));
    (p - q).len2()
}
fn touches(a: Point, b: Point, lo: Point, s: f64, r: f64) -> bool {
    let d = b - a;
    let r2 = r * r;
    if box_distance(a, lo, s) <= r2 || box_distance(b, lo, s) <= r2 {
        return true;
    }
    let mut t0: f64 = 0.;
    let mut t1: f64 = 1.;
    for (p, delta, min) in [(a.x, d.x, lo.x), (a.y, d.y, lo.y)] {
        if delta == 0. {
            if p < min || p > min + s {
                t0 = 2.
            }
            continue;
        }
        let t = (min - p) / delta;
        let u = (min + s - p) / delta;
        t0 = t0.max(t.min(u));
        t1 = t1.min(t.max(u));
    }
    if t0 <= t1 {
        return true;
    }
    let n = d.len2();
    if n == 0. {
        return false;
    }
    for x in [lo.x, lo.x + s] {
        for y in [lo.y, lo.y + s] {
            let rel = Point::new(x, y) - a;
            let t = (rel.dot(d) / n).clamp(0., 1.);
            if (rel - d * t).len2() <= r2 {
                return true;
            }
        }
    }
    false
}
