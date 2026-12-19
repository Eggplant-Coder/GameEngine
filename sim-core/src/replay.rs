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
    pub rules: [u8; 32],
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
        Ok(Self {
            world: World::new(key, cfg)?,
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
        Replay {
            version: 1,
            rules: self.world.rules.hash,
            config: self.world.config(),
            until: self.world.tick(),
            orders: self.orders.clone(),
            hash: self.world.hash(),
        }
    }
}
impl Replay {
    pub fn play(&self, key: Route) -> Result<World, Reject> {
        let mut w = World::new(key, self.config)?;
        if self.version != 1 || self.rules != w.rules.hash {
            return Err(Reject::WrongVersion);
        }
        if self.until > self.config.limit {
            return Err(Reject::InvalidSnapshot);
        }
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
        if w.tick() != self.until || w.hash() != self.hash {
            return Err(Reject::InvalidSnapshot);
        }
        Ok(w)
    }
}
