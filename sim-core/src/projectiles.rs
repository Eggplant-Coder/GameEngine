use crate::{
    EntityId, Point, Team,
    state::{Payload, Shot},
};
use serde::{Deserialize, Serialize};

/// Stable compaction: each projectile has one row number across every column.
/// Row numbers are transient. Outcomes use attack/cast identity, never a row.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Projectiles {
    owners: Vec<EntityId>,
    teams: Vec<Team>,
    x: Vec<f64>,
    y: Vec<f64>,
    dx: Vec<f64>,
    dy: Vec<f64>,
    speed: Vec<f64>,
    radius: Vec<f64>,
    damage: Vec<f64>,
    left: Vec<f64>,
    kinds: Vec<Payload>,
}
impl Projectiles {
    pub fn capacity(&self) -> usize {
        self.x.capacity()
    }
    pub fn len(&self) -> usize {
        self.x.len()
    }
    pub fn valid(&self) -> bool {
        [
            self.owners.len(),
            self.teams.len(),
            self.y.len(),
            self.dx.len(),
            self.dy.len(),
            self.speed.len(),
            self.radius.len(),
            self.damage.len(),
            self.left.len(),
            self.kinds.len(),
        ]
        .into_iter()
        .all(|v| v == self.len())
            && self.iter().all(|v| {
                (v.pos.x + v.pos.y + v.dir.x + v.dir.y + v.speed + v.radius + v.left + v.damage)
                    .is_finite()
                    && v.speed > 0.
            })
    }
    pub fn push(&mut self, p: Shot) {
        self.owners.push(p.owner);
        self.teams.push(p.team);
        self.x.push(p.pos.x);
        self.y.push(p.pos.y);
        self.dx.push(p.dir.x);
        self.dy.push(p.dir.y);
        self.speed.push(p.speed);
        self.radius.push(p.radius);
        self.damage.push(p.damage);
        self.left.push(p.left);
        self.kinds.push(p.kind);
    }
    fn at(&self, i: usize) -> Shot {
        Shot {
            owner: self.owners[i],
            team: self.teams[i],
            pos: Point::new(self.x[i], self.y[i]),
            dir: Point::new(self.dx[i], self.dy[i]),
            speed: self.speed[i],
            radius: self.radius[i],
            damage: self.damage[i],
            left: self.left[i],
            kind: self.kinds[i],
        }
    }
    pub fn iter(&self) -> impl Iterator<Item = Shot> + '_ {
        (0..self.len()).map(|i| self.at(i))
    }
    pub fn retain_mut(&mut self, mut update: impl FnMut(&mut Shot) -> bool) {
        let mut row = 0;
        for i in 0..self.len() {
            let mut p = self.at(i);
            if update(&mut p) {
                self.owners[row] = p.owner;
                self.teams[row] = p.team;
                self.x[row] = p.pos.x;
                self.y[row] = p.pos.y;
                self.dx[row] = p.dir.x;
                self.dy[row] = p.dir.y;
                self.speed[row] = p.speed;
                self.radius[row] = p.radius;
                self.damage[row] = p.damage;
                self.left[row] = p.left;
                self.kinds[row] = p.kind;
                row += 1;
            }
        }
        self.owners.truncate(row);
        self.teams.truncate(row);
        self.x.truncate(row);
        self.y.truncate(row);
        self.dx.truncate(row);
        self.dy.truncate(row);
        self.speed.truncate(row);
        self.radius.truncate(row);
        self.damage.truncate(row);
        self.left.truncate(row);
        self.kinds.truncate(row);
    }
}
