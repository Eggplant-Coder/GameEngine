//! Trusted local authority. A routing key is never itself a controller credential.
use crate::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct MatchHost {
    next: u32,
    matches: BTreeMap<u32, World>,
    realtime: std::collections::BTreeSet<Route>,
}
impl MatchHost {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn len(&self) -> usize {
        self.matches.len() + self.realtime.len()
    }
    pub fn is_empty(&self) -> bool {
        self.matches.is_empty() && self.realtime.is_empty()
    }
    pub fn routes(&self) -> impl Iterator<Item = Route> + '_ {
        self.matches
            .values()
            .map(World::route)
            .chain(self.realtime.iter().copied())
    }
    /// Dispatch ownership to one foreground writer without allocating another
    /// world. While it is checked out, batch lookup of this route is rejected.
    pub fn dispatch(&mut self, key: Route) -> Result<World, Reject> {
        self.world(key)?;
        let w = self
            .matches
            .remove(&key.match_id)
            .ok_or(Reject::StaleWorld)?;
        self.realtime.insert(key);
        Ok(w)
    }
    pub fn rejoin(&mut self, w: World) -> Result<(), Reject> {
        let key = w.route();
        if !self.realtime.remove(&key) || self.matches.contains_key(&key.match_id) {
            return Err(Reject::StaleWorld);
        }
        self.matches.insert(key.match_id, w);
        Ok(())
    }
    pub fn worlds_mut(&mut self) -> impl Iterator<Item = &mut World> {
        self.matches.values_mut()
    }
    fn reserve(&self) -> Result<Route, Reject> {
        Ok(Route::new(
            self.next.checked_add(1).ok_or(Reject::Capacity)?,
            1,
        ))
    }
    fn register(&mut self, world: World) -> Route {
        let k = world.route();
        self.next = k.match_id;
        self.matches.insert(k.match_id, world);
        k
    }
    pub fn create(&mut self, cfg: Config) -> Result<Route, Reject> {
        let w = World::new(self.reserve()?, cfg)?;
        Ok(self.register(w))
    }
    pub fn world(&self, key: Route) -> Result<&World, Reject> {
        self.matches
            .get(&key.match_id)
            .filter(|w| w.route() == key)
            .ok_or(Reject::StaleWorld)
    }
    pub fn world_mut(&mut self, key: Route) -> Result<&mut World, Reject> {
        self.matches
            .get_mut(&key.match_id)
            .filter(|w| w.route() == key)
            .ok_or(Reject::StaleWorld)
    }
    pub fn reset(&mut self, key: Route, cfg: Config) -> Result<Route, Reject> {
        let w = self.world_mut(key)?;
        w.reset(cfg)?;
        Ok(w.route())
    }
    pub fn close(&mut self, key: Route) -> Result<(), Reject> {
        self.world(key)?;
        self.matches.remove(&key.match_id);
        Ok(())
    }
    pub fn fork(&mut self, from: Route) -> Result<Route, Reject> {
        let mut w = self.world(from)?.clone();
        w.key = self.reserve()?;
        Ok(self.register(w))
    }
    pub fn restore(&mut self, bytes: &[u8]) -> Result<Route, Reject> {
        let w = World::restore(self.reserve()?, bytes)?;
        Ok(self.register(w))
    }
}

impl World {
    /// Advance only once all required seats submitted an input for the current boundary.
    /// Reject a partially invalid batch atomically. The only mutated fields on submit are pending and last_seq.
    pub fn step_lockstep(
        &mut self,
        list: &[(Permit, Command)],
        required: u16,
    ) -> Result<u32, Reject> {
        if self.done() {
            return Ok(0);
        }
        if self.paused() {
            return Err(Reject::Paused);
        }
        if required >> SEATS != 0 || !is_decision(self.tick()) {
            return Err(Reject::InvalidCommand);
        }
        self.submit_batch(list, required).map_err(|(_, err)| err)?;
        self.step_decision()
    }
}

impl Permit {
    pub fn epoch(&self) -> u32 {
        self.epoch
    }
}
impl World {
    /// An invalid packet cannot commit only the first few commands. The
    /// transaction covers queue admission, not later in-game cast outcomes.
    pub fn submit_batch(
        &mut self,
        inputs: &[(Permit, Command)],
        required: u16,
    ) -> Result<Vec<Receipt>, (usize, Reject)> {
        let original = self.s.pending.clone();
        let seq = self.s.last_seq;
        let mut receipts = Vec::with_capacity(inputs.len());
        let result = (|| {
            if required >> SEATS != 0 {
                return Err((0, Reject::InvalidCommand));
            }
            for (i, &(permit, c)) in inputs.iter().enumerate() {
                receipts.push(self.submit(permit, c).map_err(|r| (i, r))?);
            }
            if required != 0 {
                let supplied = self
                    .s
                    .pending
                    .iter()
                    .take_while(|c| c.tick == self.s.tick)
                    .fold(0u16, |mask, c| mask | (1 << c.seat));
                if supplied & required != required {
                    return Err((inputs.len(), Reject::MissingInput));
                }
            }
            Ok(receipts)
        })();
        if result.is_err() {
            self.s.pending = original;
            self.s.last_seq = seq;
        }
        result
    }
}
