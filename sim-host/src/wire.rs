//! LSB2: one, bounded, little-endian message per host round trip.
//! Local trusted coordinator on stdio. Seats cannot upload snapshots.
use crate::{Scheduler, encode::*};
use bincode::Options;
use sha2::{Digest, Sha256};
use sim_core::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read, Write},
    sync::OnceLock,
    time::Instant,
};
pub const HEADER: usize = 96;
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_WORLDS: usize = 256;
const SCHEMA: &[u8] = include_bytes!("../../protocol/schema.json");
const VERSION: [u8; 4] = [2, 0, 0, 0];
pub const TASKS: u32 = 1;
pub const CONFIG: u32 = 2;
pub const COMMANDS: u32 = 3;
pub const BYTES: u32 = 4;
pub const RESULTS: u32 = 5;
pub const SEATS_DATA: u32 = 6;
pub(crate) fn stride(k: u32) -> usize {
    STRIDES[k as usize]
}
pub const TEAMS: u32 = 7;
pub const UNITS: u32 = 8;
pub const MISSILES: u32 = 9;
pub const AREAS: u32 = 10;
pub const EVENTS: u32 = 11;
pub const GHOSTS: u32 = 12;
pub const RECEIPTS: u32 = 13;
pub const HASHES: u32 = 14;
pub const HEALTH: u32 = 15;
const STRIDES: [usize; 16] = [
    0, 44, 24, 48, 1, 56, 320, 404, 244, 56, 24, 56, 24, 24, 32, 240,
];
pub(crate) fn code(r: Reject) -> u32 {
    match r {
        Reject::StaleWorld => 1,
        Reject::WrongSeat => 2,
        Reject::BadSeat => 3,
        Reject::Past => 4,
        Reject::Duplicate => 5,
        Reject::InvalidPoint => 6,
        Reject::InvalidTarget => 7,
        Reject::OutOfRange => 8,
        Reject::Dead => 9,
        Reject::Unavailable => 10,
        Reject::UnknownItem => 11,
        Reject::InsufficientGold => 12,
        Reject::Full => 13,
        Reject::NoSkillPoint => 14,
        Reject::Unlearned => 15,
        Reject::Cooldown => 16,
        Reject::NoResource => 17,
        Reject::Disabled => 18,
        Reject::InvalidSnapshot => 19,
        Reject::WrongVersion => 20,
        Reject::InvalidConfig => 21,
        Reject::Capacity => 22,
        Reject::TooFarAhead => 23,
        Reject::Terminal => 24,
        Reject::Paused => 25,
        Reject::MissingInput => 26,
        Reject::InvalidCommand => 27,
    }
}
pub fn schema_hash() -> [u8; 32] {
    static SCHEMA_HASH: OnceLock<[u8; 32]> = OnceLock::new();
    *SCHEMA_HASH.get_or_init(|| Sha256::digest(SCHEMA).into())
}
pub fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes(b[i..i + 2].try_into().unwrap())
}
fn u64_at(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().unwrap())
}
pub struct Packet<'a> {
    pub op: u16,
    pub code: u32,
    pub id: u64,
    pub count: usize,
    sections: [Option<&'a [u8]>; 16],
}
impl Packet<'_> {
    pub fn section(&self, k: u32) -> Option<&[u8]> {
        self.sections.get(k as usize).copied().flatten()
    }
    pub fn rows(&self, k: u32) -> impl ExactSizeIterator<Item = &[u8]> {
        self.section(k)
            .unwrap_or_default()
            .chunks_exact(STRIDES.get(k as usize).copied().unwrap_or(1).max(1))
    }
    fn only(&self, keys: &[u32]) -> bool {
        self.sections
            .iter()
            .enumerate()
            .all(|(k, section)| section.is_none() || keys.contains(&(k as u32)))
    }
}
pub fn decode(b: &[u8]) -> Result<Packet<'_>, u32> {
    if b.len() < HEADER || b.len() > MAX_BYTES + HEADER || &b[..4] != b"LSB2" {
        return Err(29);
    }
    if b[4..8] != VERSION {
        return Err(code(Reject::WrongVersion));
    }
    let op = u16_at(b, 88);
    if (op != 0 || b[8..72] != [0; 64])
        && (b[8..40] != schema_hash() || b[40..72] != shared_rules().hash)
    {
        return Err(31);
    }
    let len = u32_at(b, 80) as usize;
    let count = u32_at(b, 84) as usize;
    let n = u16_at(b, 90) as usize;
    if len != b.len() - HEADER || n >= STRIDES.len() || n * 16 > len || count > MAX_WORLDS {
        return Err(29);
    }
    let mut offset = n * 16;
    let mut sections = [None; 16];
    for i in 0..n {
        let d = HEADER + i * 16;
        let k = u32_at(b, d) as usize;
        let start = u32_at(b, d + 4) as usize;
        let rows = u32_at(b, d + 8) as usize;
        let stride = u32_at(b, d + 12) as usize;
        if k == 0
            || k >= STRIDES.len()
            || sections[k].is_some()
            || stride != STRIDES[k]
            || start != offset
        {
            return Err(29);
        }
        let size = rows.checked_mul(stride).ok_or(29u32)?;
        offset = offset.checked_add(size).ok_or(29u32)?;
        if offset > len {
            return Err(29);
        }
        sections[k] = Some(&b[HEADER + start..HEADER + offset])
    }
    if offset != len {
        return Err(29);
    }
    Ok(Packet {
        op,
        id: u64_at(b, 72),
        code: u32_at(b, 92),
        count,
        sections,
    })
}
pub fn build(
    op: u16,
    id: u64,
    count: usize,
    status: u32,
    tables: &[(u32, &[u8])],
) -> Result<Vec<u8>, u32> {
    if tables.len() >= STRIDES.len() || count > MAX_WORLDS {
        return Err(29);
    }
    let mut bytes = tables.len() * 16;
    let mut seen = 0u32;
    for &(k, data) in tables {
        if k == 0
            || k as usize >= STRIDES.len()
            || seen & (1 << k) != 0
            || !data.len().is_multiple_of(STRIDES[k as usize])
        {
            return Err(29);
        }
        bytes = bytes.checked_add(data.len()).ok_or(22u32)?;
        if bytes > MAX_BYTES {
            return Err(code(Reject::Capacity));
        }
        seen |= 1 << k;
    }
    let mut out = Vec::with_capacity(HEADER + bytes);
    out.extend(b"LSB2");
    out.extend(VERSION);
    out.extend(schema_hash());
    out.extend(shared_rules().hash);
    out.extend(id.to_le_bytes());
    out.extend((bytes as u32).to_le_bytes());
    out.extend((count as u32).to_le_bytes());
    out.extend(op.to_le_bytes());
    out.extend((tables.len() as u16).to_le_bytes());
    out.extend(status.to_le_bytes());
    let mut offset = tables.len() * 16;
    for &(k, data) in tables {
        let stride = STRIDES[k as usize];
        for n in [
            k,
            offset as u32,
            (data.len() / stride) as u32,
            stride as u32,
        ] {
            out.extend(n.to_le_bytes())
        }
        offset += data.len()
    }
    for &(_, data) in tables {
        out.extend_from_slice(data)
    }
    Ok(out)
}
#[derive(Clone, Copy)]
pub(crate) struct Task {
    pub key: Route,
    pub tick: u32,
    pub steps: u32,
    pub mask: u32,
    pub first: usize,
    pub commands: usize,
    pub after: [u64; 2],
}
impl Task {
    fn read(data: &[u8]) -> Self {
        let u = |i| u32_at(data, i);
        Self {
            key: Route::new(u(0), u(4)),
            tick: u(8),
            steps: u(12),
            mask: u(16),
            first: u(20) as usize,
            commands: u(24) as usize,
            after: [u64_at(data, 28), u64_at(data, 36)],
        }
    }
}
fn config(b: &[u8]) -> Result<Config, u32> {
    const ROSTER_END: usize = 13 + SEATS;
    if b.len() != ROSTER_END + 1 || b[ROSTER_END] != 0 || b[12] > 3 {
        return Err(21);
    }
    let mut c = Config::rift(u64_at(b, 0));
    c.map = [
        MapKind::Fixture,
        MapKind::Rift,
        MapKind::Teamfight,
        MapKind::Barrage,
    ][b[12] as usize];
    c.limit = u32_at(b, 8);
    for (v, &k) in c.roster.iter_mut().zip(&b[13..ROSTER_END]) {
        *v = Champion::from_id(k).ok_or(21u32)?
    }
    Ok(c)
}
fn command(w: &World, b: &[u8]) -> Result<(Permit, Command), Reject> {
    let seat = b[0];
    let op = b[1];
    let slot = b[2];
    let p = w.seat(seat)?;
    if p.epoch() != u32_at(b, 44) {
        return Err(Reject::WrongSeat);
    }
    if b[3] > 1 {
        return Err(Reject::InvalidCommand);
    }
    let target = EntityId {
        slot: u32_at(b, 16),
        generation: u32_at(b, 20),
    };
    let point = Point::new(f64::from_bits(u64_at(b, 24)), f64::from_bits(u64_at(b, 32)));
    if !point.valid() {
        return Err(Reject::InvalidPoint);
    }
    let skill = || {
        Slot::ALL
            .get(slot as usize)
            .copied()
            .ok_or(Reject::InvalidCommand)
    };
    use CommandKind::*;
    let kind = match op {
        0 => Hold,
        1 => Stop,
        2 => Move(point),
        3 => AttackMove(point),
        4 => Attack(target),
        5 => Learn(skill()?),
        6 => Cast {
            slot: skill()?,
            point,
            target: (b[3] == 1).then_some(target),
        },
        7 => Buy(u16::try_from(u32_at(b, 40)).map_err(|_| Reject::UnknownItem)?),
        8 => Sell(slot),
        9 => UseItem { slot, point },
        10 => Recall,
        11 => Ward(point),
        12 => Flash(point),
        13 => Heal(point),
        14 => Smite(target),
        _ => return Err(Reject::InvalidCommand),
    };
    Ok((
        p,
        Command {
            route: w.route(),
            seat,
            tick: u32_at(b, 4),
            seq: u64_at(b, 8),
            kind,
        },
    ))
}

fn perform(w: &mut World, task: Task, bytes: &[u8], op: u16, record: bool) -> Output {
    let start = Instant::now();
    let fail = |r| Output::failed(&task, r, usize::MAX);
    if task.key != w.route() {
        return fail(code(Reject::StaleWorld));
    }
    if task.tick != w.tick() {
        return fail(28);
    }
    if op == 9 && w.paused() {
        return fail(code(Reject::Paused));
    }
    if task.commands > 0 && w.done() {
        return fail(code(Reject::Terminal));
    }
    let mut out = Output::default();
    if task.commands != 0 {
        // Skip commands past the last playable tick for a normal Step only.
        // An explicit submit or invalid lookahead still receives its rejection.
        let limit = w.config().limit;
        let latest = w.tick() + MAX_FUTURE;
        let expired = |tick| op == 9 && tick >= limit && tick <= latest;
        let mut inputs = Vec::with_capacity(task.commands);
        for (i, row) in bytes.chunks_exact(stride(COMMANDS)).enumerate() {
            match command(w, row) {
                Ok((_, c)) if expired(c.tick) => continue,
                Ok(c) => inputs.push(c),
                Err(e) => return Output::failed(&task, code(e), i),
            }
        }
        let receipts = match w.submit_batch(&inputs) {
            Ok(v) => v,
            Err((i, e)) => {
                let ix = bytes
                    .chunks_exact(stride(COMMANDS))
                    .enumerate()
                    .filter(|(_, row)| !expired(u32_at(row, 4)))
                    .nth(i)
                    .map_or(usize::MAX, |(n, _)| n);
                return Output::failed(&task, code(e), ix);
            }
        };
        for (receipt, (_, c)) in receipts.iter().zip(&inputs) {
            out.accept(receipt, c.seat, w.route());
            if record {
                out.recorded.push(Input {
                    submitted: task.tick,
                    tick: c.tick,
                    seq: c.seq,
                    seat: c.seat,
                    kind: c.kind,
                })
            }
        }
    }
    let mut advanced = 0;
    if op == 9 {
        match w.step_ticks(task.steps) {
            Ok(t) => advanced = t,
            Err(e) => return fail(code(e)),
        }
    }
    let ns = start.elapsed().as_nanos() as u64;
    out.observations(w, &task, advanced, ns);
    out
}
pub struct Service {
    pub scheduler: Scheduler,
    recordings: BTreeMap<Route, Vec<Input>>,
    pub stopped: bool,
    workers: usize,
    live: Option<crate::live::Live>,
}
impl Service {
    pub fn new(threads: usize) -> Result<Self, String> {
        Ok(Self {
            scheduler: Scheduler::new(threads)?,
            recordings: BTreeMap::new(),
            stopped: false,
            workers: threads,
            live: None,
        })
    }
    pub fn call(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut op = 0;
        let mut id = 0;
        let result = decode(bytes).and_then(|p| {
            op = p.op;
            id = p.id;
            if p.code != 0 {
                return Err(29);
            }
            self.handle(&p)
        });
        result.unwrap_or_else(|e| build(op, id, 0, e, &[]).expect("bounded error frame"))
    }
    fn step(&mut self, p: &Packet<'_>) -> Result<Vec<u8>, u32> {
        use rayon::prelude::*;
        if !p.only(&[TASKS, COMMANDS]) || p.rows(TASKS).len() != p.count || p.count == 0 {
            return Err(29);
        }
        let mut seen = BTreeSet::new();
        let mut cursor = 0usize;
        let mut tasks = Vec::with_capacity(p.count);
        let data = p.section(COMMANDS).unwrap_or_default();
        for raw in p.rows(TASKS) {
            let task = Task::read(raw);
            if !seen.insert(task.key.match_id) {
                return Err(30);
            }
            if task.first != cursor
                || task.commands > 4096
                || task.mask >= 1024
                || p.op == 9 && task.steps == 0
                || task.steps > 3600
                || p.op == 8 && task.commands != 0
                || p.op != 9 && task.steps != 0
            {
                return Err(29);
            }
            cursor += task.commands;
            tasks.push(task);
        }
        if cursor != p.rows(COMMANDS).len() {
            return Err(29);
        }
        let mut live: BTreeMap<u32, _> = self
            .scheduler
            .host
            .worlds_mut()
            .map(|w| (w.route().match_id, w))
            .collect();
        let jobs: Vec<_> = tasks
            .iter()
            .map(|t| {
                (
                    live.remove(&t.key.match_id),
                    *t,
                    &data[t.first * 48..(t.first + t.commands) * 48],
                    self.recordings.contains_key(&t.key),
                )
            })
            .collect();
        let results: Vec<_> = self.scheduler.pool.install(|| {
            jobs.into_par_iter()
                .map(|(world, t, b, record)| {
                    if let Some(w) = world {
                        perform(w, t, b, p.op, record)
                    } else {
                        Output::failed(&t, code(Reject::StaleWorld), usize::MAX)
                    }
                })
                .collect()
        });
        let mut all = Output::default();
        for (mut v, task) in results.into_iter().zip(&tasks) {
            if let Some(log) = self.recordings.get_mut(&task.key) {
                log.append(&mut v.recorded)
            }
            all.append(v)
        }
        all.finish(p.op, p.id, p.count)
    }
    fn handle(&mut self, p: &Packet<'_>) -> Result<Vec<u8>, u32> {
        let result = |key, tick| Output::result(key, tick, 0);
        let wrap = |data: &[u8]| build(p.op, p.id, p.count, 0, &[(BYTES, data)]);
        if matches!(p.op, 8..=10) {
            return self.step(p);
        }
        if matches!(p.op, 0 | 18) {
            if p.count != 0 || !p.only(&[]) {
                return Err(29);
            }
            if p.op == 18 {
                self.stopped = true;
                return build(p.op, p.id, 0, 0, &[]);
            }
            let meta = serde_json::json!({"pid":std::process::id(),"tick_ms":TICK_MS,"max_future_ticks":MAX_FUTURE,"workers":self.workers,"seats":SEATS,
                "max_worlds":MAX_WORLDS,"rules_tables":1,"geometry_tables":1,"max_payload":MAX_BYTES,"max_commands":4096,
                "map":rift().geo.version,"rules_bytes":PACK.len(),"roster":DEFAULT_ROSTER,"champions":Champion::ALL,"catalog_size":shared_rules().champions.len()});
            return wrap(&serde_json::to_vec(&meta).unwrap());
        }
        let host = &mut self.scheduler.host;
        if matches!(p.op, 1 | 4 | 7 | 17) && host.len() + p.count > MAX_WORLDS {
            return Err(code(Reject::Capacity));
        }
        if p.op == 1 {
            if !p.only(&[CONFIG]) || p.rows(CONFIG).len() != p.count || p.count == 0 {
                return Err(29);
            }
            let configs = p.rows(CONFIG).map(config).collect::<Result<Vec<_>, _>>()?;
            if configs
                .iter()
                .any(|c| c.limit == 0 || c.limit > MAX_WORLD_TICKS)
            {
                return Err(code(Reject::InvalidConfig));
            }
            let mut out = Output::default();
            for c in configs {
                let key = host.create(c).map_err(code)?;
                out.append(result(key, 0));
            }
            return out.finish(p.op, p.id, p.count);
        }
        if p.count != 1 {
            return Err(29);
        }
        if p.op == 19 || p.op == 20 {
            if p.rows(TASKS).len() != 1 || !p.only(&[TASKS, BYTES]) {
                return Err(29);
            }
            let task = Task::read(p.section(TASKS).unwrap());
            if p.op == 19 {
                if self.live.is_some() || self.recordings.contains_key(&task.key) {
                    return Err(34);
                }
                let w = host.world(task.key).map_err(code)?;
                if w.tick() != task.tick {
                    return Err(28);
                }
                let port = u16::try_from(task.steps).map_err(|_| 29u32)?;
                self.live = Some(
                    crate::live::Live::open(host, task.key, port, p.section(BYTES).ok_or(29u32)?)
                        .map_err(code)?,
                );
                return result(task.key, task.tick).finish(p.op, p.id, 1);
            }
            if !self.live.as_ref().is_some_and(|a| a.key == task.key) {
                return Err(code(Reject::StaleWorld));
            }
            let report = self.live.take().unwrap().finish(host).map_err(code)?;
            return wrap(&report);
        }
        if matches!(p.op, 7 | 17) {
            if !p.only(&[BYTES]) {
                return Err(29);
            }
            let data = p.section(BYTES).ok_or(29u32)?;
            let key = if p.op == 7 {
                host.restore(data).map_err(code)?
            } else {
                if !data.starts_with(b"LRP2") {
                    return Err(code(Reject::WrongVersion));
                }
                let tape: Replay = bincode::DefaultOptions::new()
                    .with_fixint_encoding()
                    .with_limit(MAX_BYTES as u64)
                    .reject_trailing_bytes()
                    .deserialize(&data[4..])
                    .map_err(|_| code(Reject::InvalidSnapshot))?;
                let state = tape.play(Route::new(1, 1)).map_err(|_| 32u32)?;
                host.restore(&state.snapshot().map_err(code)?)
                    .map_err(code)?
            };
            return result(key, host.world(key).map_err(code)?.tick()).finish(p.op, p.id, 1);
        }
        if p.rows(TASKS).len() != 1
            || !p.only(if p.op == 2 {
                &[TASKS, CONFIG]
            } else {
                &[TASKS]
            })
        {
            return Err(29);
        }
        let task = Task::read(p.section(TASKS).unwrap());
        let key = task.key;
        let w = host.world_mut(key).map_err(code)?;
        if task.tick != w.tick() {
            return Err(28);
        }
        let mut out = result(key, w.tick());
        match p.op {
            2 => {
                let cfg = config(p.section(CONFIG).ok_or(29u32)?)?;
                let new = host.reset(key, cfg).map_err(code)?;
                self.recordings.remove(&key);
                out = result(new, 0)
            }
            3 => {
                if task.steps > 1 {
                    return Err(29);
                }
                w.pause(task.steps != 0)
            }
            4 => {
                let new = host.fork(key).map_err(code)?;
                out = result(new, host.world(new).map_err(code)?.tick())
            }
            5 => {
                host.close(key).map_err(code)?;
                self.recordings.remove(&key);
            }
            6 => return wrap(&w.snapshot().map_err(code)?),
            11 => out[HASHES].extend(w.hash()),
            12 => {
                let seat = u8::try_from(task.steps).map_err(|_| code(Reject::BadSeat))?;
                let f = w
                    .observe_since(seat, task.after[Team::of(seat).side()])
                    .map_err(code)?;
                return wrap(&serde_json::to_vec(&f).unwrap());
            }
            13 => out.diagnostics(w),
            14 => {
                if self.recordings.contains_key(&key) {
                    return Err(34);
                }
                let seat = u8::try_from(task.steps).map_err(|_| code(Reject::BadSeat))?;
                let token = w.transfer(seat).map_err(code)?;
                out[BYTES].extend(token.epoch().to_le_bytes())
            }
            15 => {
                if task.steps == 0 {
                    self.recordings.remove(&key);
                } else if task.steps == 1
                    && w.tick() == 0
                    && !self.recordings.contains_key(&key)
                    && w.hash() == World::new(key, w.config()).map_err(code)?.hash()
                {
                    self.recordings.insert(key, vec![]);
                } else {
                    return Err(34);
                }
            }
            16 => {
                let log = self.recordings.get(&key).ok_or(34u32)?;
                if w.paused() {
                    return Err(code(Reject::Paused));
                }
                let tape = Replay {
                    version: 2,
                    config: w.config(),
                    until: w.tick(),
                    rules: shared_rules().hash,
                    hash: w.hash(),
                    orders: log.clone(),
                };
                let mut bytes = b"LRP2".to_vec();
                bincode::serialize_into(&mut bytes, &tape).map_err(|_| code(Reject::Capacity))?;
                return wrap(&bytes);
            }
            _ => return Err(29),
        }
        out.finish(p.op, p.id, 1)
    }
}
pub fn serve(threads: usize) -> io::Result<()> {
    let mut service = Service::new(threads).map_err(io::Error::other)?;
    let mut input = io::BufReader::new(io::stdin().lock());
    let mut output = io::BufWriter::with_capacity(128 * 1024, io::stdout().lock());
    let mut data = vec![0; HEADER];
    while !service.stopped {
        data.resize(HEADER, 0);
        if input.read(&mut data[..1])? == 0 {
            break;
        }
        input.read_exact(&mut data[1..])?;
        let size = u32_at(&data, 80) as usize;
        if size > MAX_BYTES {
            // No unbounded allocation or blind scan for the next magic value.
            output.write_all(
                &build(
                    u16_at(&data, 88),
                    u64_at(&data, 72),
                    0,
                    code(Reject::Capacity),
                    &[],
                )
                .unwrap(),
            )?;
            output.flush()?;
            break;
        }
        data.resize(HEADER + size, 0);
        input.read_exact(&mut data[HEADER..])?;
        let reply = service.call(&data);
        output.write_all(&reply)?;
        output.flush()?
    }
    Ok(())
}
