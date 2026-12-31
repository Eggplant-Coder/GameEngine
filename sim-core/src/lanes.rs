//! Match objective state and deterministic lane schedule. All clocks are global ticks.
//! Locations come exclusively from the supplied Rift. Numerical data is in lane.json.
use crate::{forts::Structure, state::*, *};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Summary {
    pub alive_champions: usize,
    pub structures: usize,
    pub minions: usize,
    pub siege: usize,
    pub monsters: usize,
    pub wards: usize,
    pub summons: usize,
    pub shots: usize,
    pub zones: usize,
    pub waves: u32,
    pub lane_damage: [f64; 3],
    pub towers_fallen: [u32; 2],
    pub minion_kills: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Battle {
    pub forts: Vec<Structure>,
    pub jungle: crate::jungle::Jungle,
    pub march: Vec<March>,
    queue: VecDeque<Spawn>,
    pub waves: u32,
    pub next_wave_ms: u32,
    pub lane_damage: [f64; 3],
    pub towers_fallen: [u32; 2],
    pub minion_kills: u32,
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct MarchPlan {
    index: usize,
    target: Option<EntityId>,
    speed: f64,
    destination: Option<Point>,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) struct March {
    pub id: EntityId,
    lane: u8,
    born: u32,
    pub(crate) wave: u32,
    opening_approach: bool,
    wp: usize,
    pub(crate) upgrade: u32,
}
impl March {
    /// Nearest point on the remaining route, including both nexus approaches.
    /// Rejoin at the next forward waypoint. This is never an aggro boundary.
    fn rejoin(&self, team: Team, p: Point) -> usize {
        let geo = &rift().geo;
        let lane = self.lane as usize;
        let path = &geo.paths[lane];
        let waypoint = |j: usize| {
            path[if team == Team::Blue {
                j
            } else {
                path.len() - 1 - j
            }]
        };
        let mut a = if self.wp == 0 {
            geo.minion_spawns[team.side()][lane]
        } else {
            waypoint(self.wp - 1)
        };
        let mut best = (self.wp, f64::INFINITY);
        for j in self.wp..=path.len() {
            let b = if j == path.len() {
                geo.minion_spawns[team.opp().side()][lane]
            } else {
                waypoint(j)
            };
            let segment = b - a;
            let k = ((p - a).dot(segment) / segment.len2().max(f64::EPSILON)).clamp(0., 1.);
            let d2 = (p - (a + segment * k)).len2();
            if d2 < best.1 {
                best = (j, d2);
            }
            a = b;
        }
        best.0
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Spawn {
    tick: u32,
    kind: Kind,
    lane: u8,
    team: Team,
}
pub(crate) fn index(kind: Kind) -> usize {
    match kind {
        Kind::Melee => 0,
        Kind::Caster => 1,
        Kind::Siege => 2,
        Kind::Super => 3,
        _ => unreachable!(),
    }
}
impl Battle {
    pub fn valid(&self, units: &Pool<Unit>) -> bool {
        self.queue
            .iter()
            .all(|q| q.lane < 3 && q.kind.minion() && q.team != Team::Neutral)
            && self.march.iter().all(|m| {
                m.lane < 3
                    && m.wp <= rift().geo.paths[m.lane as usize].len()
                    && units
                        .get(m.id)
                        .is_some_and(|u| u.kind.minion() && u.lane == Some(m.lane))
            })
    }
}
impl State {
    pub fn rift(cfg: Config, rules: &Rules) -> Self {
        let mut s = Self::fixture(cfg, rules);
        let a = rift();
        for (i, h) in s.heroes.iter_mut().enumerate() {
            let u = &mut s.units[h.id];
            let k = (i % 5) as f64 - 2.;
            let spawn = a.geo.spawns[u.team.side()];
            let p = a.reachable(
                spawn + Point::new(1., 1.) * (k * 64.),
                u.path_radius,
                u.team,
            );
            if cfg.map == MapKind::Rift {
                u.travel_speed = rules.general.homeguard.opening;
                h.travel.opening = true;
                h.travel.open_until = at(rules.general.homeguard.persist);
            }
            h.home = p;
            u.pos = p;
            u.previous = p;
        }
        let forts = a
            .geo
            .forts
            .iter()
            .enumerate()
            .map(|(i, f)| {
                s.serial += 1;
                Structure::build(i, f, rules, s.serial, &mut s.units)
            })
            .collect();
        s.battle = Some(Battle {
            forts,
            jungle: crate::jungle::Jungle::new(rules, cfg.seed),
            march: Vec::with_capacity(128),
            queue: VecDeque::with_capacity(48),
            waves: 0,
            next_wave_ms: millis(rules.lane.first_wave),
            lane_damage: [0.; 3],
            towers_fallen: [0; 2],
            minion_kills: 0,
        });
        s
    }
    fn following_wave_ms(cfg: &crate::catalog::LaneRules, t: u32) -> u32 {
        let stage = cfg.wave_change.iter().filter(|&&n| t >= millis(n)).count();
        // The shorter interval applies if it places the *next* wave in
        // the new stage. The current wave retains its own composition.
        if let Some(&boundary) = cfg.wave_change.get(stage) {
            let candidate = t + millis(cfg.wave_intervals[stage + 1]);
            if candidate >= millis(boundary) {
                return candidate;
            }
        }
        t + millis(cfg.wave_intervals[stage])
    }
    fn schedule_wave(&mut self, r: &Rules) {
        let b = self.battle.as_mut().unwrap();
        let t = b.next_wave_ms;
        let cfg = &r.lane;
        b.waves += 1;
        let stage = cfg.wave_change.iter().filter(|n| t >= millis(**n)).count();
        b.next_wave_ms = Self::following_wave_ms(cfg, t);
        let after_two = Self::following_wave_ms(cfg, b.next_wave_ms);
        let siege = t >= millis(cfg.siege_every)
            || if stage == 0 {
                b.waves.is_multiple_of(3)
            } else {
                b.waves % 2 == 1
            };
        for team in [Team::Blue, Team::Red] {
            let mut open = [false; 3];
            for f in &b.forts {
                let u = &self.units[f.id];
                if u.team == team.opp()
                    && u.kind == Kind::Inhibitor
                    && !u.alive()
                    && f.respawn > ms(after_two)
                {
                    open[u.lane.unwrap() as usize] = true;
                }
            }
            for lane in 0..3 {
                let super_count = if open.iter().all(|v| *v) {
                    2
                } else {
                    usize::from(open[lane as usize])
                };
                let cannon = super_count == 0 && siege;
                let melee = 3 - usize::from(stage > 0 && cannon);
                let caster = 3 - usize::from(stage > 1);
                let wave = std::iter::repeat_n(Kind::Super, super_count)
                    .chain(std::iter::repeat_n(Kind::Melee, melee))
                    .chain(cannon.then_some(Kind::Siege))
                    .chain(std::iter::repeat_n(Kind::Caster, caster));
                for (j, kind) in wave.enumerate() {
                    b.queue.push_back(Spawn {
                        tick: ms(t + millis(j as f64 * cfg.wave_gap)),
                        kind,
                        lane,
                        team,
                    });
                }
            }
        }
        b.queue.make_contiguous().sort_by_key(|s| s.tick);
    }
    fn spawn_lane_unit(&mut self, spawn: Spawn, r: &Rules) {
        let Spawn {
            team,
            lane,
            kind,
            tick: born,
        } = spawn;
        let cfg = &r.lane;
        let b = self.battle.as_mut().unwrap();
        let d = &cfg.minions[index(kind)];
        let start = rift().geo.minion_spawns[team.side()][lane as usize];
        let pos = rift().reachable(start, d.path_radius, team);
        self.serial += 1;
        let mut u = Unit::blank(kind, team, pos, self.serial);
        u.radius = d.radius;
        u.path_radius = d.path_radius;
        u.lane = Some(lane);
        if b.waves == 1 {
            u.ghost = born + if lane == 1 { sec(18) } else { sec(28) }
        }
        let upgrade = elapsed_ms(born).saturating_sub(millis(cfg.first_wave)) / millis(cfg.upgrade);
        let k = upgrade as f64;
        let e = &cfg.assumptions;
        u.hp = d.hp;
        u.ad = d.ad;
        u.armor = d.armor;
        u.mr = d.mr;
        match kind {
            Kind::Melee => {
                u.hp = (d.hp + k * 35.).min(1550.);
                u.ad = (d.ad + (k - 4.).max(0.) * 3.).min(80.);
                u.armor = (0.085 * (k - 5.).max(0.) * (k - 4.) * 0.5).clamp(0., 20.);
                u.windup = e.melee_windup
            }
            Kind::Caster => {
                u.hp = (d.hp + k * 9.).min(600.);
                u.ad = (d.ad + k.min(4.) * 1.5 + (k - 4.).max(0.) * 4.).min(125.);
                u.missile = e.caster_missile;
                u.windup = e.caster_windup;
            }
            Kind::Siege => {
                u.hp = (d.hp + k * 85.).min(5850.);
                u.ad = (d.ad + k * 1.5).min(126.);
                u.missile = e.siege_missile;
                u.windup = e.siege_windup;
            }
            Kind::Super => {
                u.hp = (d.hp + k * 100.).min(7500.);
                u.ad = (d.ad + k * 5.).min(480.);
                u.windup = e.super_windup
            }
            _ => unreachable!(),
        }
        u.max_hp = u.hp;
        u.attack_speed = d.attack_speed;
        u.range = d.range;
        u.ms = cfg.speed;
        u.sight = r.general.minion_sight;
        let id = self.units.insert(u);
        b.march.push(March {
            id,
            lane,
            born,
            wave: b.waves,
            opening_approach: b.waves == 1,
            // First travel from the nexus pad to the first waypoint on our side.
            wp: 0,
            upgrade,
        });
    }
}
impl World {
    /// Trusted referee diagnostics only. Not included in seat observations.
    pub fn summary(&self) -> Summary {
        let mut s = Summary::default();
        for (_, v) in self.s.units.iter().filter(|(_, u)| u.alive()) {
            match v.kind {
                Kind::Hero => s.alive_champions += 1,
                Kind::Ward => s.wards += 1,
                Kind::Summon => s.summons += 1,
                Kind::Monster => s.monsters += 1,
                k if k.minion() => {
                    s.minions += 1;
                    s.siege += usize::from(k == Kind::Siege)
                }
                _ => s.structures += 1,
            }
        }
        s.shots = self.s.shots.len();
        s.zones = self.s.zones.len();
        if let Some(b) = &self.s.battle {
            s.waves = b.waves;
            s.lane_damage = b.lane_damage;
            s.towers_fallen = b.towers_fallen;
            s.minion_kills = b.minion_kills;
        }
        s
    }
    pub(crate) fn map_upkeep(&mut self) -> bool {
        let s = &mut self.s;
        let Some(b) = s.battle.as_mut() else {
            return false;
        };
        let t = s.tick;
        // Keep the shooter's generation alive while a missile is still in flight.
        let previous_count = b.march.len();
        b.march.retain(|m| {
            if s.units[m.id].alive() || s.shots.iter().any(|p| p.owner == m.id) {
                true
            } else {
                s.units.remove(m.id);
                false
            }
        });
        let mut changed = previous_count != b.march.len();
        if t == ms(b.next_wave_ms) {
            s.schedule_wave(&self.rules)
        }
        while let Some(spawn) = s
            .battle
            .as_mut()
            .unwrap()
            .queue
            .pop_front_if(|x| x.tick <= t)
        {
            s.spawn_lane_unit(spawn, &self.rules);
            changed = true;
        }
        let camps_changed = self.jungle_upkeep();
        let pet_changed = self.pet_upkeep();
        self.baron_aura();
        self.maintain_forts() || changed || camps_changed || pet_changed
    }
    /// Resolve simultaneous calls at each minion, not by the order in which
    /// the ledger processed the attackers. Turret retaliation is independent.
    pub(crate) fn alert_minions(&mut self, calls: &[(EntityId, EntityId)]) {
        let Some(b) = &self.s.battle else { return };
        let cfg = &self.rules.lane;
        for m in &b.march {
            let u = &self.s.units[m.id];
            if !u.alive() {
                continue;
            }
            if m.wave != 1
                && let Order::Attack(q) = u.order
                && self
                    .s
                    .units
                    .get(q)
                    .is_some_and(|v| v.kind == Kind::Turret && v.alive())
            {
                continue;
            }
            let mut best = None;
            for &(source, target) in calls {
                let ally = &self.s.units[target];
                if ally.team != u.team || (u.pos - ally.pos).len2() > cfg.help_range.powi(2) {
                    continue;
                }
                let hero = &self.s.units[source];
                let d2 = (u.pos - hero.pos).len2();
                let key = (d2, u.order != Order::Attack(source), hero.serial);
                if d2 <= cfg.aggro_range.powi(2) && best.is_none_or(|(prior, _)| key < prior) {
                    best = Some((key, source));
                }
            }
            if let Some((_, source)) = best {
                self.s.units[m.id].order = Order::Attack(source);
            }
        }
    }
    // Table in the PC Rift Minion page. Units without a distinct priority
    // (e.g. an exposed non-firing structure) retain proximity ordering.
    fn lane_priority(&self, observer: &Unit, candidate: &Unit) -> u8 {
        let ongoing = candidate.swing.map(|s| s.target).or({
            if let Order::Attack(target) = candidate.order
                && candidate.attacks_at > self.s.tick
            {
                Some(target)
            } else {
                None
            }
        });
        let victim = ongoing
            .and_then(|id| self.s.units.get(id))
            .filter(|q| q.team == observer.team && q.alive());
        let defended = victim.is_some_and(|q| {
            q.kind == Kind::Hero && q.pos.distance(observer.pos) <= self.rules.lane.help_range
        });
        let defending_wave = victim.is_some_and(|q| q.kind.minion());
        match candidate.kind {
            Kind::Hero if defended => 0,
            k if k.minion() && defended => 1,
            k if k.minion() && defending_wave => 2,
            Kind::Turret if defending_wave => 3,
            Kind::Hero => 5,
            _ => 4,
        }
    }
    pub(crate) fn march(&mut self) {
        let Some(b) = &self.s.battle else { return };
        let len = b.march.len();
        let mut orders = std::mem::take(&mut self.lane_orders);
        orders.clear();
        let t = self.s.tick;
        let cfg = &self.rules.lane;
        let speed = cfg.speed
            + cfg.speed_step * cfg.speed_at.iter().filter(|&&s| t >= at(s)).count() as f64;
        for i in 0..len {
            let m = self.s.battle.as_ref().unwrap().march[i];
            let id = m.id;
            let u = &self.s.units[id];
            if !u.alive() || u.stunned > t || u.swing.is_some() {
                continue;
            }
            let team = u.team;
            let pos = u.pos;
            let lane = m.lane;
            let age = t - m.born;
            let boosted = if lane != 1 && m.wave > 1 && age < sec(25) {
                (111. - 4.5 * (m.wave - 2) as f64 - 15. * (elapsed_ms(age) / 7000) as f64).max(0.)
            } else {
                0.
            };
            let range = self.rules.lane.aggro_range.max(u.range);
            let valid = |this: &Self, v: &Unit| {
                v.team == team.opp()
                    && v.alive()
                    && v.kind != Kind::Ward
                    && (pos - v.pos).len2() <= (range + v.radius + u.radius).powi(2)
                    && this.exposed(v)
                    && this.visible(team, v)
            };
            let mut pick = if let Order::Attack(v) = u.order
                && self.s.units.get(v).is_some_and(|v| valid(self, v))
            {
                Some(v)
            } else {
                None
            };
            let scan = if let Some(k) = pick {
                // Reconsider between swings. A chase can miss the ready edge
                // entirely. In that case use the existing basic attack cycle
                // for further checks, without expiring the target on a timer.
                t == u.attacks_at
                    || (t > u.attacks_at
                        && self.s.units[k].kind == Kind::Hero
                        && u.attack_speed > 0.
                        && (t - u.attacks_at.max(m.born))
                            .is_multiple_of(at(1. / u.attack_speed).max(at(u.windup)).max(1)))
            } else {
                matches!(u.order, Order::Attack(_)) || due(age, 100)
            };
            if scan {
                let current = pick.map(|v| &self.s.units[v]);
                let limit = current.map_or(u8::MAX, |q| self.lane_priority(u, q));
                let at_tower = m.wave != 1 && current.is_some_and(|q| q.kind == Kind::Turret);
                self.grid
                    .query(Bounds::disc(pos, range + u.radius), &mut self.candidates);
                let higher = self
                    .candidates
                    .iter()
                    .filter_map(|&k| {
                        let v = &self.s.units[k];
                        if !valid(self, v) || (at_tower && v.kind == Kind::Hero) {
                            return None;
                        }
                        // Opening ghosting governs collision only. Approximate "much closer"
                        // with melee reach, and never discard an existing call for help.
                        let distance2 = (v.pos - pos).len2();
                        if m.opening_approach
                            && pick.is_none()
                            && v.kind == Kind::Hero
                            && distance2
                                > (cfg.minions[index(Kind::Melee)].range + u.radius + v.radius)
                                    .powi(2)
                        {
                            return None;
                        }
                        let priority = self.lane_priority(u, v);
                        (priority < limit).then_some((priority, distance2, v.serial, k))
                    })
                    .min_by(|a, b| a.partial_cmp(b).unwrap())
                    .map(|v| v.3);
                pick = higher.or(pick);
            }
            orders.push(MarchPlan {
                index: i,
                target: pick,
                speed: speed + boosted,
                destination: None,
            });
        }
        for plan in &mut orders {
            let i = plan.index;
            let m = self.s.battle.as_ref().unwrap().march[i];
            let id = m.id;
            let lane = m.lane;
            let u = &mut self.s.units[id];
            let team = u.team;
            let pos = u.pos;
            u.ms = plan.speed;
            if let Some(target) = plan.target {
                if m.opening_approach {
                    self.s.battle.as_mut().unwrap().march[i].opening_approach = false;
                }
                self.s.units[id].order = Order::Attack(target);
                plan.destination = self.engage(id, target);
                continue;
            }
            let path = &rift().geo.paths[lane as usize];
            // A chase may cross several waypoints while marching is suspended.
            let mut j = if matches!(u.order, Order::Attack(_)) {
                m.rejoin(team, pos)
            } else {
                m.wp
            };
            while j < path.len() {
                let to = path[if team == Team::Blue {
                    j
                } else {
                    path.len() - 1 - j
                }];
                let u = &self.s.units[id];
                // A waypoint guides the wave along a lane, it isn't a slot
                // every body must occupy. Side lanes may have a hero standing
                // exactly on a bend. Pass it when the leading edge crosses it.
                let next = if j + 1 < path.len() {
                    path[if team == Team::Blue {
                        j + 1
                    } else {
                        path.len() - 2 - j
                    }]
                } else {
                    to
                };
                let d = pos.distance(to);
                let passed = d <= 550. && (pos - to).dot(next - to) > 0.;
                if d > u.path_radius * 4. + 40.
                    && !passed
                    && !(u.path.goal == to
                        && u.path.next >= u.path.points.len()
                        && u.path.retry > t)
                {
                    break;
                }
                j += 1;
            }
            self.s.battle.as_mut().unwrap().march[i].wp = j;
            let to = if j < path.len() {
                path[if team == Team::Blue {
                    j
                } else {
                    path.len() - 1 - j
                }]
            } else {
                // An inhibitor can respawn behind a wave while it fights. March to
                // the next vulnerable structure instead of waiting at a protected Nexus.
                let target = self
                    .s
                    .battle
                    .as_ref()
                    .unwrap()
                    .forts
                    .iter()
                    .map(|f| &self.s.units[f.id])
                    .filter(|v| {
                        v.team == team.opp()
                            && v.alive()
                            && (v.lane.is_none() || v.lane == Some(lane))
                            && self.exposed(v)
                    })
                    .min_by(|a, b| {
                        (a.pos - pos)
                            .len2()
                            .total_cmp(&(b.pos - pos).len2())
                            .then(a.serial.cmp(&b.serial))
                    });
                let Some(target) = target else { continue };
                let last = path[if team == Team::Blue {
                    path.len() - 1
                } else {
                    0
                }];
                target.pos.towards(last, target.radius + 95.)
            };
            self.s.units[id].order = Order::Move(to);
            plan.destination = Some(to);
        }
        for plan in &orders {
            if let Some(p) = plan.destination {
                let id = self.s.battle.as_ref().unwrap().march[plan.index].id;
                self.walk(id, p)
            }
        }
        orders.clear();
        self.lane_orders = orders;
    }
    pub(crate) fn minion_score(&mut self, id: EntityId, credit: Option<u8>) {
        let Some(battle) = self.s.battle.as_mut() else {
            return;
        };
        let Some(m) = battle.march.iter().find(|m| m.id == id) else {
            return;
        };
        battle.minion_kills += 1;
        let u = &self.s.units[id];
        let mut seats = 0u16;
        let r = &self.rules.lane;
        for (i, h) in self.s.heroes.iter().enumerate() {
            let a = &self.s.units[h.id];
            if a.team == u.team.opp()
                && (credit == Some(i as u8) || a.alive() && a.pos.distance(u.pos) <= r.xp_range)
            {
                seats |= 1 << i
            }
        }
        if seats == 0 {
            return;
        }
        let d = &r.minions[index(u.kind)];
        let n = seats.count_ones();
        let xp = d.xp * if n > 1 { r.shares / n as f64 } else { 1. };
        let gold = d.gold
            + if matches!(u.kind, Kind::Siege | Kind::Super) {
                m.upgrade as f64
            } else {
                0.
            };
        for i in 0..SEATS {
            if seats & (1 << i) == 0 {
                continue;
            }
            let last = credit == Some(i as u8);
            if last {
                self.s.heroes[i].cs += 1;
                self.emit(EventKind::LastHit, self.s.heroes[i].id, None, gold);
            }
            self.grant(i, if last { gold } else { 0. }, xp)
        }
    }
}
