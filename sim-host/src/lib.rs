#![forbid(unsafe_code)]
pub mod audit;
mod encode;
mod live;
pub mod wire;
use rayon::prelude::*;
use sim_core::*;
use std::time::Instant;

/// Only the host owns threads. Simulation state never moves between worlds.
pub struct Scheduler {
    pub host: MatchHost,
    pool: rayon::ThreadPool,
}
impl Scheduler {
    pub fn new(threads: usize) -> Result<Self, String> {
        if !(1..=64).contains(&threads) {
            return Err("threads must be in 1..=64".into());
        }
        Ok(Self {
            host: MatchHost::new(),
            pool: rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .thread_name(|i| format!("sim-worker-{i}"))
                .build()
                .map_err(|e| e.to_string())?,
        })
    }
    pub fn for_each<T: Send>(&mut self, func: impl Fn(&mut World) -> T + Sync + Send) -> Vec<T> {
        let worlds: Vec<_> = self.host.worlds_mut().collect();
        self.pool
            .install(|| worlds.into_par_iter().map(func).collect())
    }
}

pub fn bench(
    worlds: usize,
    threads: usize,
    seconds: u32,
    map: MapKind,
) -> Result<serde_json::Value, String> {
    if !(1..=256).contains(&worlds) || !(1..=3600).contains(&seconds) {
        return Err("invalid world count or duration".into());
    }
    let mut scheduler = Scheduler::new(threads)?;
    let setup = Instant::now();
    for seed in 0..worlds {
        scheduler
            .host
            .create(Config {
                map,
                ..Config::fixture(7001 + seed as u64)
            })
            .map_err(|e| e.to_string())?;
    }
    let setup_ms = setup.elapsed().as_secs_f64() * 1e3;
    let mut durations = Vec::new();
    let started = Instant::now();
    let mut ticks = 0u64;
    let count = sec(seconds);
    for start in (0..count).step_by(4) {
        let now = Instant::now();
        for v in scheduler.for_each(|w| w.step_ticks((count - start).min(4))) {
            ticks += v.map_err(|e| e.to_string())? as u64;
        }
        durations.push(now.elapsed().as_secs_f64() * 1e3);
    }
    let wall = started.elapsed().as_secs_f64();
    durations.sort_by(f64::total_cmp);
    let pct = |p: usize| durations[(durations.len() * p).div_ceil(100) - 1];
    Ok(
        serde_json::json!({"pid":std::process::id(),"scope":"simulation only, no controller or rendering","worlds":worlds,
 "workers":threads,"map":map,"ticks":ticks,"setup_ms":setup_ms,"wall_seconds":wall,
 "ticks_per_sec":ticks as f64/wall,"realtime_per_world":ticks as f64/wall/worlds as f64*DT,
 "batch_ms":{"p50":pct(50),"p95":pct(95),"p99":pct(99)}}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scheduler_reorder() {
        let mut baseline = None;
        for n in [1, 2, 4, 8] {
            let mut s = Scheduler::new(n).unwrap();
            for seed in 0..20 {
                s.host.create(Config::fixture(seed)).unwrap();
            }
            for _ in 0..16 {
                for v in s.for_each(|w| w.step_ticks(4)) {
                    v.unwrap();
                }
            }
            let hashes: Vec<_> = s.for_each(|w| (w.route(), w.tick(), w.hash()));
            assert_eq!(hashes.len(), 20);
            assert!(hashes.iter().all(|v| v.1 == 16 * 4));
            if let Some(b) = baseline.as_ref() {
                assert_eq!(&hashes, b)
            }
            baseline = Some(hashes)
        }
    }
}
