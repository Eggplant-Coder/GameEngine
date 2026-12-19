//! Broad phase for moving units. Every swept AABB is inserted in all intersecting cells.
use crate::{EntityId, HALF, Point};
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Point,
    pub max: Point,
}
impl Bounds {
    pub fn sweep(a: Point, b: Point, r: f64) -> Self {
        Self {
            min: Point::new(a.x.min(b.x) - r, a.y.min(b.y) - r),
            max: Point::new(a.x.max(b.x) + r, a.y.max(b.y) + r),
        }
    }
    pub fn disc(c: Point, r: f64) -> Self {
        Self::sweep(c, c, r)
    }
    pub fn overlaps(&self, b: Self) -> bool {
        self.max.x >= b.min.x
            && self.max.y >= b.min.y
            && self.min.x <= b.max.x
            && self.min.y <= b.max.y
    }
}
/// Packed bounding-box columns. Duplicate cells hold only a u32 row index.
#[derive(Debug, Clone, Default)]
struct Columns {
    ids: Vec<EntityId>,
    x0: Vec<f64>,
    y0: Vec<f64>,
    x1: Vec<f64>,
    y1: Vec<f64>,
}
impl Columns {
    fn clear(&mut self) {
        self.ids.clear();
        self.x0.clear();
        self.y0.clear();
        self.x1.clear();
        self.y1.clear()
    }
    fn add(&mut self, id: EntityId, b: Bounds) -> u32 {
        let index = self.ids.len() as u32;
        self.ids.push(id);
        self.x0.push(b.min.x);
        self.y0.push(b.min.y);
        self.x1.push(b.max.x);
        self.y1.push(b.max.y);
        index
    }
    fn intersects(&self, i: usize, b: Bounds) -> bool {
        self.x1[i] >= b.min.x
            && self.y1[i] >= b.min.y
            && self.x0[i] <= b.max.x
            && self.y0[i] <= b.max.y
    }
}
#[derive(Debug, Clone)]
pub struct Grid {
    width: usize,
    inv: f64,
    columns: Columns,
    cells: Vec<Vec<u32>>,
    active: Vec<usize>,
    counters: std::cell::Cell<(u64, u64, u32)>,
}
impl Default for Grid {
    fn default() -> Self {
        Self::new(256)
    }
}
impl Grid {
    pub fn new(side: u16) -> Self {
        let side = side.clamp(32, 4096) as usize;
        let width = (2 * HALF as usize).div_ceil(side);
        Self {
            columns: Columns::default(),
            width,
            inv: 1. / side as f64,
            cells: vec![vec![]; width * width],
            active: vec![],
            counters: Default::default(),
        }
    }
    fn index(&self, v: f64) -> usize {
        (((v + HALF) * self.inv).floor() as usize).min(self.width - 1)
    }
    fn range(&self, b: Bounds) -> impl Iterator<Item = usize> + use<> {
        let width = self.width;
        let xs = self.index(b.min.x)..=self.index(b.max.x);
        let ys = self.index(b.min.y)..=self.index(b.max.y);
        ys.flat_map(move |y| xs.clone().map(move |x| y * width + x))
    }
    pub fn used(&self) -> usize {
        self.columns.ids.len()
    }
    pub fn clear(&mut self) {
        self.columns.clear();
        for i in self.active.drain(..) {
            self.cells[i].clear()
        }
    }
    pub fn insert(&mut self, id: EntityId, b: Bounds) {
        let row = self.columns.add(id, b);
        for i in self.range(b) {
            let bucket = &mut self.cells[i];
            if bucket.is_empty() {
                self.active.push(i)
            }
            bucket.push(row);
        }
    }
    pub fn query(&self, b: Bounds, out: &mut Vec<EntityId>) {
        out.clear();
        for i in self.range(b) {
            for &row in &self.cells[i] {
                let j = row as usize;
                if self.columns.intersects(j, b) {
                    out.push(self.columns.ids[j])
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        let (n, total, peak) = self.counters.get();
        self.counters
            .set((n + 1, total + out.len() as u64, peak.max(out.len() as u32)))
    }
    pub fn counters(&self) -> (u64, u64, u32) {
        self.counters.get()
    }
    pub fn any(&self, b: Bounds, mut check: impl FnMut(EntityId) -> bool) -> bool {
        self.range(b).any(|i| {
            self.cells[i].iter().any(|&row| {
                let j = row as usize;
                self.columns.intersects(j, b) && check(self.columns.ids[j])
            })
        })
    }
}
