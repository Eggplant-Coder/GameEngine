//! Host-only counters, intentionally absent from the replay state. A capacity
//! change means a pool grew, not a count of low-level allocator calls.
use crate::*;
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Usage {
    pub samples: u64,
    pub peaks: [u32; 16],
    pub capacity: [u32; 8],
    pub allocations: [u32; 8],
    pub candidates: u64,
    pub queries: u64,
    pub max_candidates: u32,
}
impl Usage {
    fn growth(&mut self, i: usize, n: usize) {
        if n as u32 > self.capacity[i] {
            self.capacity[i] = n as u32;
            self.allocations[i] += 1;
        }
    }
    pub(crate) fn pending(&mut self, n: usize, capacity: usize) {
        self.peaks[11] = self.peaks[11].max(n as u32);
        self.growth(5, capacity)
    }
}
impl World {
    pub(crate) fn account(&mut self) {
        let s = &self.s;
        let mut counts = [0u32; 16];
        for (_, u) in s.units.iter() {
            if !u.alive() {
                continue;
            }
            let group = match u.kind {
                Kind::Hero => 0,
                Kind::Monster => 2,
                Kind::Summon => 3,
                Kind::Ward => 4,
                k if k.minion() => 1,
                _ => 5,
            };
            counts[group] += 1;
            counts[10] += u32::from(u.shield_until > s.tick)
                + u32::from(u.magic_until > s.tick)
                + u32::from(u.slow_until > s.tick)
                + u32::from(u.stunned > s.tick)
                + u32::from(u.root > s.tick)
                + u32::from(u.silence > s.tick)
                + u32::from(u.haste_until > s.tick)
                + u32::from(u.shred_until > s.tick);
        }
        counts[6] = s.units.len() as u32;
        counts[7] = s.shots.len() as u32;
        counts[8] = (s.zones.len() + s.magic.areas.len()) as u32;
        counts[9] = s.effects.marks.values().map(|v| v.len() as u32).sum();
        counts[10] += (s.effects.periodic.len() + s.magic.links.len() + s.barriers.len()) as u32;
        counts[11] = s.pending.len() as u32;
        counts[12] = s.events[0].log.len().max(s.events[1].log.len()) as u32;
        counts[13] = self.trace.len() as u32;
        counts[14] = s.magic.flights.len() as u32;
        counts[15] = s.scheduled.len() as u32;
        let usage = &mut self.usage;
        usage.samples += 1;
        for (old, current) in usage.peaks.iter_mut().zip(counts) {
            *old = (*old).max(current)
        }
        let capacity = [
            s.units.capacity(),
            s.shots.capacity(),
            s.zones.capacity(),
            s.magic.flights.capacity(),
            s.effects.marks.values().map(Vec::capacity).sum(),
            s.pending.capacity(),
            s.events[0].log.capacity(),
            s.events[1].log.capacity(),
        ];
        for (i, n) in capacity.into_iter().enumerate() {
            usage.growth(i, n)
        }
    }
    pub fn usage(&self) -> Usage {
        let (queries, candidates, max_candidates) = self.grid.counters();
        Usage {
            queries,
            candidates,
            max_candidates,
            ..self.usage
        }
    }
}
