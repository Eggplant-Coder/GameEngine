//! Local trusted JSON diagnostics and Web Worker interface. Not a remote authority endpoint.
use crate::*;
use serde::Deserialize;
use serde_json::{Value, json};
mod practice;
#[cfg(test)]
mod practice_tests;
use practice::PracticeAction;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Describe,
    Create {
        seed: u64,
        map: MapKind,
        roster: Option<Roster>,
        limit: Option<u32>,
        #[serde(default)]
        record: bool,
        #[serde(default)]
        practice: bool,
    },
    Practice {
        route: Route,
        seat: u8,
        action: PracticeAction,
    },
    Reset {
        route: Route,
        seed: u64,
    },
    Team {
        route: Route,
        team: crate::Team,
        mask: u32,
        after: Option<u64>,
    },
    Observe {
        route: Route,
        seat: u8,
        after: Option<u64>,
    },
    Submit {
        route: Route,
        seat: u8,
        seq: u64,
        tick: u32,
        kind: CommandKind,
    },
    Step {
        route: Route,
        ticks: Option<u32>,
    },
    Pause {
        route: Route,
        paused: bool,
    },
    Trace {
        route: Route,
    },
    Hash {
        route: Route,
    },
    ReplayDigest {
        route: Route,
    },
    Fork {
        route: Route,
    },
    Close {
        route: Route,
    },
}
#[derive(Default)]
pub struct Session {
    pub host: MatchHost,
    traces: std::collections::BTreeMap<Route, TraceLog>,
    // Local-only permission. A normal World, replay, snapshot or fork never
    // gains these controls by receiving a regular player command.
    practice: std::collections::BTreeSet<Route>,
}
impl Session {
    pub fn request(&mut self, bytes: &[u8]) -> Vec<u8> {
        let result = if bytes.len() > 1_048_576 {
            Err(Reject::Capacity)
        } else {
            serde_json::from_slice(bytes)
                .map_err(|_| Reject::InvalidCommand)
                .and_then(|r| self.handle(r))
        };
        serde_json::to_vec(&result.unwrap_or_else(|e| json!({"error":e}))).expect("valid response")
    }
    fn handle(&mut self, r: Request) -> Result<Value, Reject> {
        use Request::*;
        Ok(match r {
            Describe => {
                json!({"version":2,"tick_ms":TICK_MS,"rules":shared_rules().hash,"seats":SEATS,"roster":DEFAULT_ROSTER,"champions":Champion::ALL,"catalog_size":shared_rules().champions.len(),
                    "release":{"r":version::R,"a":version::A,"b":version::B},"rules_logic_revision":version::LOGIC_REVISION,
                    "formats":{"ldb":catalog::PACK_VERSION,"snapshot":std::str::from_utf8(version::SNAPSHOT).unwrap(),
                       "replay_binary":std::str::from_utf8(version::BINARY).unwrap(),"replay_json":version::REPLAY,
                       "replay_digest":version::DIGEST},
                    "rules_fingerprint":version::FINGERPRINT,"replay_version":version::REPLAY,"digest_version":version::DIGEST,"default_limit":HOUR_TICKS})
            }
            Create {
                seed,
                map,
                roster,
                limit,
                record,
                practice,
            } => {
                if practice && (record || map != MapKind::Rift) {
                    return Err(Reject::InvalidConfig);
                }
                if self.host.len() >= 128 {
                    return Err(Reject::Capacity);
                }
                let cfg = Config {
                    seed,
                    map,
                    roster: roster.unwrap_or(DEFAULT_ROSTER),
                    limit: limit.unwrap_or(HOUR_TICKS),
                };
                let route = self.host.create(cfg)?;
                if practice {
                    self.practice.insert(route);
                }
                let w = self.host.world_mut(route)?;
                if record {
                    w.begin_recording()?;
                }
                json!({"route":route,"config":w.config()})
            }
            Practice {
                route,
                seat,
                action,
            } => {
                if !self.practice.contains(&route) {
                    return Err(Reject::InvalidCommand);
                }
                practice::apply(self.host.world_mut(route)?, seat, action)?
            }
            Reset { route, seed } => {
                let mut cfg = self.host.world(route)?.config();
                cfg.seed = seed;
                let next = self.host.reset(route, cfg)?;
                if self.practice.remove(&route) {
                    self.practice.insert(next);
                }
                self.traces.remove(&route);
                json!({"route":next})
            }
            Team {
                route,
                team,
                mask,
                after,
            } => json!(self.host.world(route)?.team_frame(
                team,
                mask,
                after.unwrap_or(u64::MAX)
            )?),
            Observe { route, seat, after } => json!(
                self.host
                    .world(route)?
                    .observe_since(seat, after.unwrap_or(0))?
            ),
            Submit {
                route,
                seat,
                seq,
                tick,
                kind,
            } => {
                let w = self.host.world_mut(route)?;
                json!(w.submit(
                    w.seat(seat)?,
                    Command {
                        route,
                        seat,
                        seq,
                        tick,
                        kind
                    }
                )?)
            }
            Step { route, ticks } => {
                let w = self.host.world_mut(route)?;
                let count = match ticks {
                    None => 1,
                    Some(n) if n <= 3600 => n,
                    _ => return Err(Reject::TooFarAhead),
                };
                let n = if let Some(log) = self.traces.get_mut(&route) {
                    if w.paused() {
                        return Err(Reject::Paused);
                    }
                    let before = w.tick();
                    for _ in 0..count {
                        if w.done() {
                            break;
                        }
                        w.step_ticks(1)?;
                        log.capture(w)?;
                    }
                    w.tick() - before
                } else {
                    w.step_ticks(count)?
                };
                json!({"actual_ticks":n,"tick":w.tick(),"winner":w.winner(),"truncated":w.truncated()})
            }
            Pause { route, paused } => {
                self.host.world_mut(route)?.pause(paused);
                json!({"paused":paused})
            }
            Trace { route } => {
                use std::collections::btree_map::Entry;
                let world = self.host.world(route)?;
                let log = match self.traces.entry(route) {
                    Entry::Vacant(e) => e.insert(TraceLog::new(world)?),
                    Entry::Occupied(e) => e.into_mut(),
                };
                json!(log.report())
            }
            Hash { route } => json!({"hash":self.host.world(route)?.hash()}),
            ReplayDigest { route } => json!({"hash":self.host.world(route)?.replay_digest()?}),
            Fork { route } => {
                if self.practice.contains(&route) {
                    return Err(Reject::InvalidCommand);
                }
                if self.host.len() >= 128 {
                    return Err(Reject::Capacity);
                }
                json!({"route":self.host.fork(route)?})
            }
            Close { route } => {
                self.host.close(route)?;
                self.practice.remove(&route);
                self.traces.remove(&route);
                json!({"closed":true})
            }
        })
    }
}
