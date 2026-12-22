use crate::{
    combat::{AttackTag, DamageType, Impact},
    resolution::Applied,
    spellbook::*,
    state::CastState,
    *,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Runtime {
    pub empowered: Option<(Invocation, u32)>,
    pub lock: u32,
    pub stacks: u8,
    pub dash: Option<crate::mobility::Dash>,
    pub recasts: u8,
    pub recast_until: u32,
    pub recast_ready: u32,
    pub pending: Option<(Invocation, u32)>,
    pub guard: u32,
    pub expires: u32,
    pub charge: Option<(Invocation, u32)>,
    pub grab: Option<(Invocation, EntityId, u32, u32)>,
    pub execution: Option<(EntityId, u32)>,
    pub alpha: Option<crate::yi::Alpha>,
    pub echo: Option<(EntityId, u32, u32)>,
    pub wuju: u32,
    pub ultimate: u32,
    pub meditation: Option<(Invocation, u32)>,
}
impl World {
    pub(crate) fn custom_spell(
        &mut self,
        i: usize,
        c: CastState,
        inv: Invocation,
        hits: &mut Vec<Impact>,
    ) {
        let t = self.s.tick;
        if inv.key.champion == Champion::Vi {
            self.vi_spell(i, c, inv);
            return;
        }
        if inv.key.champion == Champion::Darius {
            self.darius_spell(i, c, inv, hits);
            return;
        }
        if inv.key.champion == Champion::MasterYi {
            self.yi_spell(i, c, inv);
            return;
        }
        if inv.key.champion == Champion::Morgana && c.slot == Slot::R {
            let v = |name| inv.stat(&self.rules, name);
            let until = t + at(v("duration"));
            let u = &mut self.s.units[inv.owner];
            self.s
                .effects
                .apply(inv.owner, u, inv.owner, t, Status::Haste, until, v("haste"));
            for h in &self.s.heroes {
                let b = &self.s.units[h.id];
                if b.alive()
                    && b.team != inv.team
                    && b.untargetable <= t
                    && inv.pos.distance(b.pos) <= v("radius")
                {
                    let link = Link {
                        spell: inv,
                        owner: inv.owner,
                        victim: h.id,
                        until,
                        life: b.life,
                    };
                    self.s.magic.links.push(link);
                    hits.push(inv.hit(&self.rules, h.id))
                }
            }
        }
        if inv.key.champion == Champion::Ahri {
            match c.slot {
                Slot::W => {
                    let r = &mut self.s.heroes[i].runtime;
                    r.pending = Some((inv, t + at(inv.stat(&self.rules, "delay"))));
                    r.expires = t + at(inv.stat(&self.rules, "orbit"));
                    let a = &mut self.s.units[inv.owner];
                    self.s.effects.decaying(
                        inv.owner,
                        a,
                        inv.owner,
                        t,
                        Status::Haste,
                        inv.stat(&self.rules, "haste"),
                        at(inv.stat(&self.rules, "duration")),
                    );
                }
                Slot::R => self.spirit_rush(i, inv),
                _ => {}
            }
        }
        if inv.key.champion == Champion::Leona && c.slot == Slot::W {
            let r = &mut self.s.heroes[i].runtime;
            r.guard = t + at(inv.stat(&self.rules, "duration"));
            r.pending = Some((inv, r.guard));
            self.refresh_stats(i);
        }
    }
    pub(crate) fn blink_bolt(&mut self, mut inv: Invocation) {
        let range = inv.stat(&self.rules, "range");
        let radius = inv.stat(&self.rules, "radius");
        let u = &mut self.s.units[inv.owner];
        let mut p = inv.pos.towards(inv.point, range);
        if self.s.battle.is_some() {
            p = rift().reachable(p, u.path_radius, u.team)
        }
        u.pos = p;
        u.previous = p;
        u.path = Default::default();
        inv.pos = p;
        self.rebuild_index();
        let target = self
            .s
            .units
            .iter()
            .filter_map(|(id, v)| {
                if !self.spell_candidate(v, inv.team, Applies::Enemies) {
                    return None;
                }
                let d = p.distance(v.pos);
                let marked = self.mark_index(inv.owner, id, MarkKind::Flux).is_some();
                (d <= radius).then_some((!marked, d, v.serial, id))
            })
            .min_by(|a, b| a.partial_cmp(b).unwrap());
        if let Some((_, _, _, id)) = target {
            self.launch(inv, Some(id), inv.power(&self.rules))
        }
    }
    pub(crate) fn skill_clocks(&mut self, hits: &mut Vec<Impact>) {
        let t = self.s.tick;
        self.blood_ticks(hits);
        let units = &mut self.s.units;
        self.s.effects.marks.retain(|&target, list| {
            list.retain(|m| {
                m.until > t
                    && units
                        .get(target)
                        .is_some_and(|u| u.alive() && u.life == m.life)
            });
            !list.is_empty()
        });
        self.s.magic.links.retain(|link| {
            let Some(source) = units.get(link.owner) else {
                return false;
            };
            if !source.alive() {
                return false;
            }
            let pos = source.pos;
            let Some(v) = units.get_mut(link.victim) else {
                return false;
            };
            let inv = link.spell;
            let d = |k| inv.stat(&self.rules, k);
            if !v.alive() || v.life != link.life || v.pos.distance(pos) > d("tether") {
                return false;
            }
            if t >= link.until {
                let mut h = inv.hit(&self.rules, link.victim);
                h.stun = at(d("stun"));
                hits.push(h);
                v.revealed_until[inv.team.side()] = t + h.stun;
                return false;
            }
            v.revealed_until[inv.team.side()] = t + 1;
            if v.magic_until <= t || v.magic_shield == 0. {
                self.s
                    .effects
                    .slow(link.victim, v, link.owner, t, d("slow"), 2, 0, false)
            }
            true
        });
    }
    pub(crate) fn mark_index(
        &self,
        owner: EntityId,
        target: EntityId,
        kind: MarkKind,
    ) -> Option<usize> {
        self.s.effects.marks_on(target).iter().position(|m| {
            m.target == target
                && m.owner == owner
                && m.kind == kind
                && m.until > self.s.tick
                && self.s.units.get(target).is_some_and(|u| u.life == m.life)
        })
    }
    fn mark(
        &mut self,
        owner: EntityId,
        target: EntityId,
        kind: MarkKind,
        duration: f64,
        amount: f64,
    ) {
        if !self.s.units[target].alive() {
            return;
        }
        let value = Mark {
            id: 0,
            start: self.s.tick,
            owner,
            target,
            kind,
            life: self.s.units[target].life,
            until: self.s.tick + at(duration),
            stacks: 1,
            amount,
            pulses: None,
        };
        let index = self.mark_index(owner, target, kind);
        self.s.effects.write_mark(value, index);
    }
    pub(crate) fn proc(h: &Impact, amount: f64, school: DamageType) -> Impact {
        let mut p = Impact::spell(h.owner, h.target, amount, school);
        p.at = h.at;
        p.tag = AttackTag::Proc;
        p
    }
    pub(crate) fn skill_contact(&mut self, e: &Applied, h: &Impact, bonus: &mut Vec<Impact>) {
        let Some(i) = self
            .s
            .units
            .get(h.owner)
            .and_then(|a| a.seat)
            .map(usize::from)
        else {
            return;
        };
        let t = self.s.tick;
        let team = Team::of(i as u8);
        let target = h.target;
        let v = &self.s.units[target];
        if v.kind == Kind::Ward || v.team == team {
            return;
        }
        let hero = &self.s.heroes[i];
        let champ = hero.champion;
        let rank = hero.level;
        let ap = hero.ap;
        let bad = hero.bonus_ad;
        let spell = h.skill.map(|k| k.slot);
        let basic = h.tag == AttackTag::Basic;
        let vkind = v.kind;
        let monster = v.monster;
        let valid_passive = !vkind.structure() && v.alive();
        if let Some(key) = h.skill {
            let d = self.rules.spell(key.champion, key.slot).unwrap();
            let value = |name| d.value(name, key.rank).unwrap_or(0.);
            let v = &mut self.s.units[target];
            if d.has(Modifier::Reveal) {
                v.revealed_until[team.side()] =
                    v.revealed_until[team.side()].max(t + at(value("reveal")))
            }
            if !e.cc_blocked
                && v.alive()
                && v.immune_until <= t
                && !v.kind.structure()
                && !v.monster.is_some_and(|m| m.epic())
            {
                if d.has(Modifier::Root) {
                    self.s.effects.apply(
                        target,
                        v,
                        h.owner,
                        t,
                        Status::Root,
                        t + v.control(t, at(value("root"))),
                        0.,
                    )
                }
                if d.has(Modifier::Stun) {
                    self.s.effects.apply(
                        target,
                        v,
                        h.owner,
                        t,
                        Status::Stun,
                        t + v.control(t, at(value("stun"))),
                        0.,
                    );
                    v.interrupt_basic();
                }
                if d.has(Modifier::Slow) {
                    let duration = d
                        .value("slow_time", key.rank)
                        .or(d.value("linger", key.rank))
                        .unwrap_or_else(|| value("duration"));
                    self.s.effects.slow(
                        target,
                        v,
                        h.owner,
                        t,
                        value("slow"),
                        at(duration),
                        0,
                        false,
                    );
                }
                if d.has(Modifier::Charm) {
                    v.interrupt_basic();
                    self.s.effects.apply(
                        target,
                        v,
                        h.owner,
                        t,
                        Status::Charm,
                        t + v.control(t, at(value("duration"))),
                        0.,
                    );
                    if let Some(s) = v.seat {
                        self.s.heroes[s as usize].cast = None;
                    }
                }
            }
            if d.has(Modifier::RefundAll) {
                for ready in &mut self.s.heroes[i].ready {
                    *ready = ready.saturating_sub(at(value("refund"))).max(t)
                }
            }
        }
        if e.loss > 0.
            && let Some(index) = self.s.effects.marks_on(target).iter().position(|m| {
                m.target == target
                    && m.life == self.s.units[target].life
                    && m.owner != h.owner
                    && m.kind == MarkKind::Sunlight
                    && m.until > t
                    && self.s.units.get(m.owner).is_some_and(|a| a.team == team)
            })
        {
            let mark = self.s.effects.take_mark(target, index);
            bonus.push(Self::proc(h, mark.amount, DamageType::Magic));
        }
        match champ {
            Champion::Vi => self.vi_contact(i, h, bonus),
            Champion::Darius => self.darius_contact(i, h, e.lethal),
            Champion::MasterYi => self.yi_contact(i, h, bonus),
            Champion::Lux if valid_passive => {
                if (basic || spell == Some(Slot::R))
                    && let Some(index) = self.mark_index(h.owner, target, MarkKind::Illumination)
                {
                    let mark = self.s.effects.take_mark(target, index);
                    bonus.push(Self::proc(h, mark.amount, DamageType::Magic));
                }
                if spell.is_some() {
                    let d = self.rules.passive(champ);
                    self.mark(
                        h.owner,
                        target,
                        MarkKind::Illumination,
                        d.stat("duration", 1),
                        d.stat("base", rank) + d.stat("ap", 1) * ap,
                    )
                }
            }
            Champion::Leona if valid_passive && spell.is_some() => {
                let d = self.rules.passive(champ);
                self.mark(
                    h.owner,
                    target,
                    MarkKind::Sunlight,
                    d.stat("duration", 1),
                    d.stat("base", rank),
                )
            }
            Champion::Ezreal => {
                if let Some(slot) = spell {
                    let d = self.rules.passive(champ);
                    let r = &mut self.s.heroes[i].runtime;
                    r.stacks = (r.stacks + 1).min(d.stat("max", 1) as u8);
                    r.expires = t + at(d.stat("duration", 1));
                    self.refresh_stats(i);
                    if slot == Slot::W {
                        let rank = h.skill.unwrap().rank;
                        let d = self.rules.spell(champ, slot).unwrap();
                        let v = |n| d.stat(n, rank);
                        self.mark(
                            h.owner,
                            target,
                            MarkKind::Flux,
                            v("duration"),
                            v("base") + v("bad") * bad + v("ap") * ap,
                        );
                        return;
                    }
                }
                if let Some(index) = self.mark_index(h.owner, target, MarkKind::Flux) {
                    let mark = self.s.effects.take_mark(target, index);
                    bonus.push(Self::proc(h, mark.amount, DamageType::Magic));
                    if let Some(slot) = spell {
                        let a = &mut self.s.heroes[i];
                        let cost = self
                            .rules
                            .spell(champ, slot)
                            .unwrap()
                            .mana(h.skill.unwrap().rank);
                        a.mana = (a.mana
                            + cost
                            + self
                                .rules
                                .spell(champ, Slot::W)
                                .unwrap()
                                .stat("mana_refund", 1))
                        .min(a.max_mana)
                    }
                }
            }
            Champion::Morgana
                if spell.is_some()
                    && e.loss > 0.
                    && (matches!(vkind, Kind::Hero | Kind::Siege | Kind::Super)
                        || monster.is_some_and(|m| {
                            !matches!(
                                m,
                                MonsterKind::Pup | MonsterKind::MiniKrug | MonsterKind::Chick
                            )
                        })) =>
            {
                let u = &mut self.s.units[h.owner];
                if u.alive() {
                    u.hp = (u.hp + e.loss * self.rules.passive(champ).stat("drain", rank))
                        .min(u.max_hp)
                }
                let a = &mut self.s.heroes[i];
                let w = self.rules.spell(champ, Slot::W).unwrap();
                a.ready[1] = a.ready[1].saturating_sub(
                    (w.cooldown(a.rank[1]) as f64 * w.stat("refund", 1)).round() as u32,
                )
            }
            _ => {}
        }
    }
}
