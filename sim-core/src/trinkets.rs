//! Summoners and ward charges are independent of champion abilities.
use crate::{
    combat::{DamageType, Impact},
    state::*,
    *,
};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(crate) struct Buffs {
    pub blue: u32,
    pub red: u32,
    pub baron: u32,
    pub baron_level: usize,
    pub elder: u32,
    pub soul: Option<MonsterKind>,
    pub last_damage: u32,
    pub wind: u32,
    pub tide: u32,
    pub tide_factor: f64,
    pub soul_ready: u32,
    pub flash_ready: u32,
    pub heal_ready: u32,
    pub healed: u32,
    pub smite_ready: u32,
    pub smite_next_ms: u32,
    pub smites: u8,
    pub ward_ready: u32,
    pub ward_next_ms: u32,
    pub wards: u8,
    pub combat_until: u32,
    pub jungle_cs: f64,
    pub eye: u32,
    pub eye_lock: u32,
    pub mite_ready: u32,
}
impl Buffs {
    pub fn new(r: &Rules) -> Self {
        Self {
            wards: r.jungle.assumptions.starting_wards,
            ward_next_ms: millis(r.jungle.ward_recharge[0]),
            smites: 1,
            smite_next_ms: millis(r.jungle.smite_recharge),
            ..Self::default()
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Ward {
    pub id: EntityId,
    pub owner: EntityId,
    pub expires: u32,
}
impl World {
    pub(crate) fn average_level(&self) -> f64 {
        self.s.heroes.iter().map(|h| h.level as f64).sum::<f64>() / SEATS as f64
    }
    pub(crate) fn summoner(&mut self, i: usize, cmd: CommandKind) -> Result<(), Reject> {
        let h = &self.s.heroes[i];
        let t = self.s.tick;
        let id = h.id;
        let u = &self.s.units[id];
        let pos = u.pos;
        let team = u.team;
        let r = &self.rules.jungle;
        let b = &h.buffs;
        let (event, target) = match cmd {
            CommandKind::Flash(p) => {
                if u.root > t {
                    return Err(Reject::Disabled);
                }
                if b.flash_ready > t {
                    return Err(Reject::Cooldown);
                }
                let mut q = pos.towards(p, r.flash_range);
                if self.s.battle.is_some() {
                    q = rift().reachable(q, u.path_radius, team);
                    if q.distance(pos) > r.flash_range + 1e-7 {
                        // Find a valid landing on the near side of thick, unpassable terrain.
                        q = pos.towards(p, r.flash_range);
                        while !rift().walkable(q, u.path_radius, team) && q != pos {
                            q = q.towards(pos, 10.)
                        }
                    }
                }
                if q == pos {
                    return Err(Reject::InvalidPoint);
                }
                let u = &mut self.s.units[id];
                u.path = Default::default();
                u.pos = q;
                u.previous = q;
                self.s.heroes[i].buffs.flash_ready =
                    t + at(r.flash_cd * 100. / (100. + h.gear.summoner_haste));
                self.rebuild_index();
                (EventKind::Flash, None)
            }
            CommandKind::Heal(p) => {
                if crate::seat_role(i) == crate::Role::Jungle {
                    return Err(Reject::Unavailable);
                }
                if b.heal_ready > t {
                    return Err(Reject::Cooldown);
                }
                let ally = self
                    .s
                    .heroes
                    .iter()
                    .enumerate()
                    .filter_map(|(k, h)| {
                        let a = &self.s.units[h.id];
                        (k != i
                            && a.alive()
                            && a.team == team
                            && a.pos.distance(pos) <= r.heal_range)
                            .then_some((p.distance(a.pos), k))
                    })
                    .min_by(|a, b| a.partial_cmp(b).unwrap())
                    .map(|v| v.1);
                let amount = 80. + 14. * (h.level - 1) as f64;
                self.s.heroes[i].buffs.heal_ready =
                    t + at(r.heal_cd * 100. / (100. + h.gear.summoner_haste));
                for who in std::iter::once(i).chain(ally) {
                    let h = &mut self.s.heroes[who];
                    let u = &mut self.s.units[h.id];
                    u.hp = (u.hp
                        + u.healing(t) * amount * if h.buffs.healed > t { 0.5 } else { 1. })
                    .min(u.max_hp);
                    h.buffs.healed = t + sec(35);
                    self.s
                        .effects
                        .apply(h.id, u, id, t, Status::Haste, t + sec(1), 0.3)
                }
                (EventKind::Heal, ally.map(|k| self.s.heroes[k].id))
            }
            CommandKind::Ward(p) => {
                if b.eye != 0 {
                    return self.call_herald(i, p);
                }
                let k = (self.average_level() - 1.) / 17.;
                let Some(battle) = &mut self.s.battle else {
                    return Err(Reject::Unavailable);
                };
                if b.ward_ready > t || b.wards == 0 {
                    return Err(Reject::Cooldown);
                }
                if p.distance(pos) > r.ward_range {
                    return Err(Reject::OutOfRange);
                }
                let q = rift().reachable(p, 1., team);
                if pos.distance(q) > r.ward_range {
                    return Err(Reject::InvalidPoint);
                }
                let b = &mut self.s.heroes[i].buffs;
                b.wards -= 1;
                b.ward_ready = t + at(r.ward_lockout);
                if b.ward_next_ms == 0 {
                    b.ward_next_ms = elapsed_ms(t)
                        + millis(r.ward_recharge[0] + k * (r.ward_recharge[1] - r.ward_recharge[0]))
                }
                let wards = &mut battle.jungle.wards;
                if wards
                    .iter()
                    .filter(|w| w.owner == id && w.expires != u32::MAX)
                    .count()
                    >= r.ward_limit
                    && let Some(index) = wards
                        .iter()
                        .position(|w| w.owner == id && w.expires != u32::MAX)
                {
                    let old = wards.remove(index);
                    self.s.units.remove(old.id);
                }
                self.s.serial += 1;
                let mut v = Unit::blank(Kind::Ward, team, q, self.s.serial);
                v.hp = r.ward_health;
                v.max_hp = v.hp;
                v.owner = Some(id);
                v.radius = 1.;
                v.sight = self.rules.lane.ward_sight;
                v.stealth_at = Some(t + at(r.assumptions.ward_visible));
                let ward = self.s.units.insert(v);
                wards.push(Ward {
                    id: ward,
                    owner: id,
                    expires: t + at(r.ward_time[0] + k * (r.ward_time[1] - r.ward_time[0])),
                });
                self.rebuild_index();
                (EventKind::Ward, Some(ward))
            }
            CommandKind::Smite(target) => {
                if crate::seat_role(i) != crate::Role::Jungle {
                    return Err(Reject::Unavailable);
                }
                if b.smite_ready > t || b.smites == 0 {
                    return Err(Reject::Cooldown);
                }
                let v = &self.s.units[target];
                if !(v.kind.minion()
                    || v.kind == Kind::Hero && h.gear.treats >= r.progress_rule().upgrade
                    || v.kind == Kind::Summon
                    || v.monster.is_some_and(|k| {
                        !matches!(
                            k,
                            MonsterKind::Chick | MonsterKind::Pup | MonsterKind::MiniKrug
                        )
                    }))
                    || v.team == team
                {
                    return Err(Reject::InvalidTarget);
                }
                if pos.distance(v.pos) > r.smite_range + u.radius + v.radius {
                    return Err(Reject::OutOfRange);
                }
                let Some(battle) = &mut self.s.battle else {
                    return Err(Reject::Unavailable);
                };
                battle.jungle.smites.push((id, target));
                let b = &mut self.s.heroes[i].buffs;
                b.smites -= 1;
                b.smite_ready = t + at(r.smite_cd);
                if b.smite_next_ms == 0 {
                    b.smite_next_ms = elapsed_ms(t) + millis(r.smite_recharge)
                }
                (EventKind::Smite, Some(target))
            }
            _ => return Err(Reject::InvalidCommand),
        };
        self.s.heroes[i].recall_until = 0;
        self.emit(event, id, target, 0.);
        Ok(())
    }
    pub(crate) fn release_smites(&mut self, hits: &mut Vec<Impact>) {
        let Some(b) = &mut self.s.battle else { return };
        if b.jungle.smites.is_empty() {
            return;
        }
        let progress = self.rules.jungle.progress_rule();
        let rule = self.rules.jungle.companion(Trigger::OnSmite);
        let BasicEffect::SmiteUpgrade(smite) = rule.basic_effects[0] else {
            unreachable!()
        };
        for (id, target) in b.jungle.smites.drain(..) {
            let treats = self.s.heroes[self.s.units[id].seat.unwrap() as usize]
                .gear
                .treats;
            let v = &mut self.s.units[target];
            let dmg = if matches!(v.kind, Kind::Hero | Kind::Summon) {
                if treats >= progress.upgrade && v.magic_until <= self.s.tick {
                    self.s.effects.slow(
                        target,
                        v,
                        id,
                        self.s.tick,
                        rule.modifier(StatChange::Slow, 1),
                        rule.duration(),
                        SlowCurve::Constant,
                    )
                }
                smite.champion_damage
            } else if treats >= progress.evolve {
                smite.evolved_damage
            } else if treats >= progress.upgrade {
                smite.upgraded_damage
            } else {
                self.rules.jungle.smite_damage
            };
            if treats >= progress.evolve && v.kind == Kind::Monster {
                let site = v.site;
                for (other, m) in self.s.units.iter() {
                    if other != target && m.kind == Kind::Monster && m.site == site && m.alive() {
                        let mut h = Impact::spell(id, other, dmg, DamageType::True);
                        h.tag = crate::combat::AttackTag::Summoner;
                        hits.push(h)
                    }
                }
            }
            let mut hit = Impact::spell(id, target, dmg, DamageType::True);
            hit.tag = crate::combat::AttackTag::Summoner;
            hits.push(hit)
        }
    }
    pub(crate) fn crest_effects(&mut self) {
        let t = self.s.tick;
        let k = (self.average_level() - 1.) / 17.;
        for seat in 0..SEATS {
            let r = &self.rules.jungle;
            let h = &mut self.s.heroes[seat];
            let b = &mut h.buffs;
            if b.ward_next_ms > 0 && b.ward_next_ms <= elapsed_ms(t) {
                b.wards = (b.wards + 1).min(r.ward_uses);
                b.ward_next_ms = if b.wards == r.ward_uses {
                    0
                } else {
                    b.ward_next_ms
                        + millis(r.ward_recharge[0] + k * (r.ward_recharge[1] - r.ward_recharge[0]))
                }
            }
            if b.smite_next_ms > 0 && b.smite_next_ms <= elapsed_ms(t) {
                b.smites = (b.smites + 1).min(2);
                b.smite_next_ms = if b.smites == 2 {
                    0
                } else {
                    b.smite_next_ms + millis(r.smite_recharge)
                }
            }
            let u = &mut self.s.units[h.id];
            if u.alive() && due(t, 500) {
                if b.blue > t && h.max_mana > 0. {
                    h.mana = (h.mana + h.max_mana * 0.005 + 2.5).min(h.max_mana)
                }
                if b.red > t && b.combat_until <= t {
                    u.hp = (u.hp + u.max_hp * r.red_regen[h.level as usize - 1]).min(u.max_hp)
                }
                if let Some(battle) = &self.s.battle {
                    let ocean = battle.jungle.drakes[u.team.side()][2];
                    u.hp += (u.max_hp - u.hp) * 0.002 * ocean as f64
                }
            }
            if t > 0 && b.baron == t {
                self.refresh_stats(seat)
            }
        }
    }
}
