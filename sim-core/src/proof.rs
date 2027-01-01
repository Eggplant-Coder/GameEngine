//! Optional, external verification for deterministic replay. No observer state
//! is stored in World, snapshots, player frames or normal worker batches.
use crate::{Reject, Route, World};
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TraceDigest {
    pub ticks: u32,
    pub contacts: u64,
    pub events: [u64; 2],
    pub sha256: String,
}

pub struct TraceLog {
    route: Route,
    tick: u32,
    contacts: u64,
    next: [u64; 2],
    digest: Sha256,
    buffer: Vec<u8>,
}
impl TraceLog {
    pub fn new(world: &World) -> Result<Self, Reject> {
        if world.tick() != 0 {
            return Err(Reject::Past);
        }
        let mut digest = Sha256::new();
        digest.update(b"rift-trace-v2");
        digest.update(crate::version::FINGERPRINT);
        digest.update(world.config().seed.to_le_bytes());
        Ok(Self {
            route: world.route(),
            tick: 0,
            contacts: 0,
            next: [1, 1],
            digest,
            buffer: Vec::new(),
        })
    }
    /// Call immediately after each committed tick. Missing an event or a tick
    /// invalidates the result instead of silently truncating the comparison.
    pub fn capture(&mut self, world: &World) -> Result<(), Reject> {
        if self.route != world.route() {
            return Err(Reject::StaleWorld);
        }
        if self.tick + 1 != world.tick() {
            return Err(Reject::MissingInput);
        }
        let mut lengths = [0u64; 2];
        for (i, stream) in world.s.events.iter().enumerate() {
            let n = stream
                .next
                .checked_sub(self.next[i])
                .ok_or(Reject::InvalidSnapshot)?;
            if n > stream.log.len() as u64 {
                return Err(Reject::Capacity);
            }
            lengths[i] = n;
        }
        self.buffer.clear();
        // bincode 1 fixed-width little endian. Event counts delimit team
        // streams. The slice length delimits the ordered contact records.
        bincode::serialize_into(&mut self.buffer, &(world.tick(), world.trace(), lengths))
            .map_err(|_| Reject::InvalidSnapshot)?;
        for (i, stream) in world.s.events.iter().enumerate() {
            let first = stream.log.len() - lengths[i] as usize;
            for e in stream.log.range(first..) {
                bincode::serialize_into(
                    &mut self.buffer,
                    &(e.id, e.tick, e.seq, e.kind, e.source, e.target, e.value),
                )
                .map_err(|_| Reject::InvalidSnapshot)?;
            }
        }
        self.digest.update(&self.buffer);
        self.contacts += world.trace().len() as u64;
        self.next = [world.s.events[0].next, world.s.events[1].next];
        self.tick = world.tick();
        Ok(())
    }
    pub fn report(&self) -> TraceDigest {
        TraceDigest {
            ticks: self.tick,
            contacts: self.contacts,
            events: self.next.map(|n| n - 1),
            sha256: format!("{:x}", self.digest.clone().finalize()),
        }
    }
}
