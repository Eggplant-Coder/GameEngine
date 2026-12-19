use crate::{
    combat::{AttackTag, DamageType, Impact},
    resolution::Applied,
    state::Unit,
    *,
};
impl World {
    /// Multiplicative damage bonus for the attacker and flat protection for
    /// the defender. Only minion-vs-minion damage uses these values.
    pub(crate) fn lane_adjustment(&self, source: &Unit, target: &Unit) -> (f64, f64) {
        let Some(b) = &self.s.battle else {
            return (1., 0.);
        };
        let r = &self.rules.lane;
        if self.s.tick < at(r.push_start)
            || !target.kind.minion()
            || !source.kind.minion()
            || source.team == target.team
        {
            return (1., 0.);
        }
        let mut totals = [0i32; 2];
        for (i, h) in self.s.heroes.iter().enumerate() {
            totals[i / 5] += h.level as i32
        }
        let advantage = totals[source.team.side()] - totals[target.team.side()];
        if advantage == 0 {
            return (1., 0.);
        }
        let diff = (f64::from(advantage.abs()) / 5.).min(r.push_cap);
        let winner = if advantage > 0 {
            source.team
        } else {
            target.team
        };
        let mut towers = 0i32;
        for f in &b.forts {
            let u = &self.s.units[f.id];
            if u.kind == Kind::Turret
                && u.lane == target.lane
                && target.lane.is_some()
                && !u.alive()
            {
                towers += if u.team == winner { -1 } else { 1 }
            }
        }
        let d = f64::from(towers.max(0));
        if advantage > 0 {
            (1. + r.push_damage * (1. + d) * diff, 0.)
        } else {
            (1., 1. + d * diff)
        }
    }
    pub(crate) fn super_field(&self, u: &Unit) -> f64 {
        if !u.kind.minion() || u.kind == Kind::Super || self.s.battle.is_none() {
            return 0.;
        }
        let r = self.rules.lane.assumptions.super_aura;
        if self.grid.any(Bounds::disc(u.pos, r), |i| {
            self.s.units.get(i).is_some_and(|v| {
                v.alive()
                    && v.team == u.team
                    && v.kind == Kind::Super
                    && (v.pos - u.pos).len2() <= r * r
            })
        }) {
            self.rules.lane.super_defense
        } else {
            0.
        }
    }
    pub(crate) fn objective_clocks(&mut self, hits: &mut Vec<Impact>) {
        let Some(b) = &self.s.battle else { return };
        let t = self.s.tick;
        let r = &self.rules.lane;
        for m in &b.march {
            let u = &mut self.s.units[m.id];
            if u.alive() {
                if let Some((source, due)) = u.grace
                    && due <= t
                {
                    let mut h = Impact::spell(source, m.id, u.max_hp, DamageType::True);
                    h.tag = AttackTag::Periodic;
                    hits.push(h);
                    u.grace = None
                }
                if u.kind == Kind::Super && t.is_multiple_of(HZ) {
                    // First-wave stats already represent upgrade number one.
                    let scaled = (m.upgrade + 1)
                        .min(r.super_hp5_last_upgrade)
                        .saturating_sub(r.super_hp5_flat_through);
                    let hp5 = r.super_hp5 + f64::from(scaled) * r.super_hp5_step;
                    u.hp = (u.hp + hp5 / 5.).min(u.max_hp)
                }
            }
        }
        if !t.is_multiple_of(at(r.fountain_period)) {
            return;
        }
        for f in &b.forts {
            if f.tier != 5 {
                continue;
            }
            let team = self.s.units[f.id].team;
            let p = rift().geo.spawns[team.side()];
            let target = self
                .s
                .units
                .iter()
                .filter_map(|(id, u)| {
                    if u.team != team.opp()
                        || !u.alive()
                        || u.kind.structure()
                        || u.kind == Kind::Ward
                        || u.untargetable > t
                    {
                        return None;
                    }
                    let d = u.pos.distance(p);
                    (d <= r.fountain_range + u.radius).then_some((d, u.serial, id))
                })
                .min_by(|a, b| a.partial_cmp(b).unwrap());
            if let Some((_, _, id)) = target {
                let mut h = Impact::spell(f.id, id, r.fountain_damage, DamageType::True);
                h.tag = AttackTag::Obelisk;
                hits.push(h);
            }
        }
    }
    pub(crate) fn lane_reactions(&mut self, h: &Impact, e: &Applied, procs: &mut Vec<Impact>) {
        if self.s.battle.is_none() || e.lethal {
            return;
        }
        let Some(a) = self.s.units.get(h.owner) else {
            return;
        };
        let t = self.s.tick;
        let v = &self.s.units[h.target];
        if e.deferred && v.alive() && v.grace.is_none() {
            self.s.units[h.target].grace = Some((h.owner, t + at(self.rules.lane.grace_duration)));
            return;
        }
        if v.kind != Kind::Turret
            || !v.alive()
            || h.tag != AttackTag::Basic && a.pet != Some(PetKind::Mercenary)
            || a.kind != Kind::Hero && a.pet != Some(PetKind::Mercenary)
        {
            return;
        }
        let Some(site) = v.site else { return };
        let f = &mut self.s.battle.as_mut().unwrap().forts[site as usize];
        if !f.crystal || f.unguarded_until <= t {
            return;
        }
        let l = &self.rules.lane;
        f.crystal = false;
        let elapsed = t.saturating_sub(f.crystal_at + at(l.growth_hold));
        f.crystal_at = t + at(l.growth_wait);
        let levels = self
            .s
            .heroes
            .iter()
            .enumerate()
            .filter(|(i, _)| Team::of(*i as u8) == a.team)
            .map(|(_, h)| h.level as f64)
            .sum::<f64>()
            / 5.;
        let k = (levels - 1.) / 17.;
        let low = l.growth_min[0] + k * (l.growth_min[1] - l.growth_min[0]);
        let high = l.growth_max[0] + k * (l.growth_max[1] - l.growth_max[0]);
        let bonus = low + (high - low) * (elapsed as f64 / at(l.growth_ramp) as f64).min(1.);
        procs.push(Self::proc(h, bonus * v.max_hp, DamageType::True))
    }
}
