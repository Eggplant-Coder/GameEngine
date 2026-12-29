//! ReplayDigest v2 adds independent scheduled work and terminal effect bindings.
//! Only explicitly recorded worlds pay per-command / per-tick costs.
//! These fields belong to the replay contract. Preserve the logical projection
//! when changing storage. No snapshot bytes, presentation buffers or route IDs.
use crate::*;
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};

#[derive(Clone)]
pub(crate) struct Timeline {
    hash: Sha256,
    next: [u64; 2],
}

fn append(hash: &mut Sha256, value: &impl Serialize) {
    // JSON Value uses sorted object keys and named variants, never enum ordinals.
    let bytes = serde_json::to_vec(&serde_json::to_value(value).expect("replay schema")).unwrap();
    hash.update((bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
}

impl Timeline {
    pub fn new(cfg: Config) -> Self {
        let mut hash = Sha256::new()
            .chain_update(format!("rift-replay-digest-v{}\0", version::DIGEST).as_bytes())
            .chain_update(version::FINGERPRINT);
        append(&mut hash, &cfg);
        Self { hash, next: [1; 2] }
    }
    pub fn accept(&mut self, t: u32, c: Command) {
        append(&mut self.hash, &("input", t, c.tick, c.seat, c.seq, c.kind));
    }
    pub fn capture(
        &mut self,
        t: u32,
        contacts: &[resolution::Applied],
        streams: &[state::EventStream; 2],
    ) -> Result<(), Reject> {
        if !contacts.is_empty() {
            append(&mut self.hash, &("contacts", t, contacts));
        }
        for (side, stream) in streams.iter().enumerate() {
            let n = stream
                .next
                .checked_sub(self.next[side])
                .ok_or(Reject::InvalidSnapshot)?;
            let start = stream
                .log
                .len()
                .checked_sub(n as usize)
                .ok_or(Reject::Capacity)?;
            for e in stream.log.range(start..) {
                if matches!(e.kind, EventKind::BasicRelease | EventKind::LastHit) {
                    continue;
                }
                append(
                    &mut self.hash,
                    &(
                        "event", side, e.tick, e.seq, e.kind, e.source, e.target, e.value,
                    ),
                );
            }
            self.next[side] = stream.next;
        }
        Ok(())
    }
}

impl World {
    pub fn begin_recording(&mut self) -> Result<(), Reject> {
        #[cfg(test)]
        if !self.rules.candidates.is_empty() {
            return Err(Reject::InvalidConfig);
        }
        if self.tick() != 0
            || self.replay_log.is_some()
            || self.s.last_seq.iter().any(Option::is_some)
        {
            return Err(Reject::Past);
        }
        self.replay_log = Some(Box::new(Timeline::new(self.config())));
        Ok(())
    }
    pub fn stop_recording(&mut self) {
        self.replay_log = None;
    }
    pub fn replay_digest(&self) -> Result<[u8; 32], Reject> {
        let mut h = self
            .replay_log
            .as_ref()
            .ok_or(Reject::MissingInput)?
            .hash
            .clone();
        let s = &self.s;
        let magic = &s.magic;
        let e = &s.effects;
        // Explicit groups make changes to the LS layout independent from the digest.
        append(
            &mut h,
            &json!({
                "end":[s.tick,s.winner,self.truncated(),s.first_blood],
                "clocks":[s.rng,s.serial,s.cast_id,s.event_serial,s.closed_event],
                "input":[s.pending,s.epoch,s.last_seq],
                "players":[s.heroes,s.last_seen,s.enemy_inventory],
                "map":s.battle,
                "units":s.units.replay_rows(),
                "shots":[s.shots,s.zones,s.barriers,s.cast_hits],
                "scheduled":s.scheduled,
                "magic":[magic.guards,magic.flights.replay_rows(),magic.areas,magic.links,
                         magic.immediate,magic.ring_locks.iter().collect::<Vec<_>>()],
                "effects":[e.serial,e.area_silence,e.timed.iter().collect::<Vec<_>>(),
                           e.marks.iter().collect::<Vec<_>>(),e.periodic,e.ended,e.potions]
            }),
        );
        if !s.sight_sources.is_empty() {
            append(&mut h, &("sight_sources", &s.sight_sources));
        }
        Ok(h.finalize().into())
    }
}
