//! Replay the same tick-stamped input accepted by the offline WASM player.
//! Validate the entire terminal state and every contact after a checkpoint.
use crate::Scheduler;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sim_core::*;
use std::{fs, path::Path, time::Instant};
#[derive(Deserialize)]
pub struct Check {
    pub tick: u32,
    pub hash: String,
}
#[derive(Deserialize)]
pub struct Tape {
    pub seed: u64,
    pub roster: Option<Roster>,
    pub version: u32,
    pub rules_fingerprint: Option<[u8; 32]>,
    pub r: Option<u32>,
    pub digest_version: Option<u32>,
    pub map: Option<MapKind>,
    pub limit: Option<u32>,
    pub commands: Vec<Input>,
    pub until: u32,
    #[serde(default)]
    pub checks: Vec<Check>,
    #[serde(rename = "hash")]
    pub expected: Option<String>,
    pub winner: Option<Team>,
}
fn hex(hash: [u8; 32]) -> String {
    hash.iter().map(|v| format!("{v:02x}")).collect()
}
fn check_world(w: &World, when: u32, check: Option<&Check>) -> Result<[u8; 32], String> {
    if !w.valid() {
        return Err(format!("invalid numeric value or handle at tick {when}"));
    }
    let state = w.hash();
    if let Some(verify) = check {
        let actual = hex(w.replay_digest().map_err(|e| e.to_string())?);
        if actual != verify.hash {
            return Err(format!(
                "WASM checkpoint mismatch at {when}, native {actual}, WASM {}",
                verify.hash
            ));
        }
    }
    Ok(state)
}
fn step(w: &mut World, moves: &[Input], cursor: &mut usize) -> Result<(), String> {
    let t = w.tick();
    while let Some(c) = moves.get(*cursor).filter(|m| m.submitted == t) {
        let p = w
            .seat(c.seat)
            .map_err(|e| format!("bad seat at tick {t} {e}"))?;
        w.submit(
            p,
            Command {
                route: w.route(),
                seat: c.seat,
                tick: c.tick,
                seq: c.seq,
                kind: c.kind,
            },
        )
        .map_err(|e| format!("input {} at {t}, seat {}: {e}", *cursor, c.seat))?;
        *cursor += 1;
    }
    Ok(())
}
fn trace(w: &World, hasher: &mut Sha256) {
    for e in w.trace() {
        hasher.update(w.tick().to_le_bytes());
        hasher.update(e.when.to_le_bytes());
        for id in [e.source, e.target, e.credited.unwrap_or(e.source)] {
            hasher.update(id.slot.to_le_bytes());
            hasher.update(id.generation.to_le_bytes())
        }
        hasher.update(e.root.to_le_bytes());
        hasher.update([
            e.lethal as u8,
            e.blocked as u8,
            e.cc_blocked as u8,
            e.deferred as u8,
        ]);
        for x in [e.loss, e.absorbed, e.overkill] {
            hasher.update(x.to_le_bytes())
        }
    }
}
pub fn verify(w: &mut World, tape: &Tape) -> Result<Value, String> {
    if tape.version != version::REPLAY
        || tape.r != Some(version::R)
        || tape.digest_version != Some(version::DIGEST)
        || tape.rules_fingerprint != Some(version::FINGERPRINT)
        || tape.seed != w.config().seed
        || tape.roster != Some(w.config().roster)
        || tape.map != Some(w.config().map)
        || tape.limit != Some(w.config().limit)
    {
        return Err(
            "unsupported replay format, rules, digest version or match configuration".into(),
        );
    }
    let expected = tape.expected.as_deref().ok_or("missing replay digest")?;
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid replay digest".into());
    }
    if tape.until > w.config().limit
        || tape.commands.len() > 500000
        || !tape.commands.iter().map(|m| m.submitted).is_sorted()
    {
        return Err("invalid input tape".into());
    }
    w.begin_recording().map_err(|e| e.to_string())?;
    let checkpoint = (tape.until / 2).min(sec(480));
    let mut cursor = 0usize;
    let mut restored_cursor = 0usize;
    let mut restore = None;
    let mut hit_count = 0u64;
    let mut total = Sha256::new();
    let mut ordered = TraceLog::new(w).map_err(|e| e.to_string())?;
    let mut segments = Vec::new();
    let mut samples = 0u32;
    let mut next_check = 0;
    let mut max_bytes = 0;
    let started = Instant::now();
    let mut both = 0u32;
    while w.tick() < tape.until && !w.done() {
        let tick = w.tick();
        if tick == checkpoint {
            let bytes = w.snapshot().map_err(|e| e.to_string())?;
            max_bytes = bytes.len();
            let other = World::restore(Route::new(w.route().match_id + 100_000, 1), &bytes)
                .map_err(|e| format!("invalid snapshot tick {tick}: {e}"))?;
            if w.hash() != other.hash() {
                return Err(format!("restore mismatch at tick {tick}"));
            }
            restore = Some(other);
            restored_cursor = cursor;
        }
        step(w, &tape.commands, &mut cursor)?;
        w.step_ticks(1).map_err(|e| format!("tick {tick}: {e}"))?;
        ordered
            .capture(w)
            .map_err(|e| format!("trace at {tick}: {e}"))?;
        trace(w, &mut total);
        hit_count += w.trace().len() as u64;
        if let Some(b) = &mut restore {
            step(b, &tape.commands, &mut restored_cursor)?;
            b.step_ticks(1).map_err(|e| e.to_string())?;
            both += 1;
            if w.trace() != b.trace() || w.tick() != b.tick() || w.winner() != b.winner() {
                let j = w
                    .trace()
                    .iter()
                    .zip(b.trace())
                    .take_while(|(a, b)| a == b)
                    .count();
                return Err(format!(
                    "first contact mismatch at {tick}, index {j}: {:?} / {:?}",
                    w.trace().get(j),
                    b.trace().get(j)
                ));
            }
        }
        let check = tape.checks.get(next_check).filter(|c| c.tick == w.tick());
        if check.is_some() {
            next_check += 1
        }
        if elapsed_ms(w.tick()) % 30_000 < TICK_MS || check.is_some() {
            let main = check_world(w, w.tick(), check)?;
            segments.push(ordered.report());
            samples += 1;
            if let Some(b) = &restore
                && main != b.hash()
            {
                return Err(format!("state diverged by tick {}", w.tick()));
            }
        }
    }
    // A paused recording may end just after admission, before the next tick.
    if !w.done() {
        step(w, &tape.commands, &mut cursor)?
    }
    let hash = check_world(w, w.tick(), None)?;
    let end = hex(w.replay_digest().map_err(|e| e.to_string())?);
    if expected != end
        || w.tick() != tape.until
        || cursor != tape.commands.len()
        || next_check != tape.checks.len()
        || tape.winner.is_some() && w.winner() != tape.winner
    {
        return Err(format!(
            "replay mismatch at tick {}: {} vs {}",
            w.tick(),
            end,
            expected
        ));
    }
    if let Some(other) = &mut restore {
        if !other.done() {
            step(other, &tape.commands, &mut restored_cursor)?
        }
        if hash != other.hash() || cursor != restored_cursor {
            return Err(format!("terminal replay mismatch at {}", w.tick()));
        }
    }
    let victory = w
        .observe(0)
        .map_err(|e| e.to_string())?
        .events
        .iter()
        .any(|e| {
            e.kind == EventKind::Victory && Some(e.value as usize) == w.winner().map(Team::side)
        });
    if w.winner().is_some() != victory {
        return Err(format!("winner without terminal objective at {}", w.tick()));
    }
    Ok(
        json!({"seed":tape.seed,"tick":w.tick(),"winner":w.winner(),"truncated":w.truncated(),"nexus_event":victory,
     "hash":end,"verified":true,"commands":cursor,"checks":samples,"checkpoint":checkpoint,"bytes_at_restore":max_bytes,"dual_ticks":both,
     "replay_equal":restore.is_some(),"validated_wasm_checkpoints":next_check,"hits":hit_count,
     "tick_trace":ordered.report(),"trace_checks":segments,
     "contact_sha256":format!("{:x}",total.finalize()),"usage":w.usage(),"summary":w.summary(),
     "cpu_task_ms":started.elapsed().as_secs_f64()*1000.}),
    )
}
pub fn files(threads: usize, files: &[String]) -> Result<Value, String> {
    if files.is_empty() || files.len() > 128 {
        return Err("provide 1..128 .rift files".into());
    }
    let started = Instant::now();
    let mut service = Scheduler::new(threads)?;
    let mut inputs = vec![];
    for name in files {
        let path = Path::new(name);
        if path.metadata().map_err(|e| e.to_string())?.len() > 48 * 1024 * 1024 {
            return Err("file too large".into());
        }
        let tape: Tape = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| format!("{name}: {e}"))?;
        let mut config = Config::rift(tape.seed);
        if let Some(map) = tape.map {
            config.map = map;
        }
        if let Some(limit) = tape.limit {
            config.limit = limit;
        }
        if let Some(roster) = tape.roster {
            config.roster = roster;
        }
        service.host.create(config).map_err(|e| e.to_string())?;
        inputs.push(tape);
    }
    let reports = service.for_each(|w| {
        let index = (w.route().match_id - 1) as usize;
        verify(w, &inputs[index])
            .unwrap_or_else(|error| json!({"seed":w.config().seed,"error":error,"tick":w.tick()}))
    });
    Ok(
        json!({"pid":std::process::id(),"rules":hex(shared_rules().hash),"worlds":inputs.len(),"workers":threads,
       "wall_s":started.elapsed().as_secs_f64(),"results":reports}),
    )
}
