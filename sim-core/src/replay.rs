use crate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Input {
    pub submitted: u32,
    pub tick: u32,
    pub seat: u8,
    pub seq: u64,
    pub kind: CommandKind,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Replay {
    pub version: u32,
    pub r: u32,
    pub a: u32,
    pub b: u32,
    pub rules_fingerprint: [u8; 32],
    pub digest_version: u32,
    pub config: Config,
    pub orders: Vec<Input>,
    pub until: u32,
    pub hash: [u8; 32],
}
pub struct Recorded {
    world: World,
    orders: Vec<Input>,
}
impl Recorded {
    pub fn new(key: Route, cfg: Config) -> Result<Self, Reject> {
        let mut world = World::new(key, cfg)?;
        world.begin_recording()?;
        Ok(Self {
            world,
            orders: vec![],
        })
    }
    pub fn world(&self) -> &World {
        &self.world
    }
    pub fn issue(&mut self, p: Permit, c: Command) -> Result<Receipt, Reject> {
        let receipt = self.world.submit(p, c)?;
        self.orders.push(Input {
            submitted: self.world.tick(),
            tick: c.tick,
            seat: c.seat,
            seq: c.seq,
            kind: c.kind,
        });
        Ok(receipt)
    }
    pub fn step_ticks(&mut self, n: u32) -> Result<u32, Reject> {
        self.world.step_ticks(n)
    }
    pub fn tape(&self) -> Replay {
        Replay::capture(&self.world, &self.orders).expect("recording started at creation")
    }
}
impl Replay {
    /// Record accepted orders, including submissions after the final completed
    /// tick. Version A and B provide provenance only. Only R binds the rules.
    pub fn capture(w: &World, orders: &[Input]) -> Result<Self, Reject> {
        Ok(Self {
            version: version::REPLAY,
            r: version::R,
            a: version::A,
            b: version::B,
            rules_fingerprint: version::FINGERPRINT,
            digest_version: version::DIGEST,
            config: w.config(),
            until: w.tick(),
            orders: orders.to_vec(),
            hash: w.replay_digest()?,
        })
    }
    pub fn play(&self, key: Route) -> Result<World, Reject> {
        if self.version != version::REPLAY
            || self.r != version::R
            || self.rules_fingerprint != version::FINGERPRINT
            || self.digest_version != version::DIGEST
        {
            return Err(Reject::WrongVersion);
        }
        let mut w = World::new(key, self.config)?;
        if self.until > self.config.limit || self.config != w.config() {
            return Err(Reject::InvalidSnapshot);
        }
        w.begin_recording()?;
        for i in &self.orders {
            if i.submitted < w.tick() || i.submitted > self.until {
                return Err(Reject::InvalidSnapshot);
            }
            w.step_ticks(i.submitted - w.tick())?;
            if w.tick() != i.submitted {
                return Err(Reject::InvalidSnapshot);
            }
            w.submit(
                w.seat(i.seat)?,
                Command {
                    route: key,
                    seat: i.seat,
                    seq: i.seq,
                    tick: i.tick,
                    kind: i.kind,
                },
            )?;
        }
        w.step_ticks(self.until - w.tick())?;
        if w.tick() != self.until || w.replay_digest()? != self.hash {
            return Err(Reject::InvalidSnapshot);
        }
        w.stop_recording();
        Ok(w)
    }
}
