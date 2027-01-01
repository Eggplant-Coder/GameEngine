//! Swept interception is local to the projectile stage. The only output is
//! a committed terminal fact; an interception is never a unit hit or arrival.
use crate::{
    combat::contact,
    definitions::InterceptPass,
    spellbook::Flight,
    state::{Payload, Shot},
    *,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Center {
    Fixed(Point),
    FollowOwner,
}

/// A rule-owned barrier, active on [start, until). The optional filter is the
/// generational flight handle, not the caster or a reusable pool row.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Barrier {
    pub owner: EntityId,
    pub owner_life: u32,
    pub center: Center,
    pub radius: f64,
    pub start: u32,
    pub until: u32,
    pub remaining: u16,
    pub only: Option<EntityId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Arrived,
    Hit,
    Intercepted(u64),
    Expired,
    Cancelled,
    TargetLost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Termination {
    pub tick: u32,
    pub event_id: u64,
    pub flight: EntityId,
    pub owner: EntityId,
    pub cast: u64,
    pub reason: End,
    pub interceptor: Option<EntityId>,
}

#[derive(Clone, Copy)]
pub(crate) struct Contact {
    pub fraction: f64,
    handle: u64,
}

impl Barrier {
    pub(crate) fn valid(&self, s: &state::State) -> bool {
        self.radius.is_finite()
            && self.radius > 0.
            && self.start < self.until
            && self.remaining > 0
            && self.only.is_none_or(|k| s.magic.flights.get(k).is_some())
            && s.units
                .get(self.owner)
                .is_some_and(|u| u.life == self.owner_life)
            && match self.center {
                Center::Fixed(p) => p.valid(),
                Center::FollowOwner => true,
            }
    }
}

impl World {
    /// Trusted rule entry point, deliberately not exposed as a player command.
    /// A projectile must independently opt in through its own interception policy.
    pub fn register_barrier(&mut self, b: Barrier) -> Result<u64, Reject> {
        if !b.valid(&self.s) || b.until <= self.tick() {
            return Err(Reject::InvalidTarget);
        }
        let handle = self.s.event_serial.checked_add(1).ok_or(Reject::Capacity)?;
        self.s.event_serial = handle;
        self.s.magic.guards.push((handle, b));
        Ok(handle)
    }
    pub fn cancel_flight(&mut self, id: EntityId) -> Result<(), Reject> {
        let f = self
            .s
            .magic
            .flights
            .get_mut(id)
            .filter(|f| !f.cancelled)
            .ok_or(Reject::InvalidTarget)?;
        f.cancelled = true;
        Ok(())
    }
    pub fn projectile_ends(&self) -> &[Termination] {
        &self.ends
    }
    pub(crate) fn prepare_barriers(&mut self, shots: &mut projectiles::Projectiles) {
        let s = &mut self.s;
        if s.magic.flights.len() < 2 && s.magic.guards.is_empty() {
            return;
        }
        s.magic.guards.retain(|(_, g)| {
            g.until > s.tick
                && g.remaining > 0
                && s.units
                    .get(g.owner)
                    .is_some_and(|u| u.alive() && u.life == g.owner_life)
        });
        // Canonicalize before assigning any lifecycle event ID or removing
        // a flight (the free list is part of a replay). Sorted pools allocate
        // nothing. Basic shots have no action ID and stay in their own rows.
        s.magic.guards.sort_unstable_by_key(|(id, _)| *id);
        let key = |p: &Shot| {
            if let Payload::Spell(id) = p.kind {
                let f = &s.magic.flights[id];
                Some((f.spell.cast, f.spell.owner, f.spell.producer, id))
            } else {
                None
            }
        };
        if shots.iter().filter_map(|p| key(&p)).is_sorted() {
            return;
        }
        let mut ordered = shots
            .iter()
            .filter(|p| matches!(p.kind, Payload::Spell(_)))
            .collect::<Vec<_>>();
        ordered.sort_unstable_by_key(key);
        let mut ordered = ordered.into_iter();
        shots.retain_mut(|p| {
            if matches!(p.kind, Payload::Spell(_)) {
                *p = ordered.next().unwrap();
            }
            true
        });
    }
    pub(crate) fn barrier_contact(
        &self,
        shot: &Shot,
        id: EntityId,
        f: &Flight,
        end: Point,
    ) -> Option<Contact> {
        if self.s.magic.guards.is_empty() {
            return None;
        }
        let spell = f.spell.read(&self.rules);
        let BasicEffect::SendProjectile(p) =
            &spell.effects[f.spell.producer? as usize].basic_effects[0]
        else {
            return None;
        };
        // A separately launched return projectile has its own producer.
        // f.returning only denotes the second leg of a single flight.
        let interceptable = if let Some(path) = &p.return_path {
            path.interceptable
        } else {
            matches!(
                (p.interception, f.returning),
                (InterceptPass::Both, _)
                    | (InterceptPass::Outbound, false)
                    | (InterceptPass::Returning, true)
            )
        };
        if !interceptable {
            return None;
        }
        let tick = self.tick();
        let fraction = (shot.pos.distance(end) / (shot.speed * DT)).min(1.);
        self.s
            .magic
            .guards
            .iter()
            .filter_map(|(handle, g)| {
                if g.remaining == 0
                    || tick < g.start
                    || tick >= g.until
                    || g.only.is_some_and(|k| k != id)
                {
                    return None;
                }
                let owner = self.s.units.get(g.owner)?;
                if owner.team == shot.team || !owner.alive() || owner.life != g.owner_life {
                    return None;
                }
                let (a, b) = match g.center {
                    Center::Fixed(pt) => (pt, pt),
                    Center::FollowOwner => (
                        owner.previous,
                        owner.previous + (owner.pos - owner.previous) * fraction,
                    ),
                };
                let radius = shot.radius + g.radius;
                let at = contact(shot.pos - a, end - b, radius)
                    .or_else(|| (end.distance(b) <= radius + 1e-9).then_some(1.))?;
                Some(Contact {
                    fraction: at,
                    handle: *handle,
                })
            })
            .min_by(|a, b| {
                a.fraction
                    .total_cmp(&b.fraction)
                    .then_with(|| a.handle.cmp(&b.handle))
            })
    }
    pub(crate) fn finish_projectile(&mut self, id: EntityId, reason: End) {
        let Some(f) = self.s.magic.flights.remove(id) else {
            return;
        };
        if let Some(seat) = self
            .s
            .units
            .get(f.spell.owner)
            .filter(|u| u.life == f.spell.owner_life)
            .and_then(|u| u.seat)
        {
            if matches!(reason, End::Hit | End::Expired)
                && let Some((id, life)) = f.last
                && self
                    .s
                    .units
                    .get(id)
                    .is_some_and(|u| u.alive() && u.life == life)
            {
                self.end_contact_mark(seat as usize, f.spell, id);
            }
            let state = &mut self.s.heroes[seat as usize].runtime;
            state.locks.retain(|l| {
                l.flight != id || l.life != f.spell.owner_life || l.cast != f.spell.cast
            });
            if reason == End::Hit && self.s.units[f.spell.owner].alive() {
                let def = f.spell.read(&self.rules);
                for d in def.listeners(f.spell.producer, &[Trigger::OnProjectileHit]) {
                    if let BasicEffect::Lockout(policy) = &d.basic_effects[0] {
                        state.locks.push(phase_runtime::ActionLease {
                            flight: id,
                            life: f.spell.owner_life,
                            cast: f.spell.cast,
                            until: Some(self.s.tick + d.duration_at(f.spell.key.rank)),
                            mask: phase_runtime::ActionLease::mask(&policy.actions),
                        });
                    }
                }
            }
        }
        if f.spell
            .read(&self.rules)
            .projectile()
            .is_some_and(|p| p.return_path.is_some())
        {
            self.finish_return(f.spell, reason != End::Arrived)
        }
        let interceptor = if let End::Intercepted(winner) = reason {
            let (_, guard) = self
                .s
                .magic
                .guards
                .iter_mut()
                .find(|(handle, _)| *handle == winner)
                .expect("winner is active in this flight pass");
            guard.remaining -= 1;
            Some(guard.owner)
        } else {
            None
        };
        // Removal unconditionally releases any queued detonation. No observer
        // is required to perform cleanup. The winning barrier is notified once.
        if let Some(inv) = self.local_event(f.spell) {
            self.ends.push(Termination {
                tick: self.tick(),
                event_id: inv.path.event,
                flight: id,
                owner: inv.owner,
                cast: inv.cast,
                reason,
                interceptor,
            });
        }
    }
}
impl Contact {
    pub(crate) fn end(self) -> End {
        End::Intercepted(self.handle)
    }
}
