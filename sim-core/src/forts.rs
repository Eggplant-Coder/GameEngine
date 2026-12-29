//! Structure lifecycle, targeting, rewards and base protection.
use crate::{resolution::Applied, state::*, *};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Structure {
    pub id: EntityId,
    pub tier: usize,
    pub respawn: u32,
    pub crystal: bool,
    pub crystal_at: u32,
    pub unguarded_until: u32,
    plates: u8,
    bulwark: [u32; 4],
    pub heat: u8,
    pub hot_until: u32,
    contributors: [Option<u32>; SEATS],
}
impl Structure {
    pub fn build(
        i: usize,
        f: &crate::navigation::Fort,
        r: &Rules,
        serial: u64,
        units: &mut Pool<Unit>,
    ) -> Self {
        let (tier, kind) = match f.role.as_str() {
            "outer-turret" => (0, Kind::Turret),
            "inner-turret" => (1, Kind::Turret),
            "inhibitor-turret" => (2, Kind::Turret),
            "inhibitor" => (3, Kind::Inhibitor),
            "nexus-turret" => (4, Kind::Turret),
            "nexus" => (5, Kind::Nexus),
            _ => unreachable!(),
        };
        let l = &r.lane;
        let d = &l.forts[tier];
        let mut u = Unit::blank(kind, f.team, f.pos, serial);
        u.site = Some(i as u8);
        u.lane = f.lane;
        u.hp = d.hp;
        u.max_hp = d.hp;
        u.ad = d.ad;
        u.armor = d.armor;
        u.mr = d.mr;
        u.radius = match kind {
            Kind::Inhibitor => l.assumptions.inhib_radius,
            Kind::Nexus => l.assumptions.nexus_radius,
            _ => {
                u.attack_speed = l.turret_as;
                u.missile = l.turret_missile;
                u.windup = l.assumptions.tower_windup;
                u.range = l.turret_range;
                l.turret_radius
            }
        };
        u.sight = l.turret_sight;
        Self {
            id: units.insert(u),
            tier,
            respawn: 0,
            crystal: false,
            crystal_at: at(l.growth_first),
            unguarded_until: 0,
            plates: 0,
            bulwark: [0; 4],
            heat: 0,
            hot_until: 0,
            contributors: [None; SEATS],
        }
    }
}
impl World {
    pub(crate) fn exposed(&self, u: &Unit) -> bool {
        if !u.kind.structure() {
            return true;
        }
        let (Some(b), Some(site)) = (&self.s.battle, u.site) else {
            return true;
        };
        let f = &b.forts[site as usize];
        let same_team = |v: &&Structure| self.s.units[v.id].team == u.team;
        match f.tier {
            0 => true,
            1..=3 => !b.forts.iter().filter(same_team).any(|v| {
                v.tier + 1 == f.tier
                    && self.s.units[v.id].lane == u.lane
                    && self.s.units[v.id].alive()
            }),
            4 | 5 => {
                let mut open = false;
                for v in b.forts.iter().filter(same_team) {
                    let live = self.s.units[v.id].alive();
                    if v.tier == 3 && !live {
                        open = true
                    }
                    if v.tier == 4 && f.tier == 5 && live {
                        return false;
                    }
                }
                open
            }
            _ => false,
        }
    }
    pub(crate) fn maintain_forts(&mut self) -> bool {
        let t = self.s.tick;
        let r = &self.rules.lane;
        let mut changed = false;
        for f in &mut self.s.battle.as_mut().unwrap().forts {
            let u = &mut self.s.units[f.id];
            let d = &r.forts[f.tier];
            if !u.alive() {
                if f.respawn == 0 || t < f.respawn {
                    continue;
                }
                f.respawn = 0;
                u.life += 1;
                u.revealed_until = [0; 2];
                u.tracked = false;
                u.hp = u.max_hp * if f.tier == 4 { 0.4 } else { 1. };
                u.swing = None;
                u.order = Order::Idle;
                u.attacks_at = t;
                changed = true;
            }
            if !due(t, 1000) {
                continue;
            }
            if d.regen > 0. && u.hp < u.max_hp {
                let (a, b) = match f.tier {
                    2 => (0.30, 0.75),
                    4 => (0.4, 0.70),
                    _ => (1., 1.),
                };
                let cap = if u.hp <= a * u.max_hp {
                    a
                } else if u.hp <= b * u.max_hp {
                    b
                } else {
                    1.
                };
                u.hp = (u.hp + d.regen).min(cap * u.max_hp);
            }
            if u.kind != Kind::Turret {
                continue;
            }
            let sec = elapsed_ms(t) / 1000;
            let n = (sec / 60).saturating_sub(10).min(4) as f64;
            let decay = if f.tier == 0 { n } else { 0. };
            u.armor = d.armor - decay * 10.;
            u.mr = d.mr - decay * 15.;
            u.ad = if f.tier == 0 {
                d.ad + 12. * ((sec + 30) / 60).min(14) as f64
            } else {
                d.ad + 16. * (sec / 60).saturating_sub(2).min(15) as f64
            };
            let stacks = f.bulwark.iter().filter(|&&until| until > t).count();
            if stacks > 0 {
                let (pos, team) = (u.pos, u.team);
                let count = self
                    .s
                    .heroes
                    .iter()
                    .filter(|h| {
                        let h = &self.s.units[h.id];
                        h.team != team && h.alive() && h.pos.distance(pos) <= 850.
                    })
                    .count();
                let buff = (30. + 5. * count.saturating_sub(1) as f64) * stacks as f64;
                let u = &mut self.s.units[f.id];
                u.armor += buff;
                u.mr += buff;
            }
        }
        changed
    }
    pub(crate) fn turrets(&mut self) {
        let Some(b) = &self.s.battle else { return };
        let len = b.forts.len();
        let t = self.s.tick;
        let r = &self.rules.lane;
        let radius = r.assumptions.reinforced_radius;
        let delay = at(r.reinforced_delay);
        for i in 0..len {
            let id = self.s.battle.as_ref().unwrap().forts[i].id;
            let u = &self.s.units[id];
            if u.kind != Kind::Turret || !u.alive() {
                continue;
            }
            let p = u.pos;
            let team = u.team;
            let range = u.range + u.radius;
            let valid = |this: &Self, v: &Unit| {
                v.alive()
                    && v.team == team.opp()
                    && !v.kind.structure()
                    && v.kind != Kind::Ward
                    && (p - v.pos).len2() <= (range + v.radius).powi(2)
                    && this.visible(team, v)
            };
            let mut pick = if let Order::Attack(target) = u.order
                && self.s.units.get(target).is_some_and(|v| valid(self, v))
            {
                Some(target)
            } else {
                None
            };
            let mut near = false;
            self.grid
                .query(Bounds::disc(p, range.max(radius)), &mut self.candidates);
            let mut best = None;
            for &candidate in &self.candidates {
                let v = &self.s.units[candidate];
                if v.team != team.opp() || !v.alive() {
                    continue;
                }
                let d2 = (p - v.pos).len2();
                if (v.kind.minion() || v.pet == Some(PetKind::Mercenary)) && d2 <= radius * radius {
                    near = true
                }
                if pick.is_some() || !valid(self, v) {
                    continue;
                }
                let priority = match v.kind {
                    Kind::Summon => 0,
                    Kind::Siege | Kind::Super => 1,
                    Kind::Melee => 2,
                    Kind::Caster => 3,
                    Kind::Hero => 4,
                    _ => continue,
                };
                let key = (priority, d2, v.serial, candidate);
                if best.is_none_or(|old| key < old) {
                    best = Some(key)
                }
            }
            let primed = self.s.battle.as_ref().unwrap().forts[i].crystal_at <= t
                && u.lane.is_some()
                && !near
                && pick.is_none()
                && best.is_none()
                && self.exposed(u);
            let f = &mut self.s.battle.as_mut().unwrap().forts[i];
            if near {
                f.unguarded_until = t + delay
            }
            if primed {
                f.crystal = true;
            }
            if let Some((_, _, _, target)) = best {
                pick = Some(target)
            }
            let u = &mut self.s.units[id];
            u.order = pick.map_or(Order::Idle, Order::Attack);
            if u.swing.is_none()
                && let Some(target) = pick
            {
                self.pursue(id, target)
            }
        }
    }
    fn alert_guards(&mut self, source: EntityId, target: EntityId, call_for_help: bool) {
        let Some(b) = &self.s.battle else { return };
        let Some(a) = self.s.units.get(source) else {
            return;
        };
        let v = &self.s.units[target];
        if a.team != v.team.opp() || a.kind != Kind::Hero || v.kind != Kind::Hero || !a.alive() {
            return;
        }
        let team = v.team;
        let hit = v.pos;
        let attacker = a.pos;
        let radius = a.radius;
        let can_assist = call_for_help && self.visible(team, a);
        for (id, opening) in b
            .forts
            .iter()
            .map(|f| (f.id, false))
            .chain(b.march.iter().map(|m| (m.id, m.wave == 1)))
        {
            let u = &self.s.units[id];
            if u.team != team || !u.alive() {
                continue;
            }
            let active = if u.kind == Kind::Turret {
                if let Order::Attack(k) = u.order
                    && self
                        .s
                        .units
                        .get(k)
                        .is_some_and(|p| p.kind == Kind::Hero && p.alive())
                {
                    continue;
                }
                u.pos.distance(hit) <= self.rules.lane.assist_range
                    && u.pos.distance(attacker) <= u.range + u.radius + radius
            } else {
                if !can_assist
                    || !u.kind.minion()
                    || u.pos.distance(hit) > self.rules.lane.help_range
                {
                    continue;
                }
                if !opening
                    && let Order::Attack(q) = u.order
                    && self
                        .s
                        .units
                        .get(q)
                        .is_some_and(|v| v.kind == Kind::Turret && v.alive())
                {
                    continue;
                }
                u.pos.distance(attacker) <= self.rules.lane.aggro_range
            };
            if active {
                self.s.units[id].order = Order::Attack(source)
            }
        }
    }
    pub(crate) fn lane_event(&mut self, e: &Applied, credit: Option<u8>, call_for_help: bool) {
        let Some(b) = self.s.battle.as_mut() else {
            return;
        };
        let t = self.s.tick;
        let v = &self.s.units[e.target];
        if let Some(lane) = v.lane {
            b.lane_damage[lane as usize] += e.loss
        }
        if v.kind.minion() && e.lethal {
            self.minion_score(e.target, credit);
            return;
        }
        if v.kind == Kind::Hero {
            if let Some(u) = self.s.units.get(e.source)
                && u.kind == Kind::Turret
                && let Some(i) = u.site
            {
                let f = &mut b.forts[i as usize];
                f.heat = if f.hot_until > t {
                    (f.heat + 1).min(3)
                } else {
                    1
                };
                f.hot_until = t + sec(5);
            }
            self.alert_guards(e.source, e.target, call_for_help);
            return;
        }
        if !v.kind.structure() {
            return;
        }
        let Some(site) = v.site else { return };
        let f = &mut b.forts[site as usize];
        let r = &self.rules.lane;
        if let Some(seat) = credit {
            f.contributors[seat as usize] = Some(t)
        }
        let d = &r.forts[f.tier];
        let team = v.team.opp();
        let pos = v.pos;
        let mut local = 0.;
        let mut global = 0.;
        if f.tier <= 2 {
            while (f.plates as usize) < r.plate_fractions.len()
                && v.hp <= r.plate_fractions[f.plates as usize] * v.max_hp
            {
                if f.plates < 4 {
                    f.bulwark[f.plates as usize] = t + sec(20)
                }
                local += r.plate_gold;
                f.plates += 1;
            }
        }
        if e.lethal {
            if v.kind == Kind::Turret {
                if b.towers_fallen == [0, 0] {
                    local += r.first_tower
                }
                b.towers_fallen[v.team.side()] += 1;
            }
            if d.respawn > 0. {
                f.respawn = t + at(d.respawn)
            }
            global = d.global_gold;
            if v.kind == Kind::Nexus && self.s.winner.is_none() {
                self.s.winner = Some(team);
                for stream in &mut self.s.events {
                    stream.push(Event {
                        id: 0,
                        tick: t,
                        kind: EventKind::Victory,
                        source: None,
                        target: Some(e.target),
                        seq: None,
                        value: team.side() as f64,
                    });
                }
            }
        }
        if local == 0. && global == 0. {
            return;
        }
        let mut nearby = 0u16;
        for (i, h) in self.s.heroes.iter().enumerate() {
            let hero = &self.s.units[h.id];
            if hero.team == team
                && (hero.alive() && hero.pos.distance(pos) <= 1200.
                    || f.contributors[i].is_some_and(|x| t - x <= sec(10)))
            {
                nearby |= 1 << i
            }
        }
        let per = local / nearby.count_ones().max(1) as f64;
        for i in 0..SEATS {
            if Team::of(i as u8) == team {
                self.grant(
                    i,
                    global + if nearby & (1 << i) != 0 { per } else { 0. },
                    0.,
                )
            }
        }
    }
}
