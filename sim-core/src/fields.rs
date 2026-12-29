//! Active areas have one clock per instance. Positions are sampled, never swept.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Rejuvenation {
    pub until: u32,
    pub source: Invocation,
    pub start: u32,
    pub next: u8,
}

use crate::{
    definitions::AreaLifetime,
    spellbook::{Area, Invocation},
    *,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
pub(crate) struct Form {
    pub life: u32,
    pub until: u32,
    pub cast: u64,
    pub hp: f64,
    pub armor: f64,
    pub mr: f64,
    pub size: f64,
    pub range: f64,
    pub reduced: Option<Slot>,
    pub factor: f64,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) enum ToggleEnd {
    Manual,
    InsufficientMana,
    SourceLost,
}

impl Form {
    fn at_release(inv: Invocation, def: &Ability, until: u32) -> Self {
        let mut form = Self {
            life: inv.owner_life,
            until,
            cast: inv.cast,
            ..Default::default()
        };
        if let Some(crate::composition::Plan::TimedForm { form: id, reduced }) = def.composition() {
            let d = &def.effects[usize::from(*id)];
            form.reduced = reduced.map(|i| Slot::ALL[usize::from(i)]);
            form.factor = def.cooldown_modifier.as_ref().unwrap().multiplier;
            for op in &d.basic_effects {
                if let BasicEffect::ModifyStat { stat, values, .. } = op {
                    let n = values[usize::from(inv.key.rank - 1).min(values.len() - 1)];
                    match stat {
                        StatChange::BonusHealth => form.hp += n,
                        StatChange::FlatArmor => form.armor += n,
                        StatChange::FlatMagicResistance => form.mr += n,
                        StatChange::Size => form.size += n,
                        StatChange::AttackRange => form.range += n,
                        _ => {}
                    }
                }
            }
        }
        form
    }
}
impl World {
    pub(crate) fn start_follow_field(&mut self, i: usize, mut inv: Invocation) {
        let t = self.s.tick;
        let def = inv.read(&self.rules);
        let trigger = if def.toggle {
            Trigger::OnToggleOn
        } else {
            Trigger::OnRelease
        };
        let Some(producer) = def.producer(trigger) else {
            return;
        };
        inv.producer = Some(producer);
        let Some(zone) = def.area() else { return };
        if self.s.magic.areas.iter().any(|f| {
            f.spell.owner == inv.owner
                && f.spell.cast == inv.cast
                && f.spell.producer == inv.producer
                && f.spell.owner_life == inv.owner_life
        }) {
            return;
        }
        let until = t + ms(zone.life_ms(def));
        let pulses = zone.pulses(t, def);
        if def.toggle {
            self.s.heroes[i].runtime.toggle = Some(inv);
            self.s.heroes[i].runtime.toggle_paid_at = None;
            self.s.heroes[i].runtime.last_toggle_end = None;
            #[cfg(test)]
            self.dispatch.entries.push(trigger);
        } else {
            let form = Form::at_release(inv, def, until);
            if let Some(slot) = form.reduced
                && def
                    .cooldown_modifier
                    .as_ref()
                    .is_some_and(|m| m.apply_to_running)
            {
                self.s.heroes[i].modify_remaining(slot, t, form.factor);
            }
            self.s.heroes[i].runtime.form = Some(form);
            self.refresh_stats(i);
            self.emit(EventKind::Release(inv.key.slot), inv.owner, None, 0.);
        }
        self.s.magic.areas.push(Area {
            manual: false,
            spell: inv,
            point: inv.pos,
            start: t,
            pulses,
            until,
        });
    }
    pub(crate) fn field_geometry(&self, f: &Area) -> Option<(Point, f64)> {
        let inv = f.spell;
        let def = inv.read(&self.rules);
        if let Some(Shape::ConeUnion {
            cone_radius,
            close_radius,
            ..
        }) = f.sequence(&self.rules)
        {
            return Some((f.point, cone_radius.max(close_radius)));
        }
        let Some(zone) = def.area() else {
            return Some((f.point, inv.value(&self.rules, "radius")));
        };
        if !zone.follows() {
            return Some((f.point, zone.radius));
        }
        let u = self
            .s
            .units
            .get(inv.owner)
            .filter(|u| u.alive() && u.life == inv.owner_life)?;
        let h = &self.s.heroes[u.seat? as usize];
        if zone.lifetime == AreaLifetime::WhileSourceActive
            && !h
                .runtime
                .toggle
                .is_some_and(|v| v.cast == inv.cast && v.owner_life == u.life)
        {
            return None;
        }
        // Upkeep has already removed expiring combat stats. The final
        // sample still belongs to the original cast's enlarged field.
        let size = if self.s.tick == f.until
            && !f.manual
            && zone.lifetime == AreaLifetime::Duration
            && zone.radius_per_bonus_size_percent > 0.
        {
            Form::at_release(inv, def, f.until).size
        } else {
            h.runtime
                .form
                .filter(|b| b.life == u.life && b.until > self.s.tick)
                .map_or(0., |b| b.size)
        };
        Some((
            u.pos,
            zone.radius + 100. * size * zone.radius_per_bonus_size_percent,
        ))
    }
    pub(crate) fn close_toggle(&mut self, i: usize, reason: ToggleEnd) {
        if let Some(inv) = self.s.heroes[i].runtime.toggle.take() {
            self.s.heroes[i].runtime.toggle_paid_at = None;
            self.s.heroes[i].runtime.last_toggle_end = Some((inv.cast, reason));
            self.s.magic.areas.retain(|a| {
                a.spell.owner != inv.owner
                    || a.spell.owner_life != inv.owner_life
                    || a.spell.cast != inv.cast
            });
            #[cfg(test)]
            self.dispatch
                .entries
                .extend([Trigger::OnToggleOff, Trigger::OnAreaEnd]);
        }
    }
    pub(crate) fn pay_toggles(&mut self) {
        for i in 0..SEATS {
            let h = &mut self.s.heroes[i];
            let Some(inv) = h.runtime.toggle else {
                continue;
            };
            let u = &self.s.units[inv.owner];
            let cost = inv.read(&self.rules).cost.per_second * DT;
            if u.life != inv.owner_life || !u.alive() {
                self.close_toggle(i, ToggleEnd::SourceLost);
            } else if h.runtime.toggle_paid_at != Some(self.s.tick) {
                if h.mana < cost {
                    self.close_toggle(i, ToggleEnd::InsufficientMana);
                } else {
                    h.mana -= cost;
                    h.runtime.toggle_paid_at = Some(self.s.tick);
                }
            }
        }
    }
    pub(crate) fn expire_forms(&mut self) {
        for i in 0..SEATS {
            let h = &mut self.s.heroes[i];
            if h.runtime.form.is_some_and(|b| {
                b.until <= self.s.tick
                    || b.life != self.s.units[h.id].life
                    || !self.s.units[h.id].alive()
            }) {
                h.runtime.form = None;
                self.s.units[h.id].radius = self.rules.champions[h.champion as usize].radius;
                self.refresh_stats(i);
            }
        }
    }
}

impl Area {
    pub(crate) fn sequence(&self, r: &Rules) -> Option<Shape> {
        let d = self.spell.read(r);
        match d
            .effects
            .get(self.spell.producer? as usize)?
            .basic_effects
            .first()?
        {
            BasicEffect::QueryArea {
                shape: s @ Shape::ConeUnion { .. },
                ..
            } => Some(*s),
            _ => None,
        }
    }
}
impl World {
    pub(crate) fn sequence_contacts(&mut self, area: Area, shape: Shape) {
        let Shape::ConeUnion {
            cone_radius,
            close_radius,
            cone_angle,
            ..
        } = shape
        else {
            return;
        };
        let inv = area.spell;
        let dir = inv.dir;
        self.grid.query(
            grid::Bounds::disc(area.point, cone_radius.max(close_radius)),
            &mut self.candidates,
        );
        for n in 0..self.candidates.len() {
            let id = self.candidates[n];
            let u = &self.s.units[id];
            if !self.spell_candidate(u, inv.team, catalog::Applies::Enemies) {
                continue;
            }
            let off = u.pos - area.point;
            if off.len() > close_radius + u.radius
                && (off.len() > cone_radius + u.radius
                    || off.unit().dot(dir) < (0.5 * cone_angle).to_radians().cos())
            {
                continue;
            }
            self.route_ops(
                inv,
                Trigger::OnAreaHit,
                dispatch::Payload::Contact {
                    target: id,
                    life: u.life,
                    start: area.start,
                    until: area.until,
                },
                None,
            );
        }
    }
}
