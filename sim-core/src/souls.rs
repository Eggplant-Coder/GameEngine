//! Team objective stacks and timed soul effects. Source curves and explicit
//! radius estimates are versioned in objectives.json.
use crate::{
    combat::{DamageType, Impact},
    resolution::Applied,
    state::Hero,
    *,
};
fn power(c: &[f64; 4], h: &Hero) -> f64 {
    c[0] + c[1] * h.bonus_ad + c[2] * h.ap + c[3] * h.bonus_hp
}
impl World {
    pub(crate) fn soul_timers(&mut self) {
        let t = self.s.tick;
        let Some(b) = &self.s.battle else { return };
        let cfg = &self.rules.objectives.souls;
        for (i, h) in self.s.heroes.iter_mut().enumerate() {
            let u = &mut self.s.units[h.id];
            if !u.alive() {
                continue;
            }
            let clouds = b.jungle.drakes[i / 5][3] as f64;
            u.passive_speed = if t >= h.buffs.combat_until {
                cfg.cloud_stack * clouds
            } else {
                0.
            };
            match h.buffs.soul {
                Some(MonsterKind::Cloud) => {
                    u.passive_speed += cfg.cloud[usize::from(t < h.buffs.wind)]
                }
                Some(MonsterKind::Ocean) if h.buffs.tide > t => {
                    let period = at(cfg.ocean_duration) as f64;
                    u.hp =
                        (u.hp + power(&cfg.ocean, h) * h.buffs.tide_factor / period).min(u.max_hp);
                    h.mana = (h.mana
                        + (cfg.ocean_mp[0] + h.max_mana * cfg.ocean_mp[1]) * h.buffs.tide_factor
                            / period)
                        .min(h.max_mana)
                }
                Some(MonsterKind::Mountain)
                    if t >= h.buffs.last_damage + at(cfg.mountain_delay) =>
                {
                    u.stone = power(&cfg.mountain, h)
                }
                _ => {}
            }
        }
    }
    pub(crate) fn soul_proc(&mut self, h: &Impact, e: &Applied, out: &mut Vec<Impact>) {
        if e.loss <= 0. {
            return;
        }
        let t = self.s.tick;
        let Some(actor) = self.s.units.get(h.owner) else {
            return;
        };
        let Some(i) = actor.seat else { return };
        let hero = &mut self.s.heroes[i as usize];
        let v = &self.s.units[h.target];
        if v.team == actor.team
            || v.kind.structure()
            || v.kind == Kind::Ward
            || hero.buffs.soul_ready > t
        {
            return;
        }
        let cfg = &self.rules.objectives.souls;
        let Some(soul) = hero.buffs.soul else { return };
        if soul == MonsterKind::Ocean {
            hero.buffs.tide = t + at(cfg.ocean_duration);
            hero.buffs.tide_factor = if v.kind == Kind::Hero {
                1.
            } else {
                cfg.ocean_pve
            };
            return;
        }
        let radius = match soul {
            MonsterKind::Infernal => self.rules.objectives.estimates.infernal_radius,
            MonsterKind::Hextech => self.rules.objectives.estimates.hex_radius,
            _ => return,
        };
        let center = v.pos;
        let team = actor.team;
        let fire = soul == MonsterKind::Infernal;
        hero.buffs.soul_ready = t + at(if fire { cfg.infernal_cd } else { cfg.hex_cd });
        let dmg = if fire {
            power(&cfg.infernal, hero)
        } else {
            cfg.hex_damage[0]
                + (cfg.hex_damage[1] - cfg.hex_damage[0]) * (hero.level - 1) as f64 / 17.
        };
        let kind = if !fire {
            DamageType::True
        } else if hero.ap * 0.6 > hero.bonus_ad {
            DamageType::Magic
        } else {
            DamageType::Physical
        };
        let slow = cfg.hex_slow[usize::from(actor.missile > 0.)]
            + cfg.hex_slow[2] * hero.bonus_ad
            + cfg.hex_slow[3] * hero.ap
            + cfg.hex_slow[4] * hero.bonus_hp;
        self.grid
            .query(Bounds::disc(center, radius), &mut self.candidates);
        let units = &self.s.units;
        self.candidates.retain(|&id| {
            let u = &units[id];
            u.alive()
                && u.team != team
                && u.kind != Kind::Ward
                && !u.kind.structure()
                && u.untargetable <= t
                && u.pos.distance(center) <= radius + u.radius
        });
        self.candidates.sort_by(|&a, &b| {
            let left = &units[a];
            let right = &units[b];
            (a != h.target)
                .cmp(&(b != h.target))
                .then_with(|| {
                    left.pos
                        .distance(center)
                        .total_cmp(&right.pos.distance(center))
                })
                .then(left.serial.cmp(&right.serial))
        });
        let limit = if fire {
            usize::MAX
        } else {
            cfg.hex_targets as usize + 1
        };
        for &id in self.candidates.iter().take(limit) {
            let mut p = Self::proc(h, dmg, kind);
            p.target = id;
            out.push(p);
            if !fire {
                let u = &mut self.s.units[id];
                let d = at(cfg.hex_duration);
                if u.magic_shield == 0. || u.magic_until <= t {
                    self.s.effects.slow(
                        id,
                        u,
                        h.owner,
                        t,
                        slow.min(0.99),
                        d,
                        SlowCurve::Fading { start: t },
                    )
                }
            }
        }
    }
}
