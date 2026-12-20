//! One foreground owner. Neither a slow observer nor a delayed background
//! packet can block its 60 Hz deadline. The stream is private loopback IPC.
use serde::{Deserialize, Serialize};
use serde_json::json;
use sim_core::*;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, Shutdown, SocketAddrV4, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, SyncSender, TrySendError, sync_channel},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
type Finish = (World, Vec<u8>);
pub(crate) struct Live {
    pub key: Route,
    stop: Arc<AtomicBool>,
    socket: TcpStream,
    handle: Option<JoinHandle<Finish>>,
}
#[derive(Debug, Deserialize)]
struct External {
    seat: u8,
    kind: CommandKind,
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    Start {
        seat: u8,
        mask: u16,
        period: u32,
        #[serde(default)]
        decision_clock: bool,
    },
    Action {
        kind: CommandKind,
        input: Option<f64>,
    },
    Orders {
        generation: u32,
        inputs: Vec<External>,
    },
    Pause {
        value: Option<bool>,
    },
    Seat {
        seat: u8,
        take: Option<bool>,
    },
    Hash,
    #[serde(skip)]
    Malformed,
}
fn thread_error() -> Reject {
    Reject::Unavailable
}
impl Live {
    pub fn open(host: &mut MatchHost, key: Route, port: u16, proof: &[u8]) -> Result<Self, Reject> {
        if port < 1024 || proof.len() != 48 || !proof.iter().all(u8::is_ascii_hexdigit) {
            return Err(Reject::InvalidCommand);
        }
        host.world(key)?;
        let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
        let mut socket = TcpStream::connect_timeout(&addr.into(), Duration::from_secs(2))
            .map_err(|_| thread_error())?;
        socket.set_nodelay(true).map_err(|_| thread_error())?;
        socket
            .set_write_timeout(Some(Duration::from_secs(2)))
            .map_err(|_| thread_error())?;
        socket.write_all(proof).map_err(|_| thread_error())?;
        let reader = socket.try_clone().map_err(|_| thread_error())?;
        let writer = socket.try_clone().map_err(|_| thread_error())?;
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        // Spawn before moving the World, so failure to start leaves the host intact.
        let (handoff, begin) = sync_channel::<World>(1);
        let handle = thread::Builder::new()
            .name("rift-foreground".into())
            .spawn(move || {
                let mut w = begin.recv().expect("assigned live route");
                let report = thread::scope(|scope| {
                    let (send, receive) = sync_channel(256);
                    let (output, deliver) = sync_channel::<Vec<u8>>(8);
                    let flag = done.clone();
                    scope.spawn(move || {
                        if reader
                            .set_read_timeout(Some(Duration::from_millis(120)))
                            .is_err()
                        {
                            flag.store(true, Ordering::Release);
                            return;
                        }
                        let mut lines = BufReader::new(reader);
                        let mut row = Vec::new();
                        while !flag.load(Ordering::Acquire) {
                            let remain = 128 * 1024 - row.len();
                            match lines
                                .by_ref()
                                .take(remain as u64)
                                .read_until(b'\n', &mut row)
                            {
                                Ok(n)
                                    if n > 0 && row.len() < 128 * 1024 && row.ends_with(b"\n") =>
                                {
                                    let msg =
                                        serde_json::from_slice(&row).unwrap_or(Request::Malformed);
                                    if send.send(msg).is_err() {
                                        break;
                                    }
                                    row.clear();
                                }
                                Err(e)
                                    if matches!(
                                        e.kind(),
                                        std::io::ErrorKind::WouldBlock
                                            | std::io::ErrorKind::TimedOut
                                    ) =>
                                {
                                    continue;
                                }
                                _ => break,
                            }
                        }
                        flag.store(true, Ordering::Release)
                    });
                    let flag = done.clone();
                    scope.spawn(move || {
                        let mut out = writer;
                        while let Ok(bytes) = deliver.recv() {
                            if out.write_all(&bytes).is_err() {
                                break;
                            }
                        }
                        flag.store(true, Ordering::Release);
                        let _ = out.shutdown(Shutdown::Both);
                    });
                    let report = run(&mut w, &done, receive, output);
                    done.store(true, Ordering::Release);
                    report
                });
                (w, report)
            })
            .map_err(|_| thread_error())?;
        let w = host.dispatch(key)?;
        if let Err(failure) = handoff.send(w) {
            host.rejoin(failure.0)?;
            return Err(thread_error());
        }
        Ok(Self {
            key,
            stop,
            socket,
            handle: Some(handle),
        })
    }
    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.socket.shutdown(Shutdown::Both);
    }
    pub fn finish(mut self, host: &mut MatchHost) -> Result<Vec<u8>, Reject> {
        self.halt();
        let (w, report) = self
            .handle
            .take()
            .unwrap()
            .join()
            .map_err(|_| thread_error())?;
        host.rejoin(w)?;
        Ok(report)
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        self.halt();
        if let Some(join) = self.handle.take() {
            let _ = join.join();
        }
    }
}
fn packet(tx: &SyncSender<Vec<u8>>, message: impl Serialize) -> bool {
    let Ok(mut bytes) = serde_json::to_vec(&message) else {
        return false;
    };
    bytes.push(b'\n');
    !matches!(
        tx.try_send(bytes),
        Err(TrySendError::Full(_) | TrySendError::Disconnected(_))
    )
}
#[derive(Serialize)]
struct Picture {
    #[serde(rename = "type")]
    tag: &'static str,
    frame: Frame,
    controlled: u16,
    initial: bool,
    paused: bool,
    generation: u32,
}
fn issue(w: &mut World, seat: u8, kind: CommandKind) -> Result<Receipt, Reject> {
    let permit = w.seat(seat)?;
    let c = Command {
        route: w.route(),
        seat,
        seq: w
            .last_sequence(seat)?
            .checked_add(1)
            .ok_or(Reject::Capacity)?,
        tick: w.tick(),
        kind,
    };
    w.submit(permit, c)
}
fn run(
    w: &mut World,
    stop: &AtomicBool,
    rx: Receiver<Request>,
    tx: SyncSender<Vec<u8>>,
) -> Vec<u8> {
    let (mut seat, mut mask, mut period) = (0, 0, 1);
    let mut generation = 0u32;
    let mut origin = Instant::now();
    let mut offset = w.tick();
    let start = offset;
    let mut after = [0u64; 2];
    let mut published = 0;
    let mut coalesced = 0;
    let mut dropped = 0u64;
    let mut commands = [0u32; SEATS];
    let mut rejected = 0u32;
    let mut debt = 0u32;
    let mut wall = Duration::ZERO;
    let mut costs = vec![];
    let mut lateness = vec![];
    let mut next_control = w.tick();
    let mut use_decision_clock = false;
    let mut final_sent = false;
    while !stop.load(Ordering::Acquire) {
        let mut first = false;
        let mut changed = false;
        for msg in rx.try_iter().take(128) {
            match msg {
                Request::Start {
                    seat: index,
                    mask: m,
                    period: p,
                    decision_clock,
                } if index < 10 && m < 1024 && (1..=3600).contains(&p) => {
                    if generation == 0 {
                        seat = index;
                        mask = m;
                        period = p;
                        use_decision_clock = decision_clock;
                        generation = 1;
                        origin = Instant::now();
                        w.pause(false);
                    }
                    // A reconnect must also work while paused. Preserve authority,
                    // simulation time, queued input and the original schedule.
                    first = true;
                }
                Request::Action { kind, input }
                    if generation != 0 && mask & (1 << seat) == 0 && !w.paused() =>
                {
                    let result = issue(w, seat, kind);
                    if result.is_ok() {
                        commands[seat as usize] += 1
                    } else {
                        rejected += 1
                    }
                    packet(
                        &tx,
                        json!({"type":"receipt","i":seat,"tick":w.tick(),"input":input,"error":result.err(),"seq":w.last_sequence(seat).unwrap()}),
                    );
                }
                Request::Orders {
                    generation: g,
                    inputs,
                } if g == generation && g > 0 && !w.paused() && inputs.len() <= 256 => {
                    for External { seat: i, kind } in inputs {
                        if i >= 10 || mask & (1 << i) == 0 {
                            rejected += 1;
                            continue;
                        }
                        if issue(w, i, kind).is_ok() {
                            commands[i as usize] += 1
                        } else {
                            rejected += 1
                        }
                    }
                }
                Request::Pause { value } if generation > 0 => {
                    let pause = value.unwrap_or(!w.paused());
                    if pause != w.paused() {
                        if pause {
                            wall += origin.elapsed()
                        }
                        origin = Instant::now();
                        offset = w.tick();
                        w.pause(pause);
                        changed = true;
                    }
                }
                Request::Seat { seat: i, take } if i < 10 && generation > 0 => {
                    let old = seat;
                    seat = i;
                    if take == Some(true) && old != i {
                        let _ = w.transfer(old);
                        let _ = w.transfer(i);
                        mask = 1023 ^ (1 << i);
                        generation += 1;
                    }
                    first = true;
                    next_control = w.tick();
                }
                Request::Hash => {
                    packet(
                        &tx,
                        json!({"type":"hash","hash":hex(w.hash()),"tick":w.tick()}),
                    );
                }
                _ => {
                    rejected += 1;
                    packet(&tx, json!({"type":"invalid","error":"InvalidCommand"}));
                }
            }
        }
        if generation == 0 {
            thread::sleep(Duration::from_millis(2));
            continue;
        }
        let now = Instant::now();
        let due = offset + ((now - origin).as_secs_f64() * HZ as f64) as u32;
        if !w.paused() && !w.done() && !first && due > w.tick() {
            let slack = origin.elapsed().as_secs_f64() - (w.tick() + 1 - offset) as f64 / HZ as f64;
            lateness.push(slack.max(0.));
            debt = debt.max(due - w.tick() - 1);
            let since = Instant::now();
            if let Err(e) = w.step_ticks(1) {
                packet(&tx, json!({"type":"fault","error":e}));
                break;
            }
            costs.push(since.elapsed().as_secs_f64());
            changed = true
        }
        if changed || first {
            let side = Team::of(seat).side();
            let cursor = if first { u64::MAX } else { after[side] };
            let Ok(frame) = w.observe_since(seat, cursor) else {
                break;
            };
            let next = frame.next_event - 1;
            let lost = frame.first_event.saturating_sub(after[side] + 1);
            if packet(
                &tx,
                Picture {
                    tag: "frame",
                    frame,
                    controlled: mask,
                    initial: first,
                    paused: w.paused(),
                    generation,
                },
            ) {
                published += 1;
                after[side] = next;
                if !first {
                    dropped += lost
                }
            } else {
                coalesced += 1
            }
            if mask != 0 && !w.done() && !w.paused() && w.tick() >= next_control {
                let blue = w
                    .team_frame(Team::Blue, mask as u32, u64::MAX)
                    .ok()
                    .flatten();
                let red = w
                    .team_frame(Team::Red, mask as u32, u64::MAX)
                    .ok()
                    .flatten();
                if packet(
                    &tx,
                    json!({"type":"control","generation":generation,"mask":mask,"groups":[blue,red]}),
                ) {
                    next_control = w.tick()
                        + if use_decision_clock {
                            interval(w.tick())
                        } else {
                            period
                        }
                }
            }
        }
        if w.done() && (!final_sent || first) {
            if !final_sent && !w.paused() {
                wall += origin.elapsed()
            }
            final_sent = true;
            packet(
                &tx,
                json!({"type":"end","winner":w.winner(),"tick":w.tick(),"digest":hex(w.hash()),"verified":null}),
            );
        }
        if w.paused() || w.done() {
            thread::sleep(Duration::from_millis(2))
        } else {
            let next = Duration::from_secs_f64((w.tick() + 1 - offset) as f64 / HZ as f64);
            let remaining = next.saturating_sub(origin.elapsed());
            if remaining > Duration::from_micros(350) {
                thread::sleep(
                    (remaining - Duration::from_micros(200)).min(Duration::from_millis(1)),
                )
            } else {
                thread::yield_now()
            }
        }
    }
    if generation > 0 && !w.paused() && !final_sent {
        wall += origin.elapsed()
    }
    let percentile = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        if v.is_empty() {
            return [0.; 4];
        }
        [50usize, 95, 99, 100].map(|n| v[(v.len() * n).div_ceil(100) - 1] * 1000.)
    };
    let report = json!({"pid":std::process::id(),"tick":w.tick(),"elapsed_ticks":w.tick()-start,"playing_seconds":wall.as_secs_f64(),
        "dropped":dropped,"frames":published,"coalesced":coalesced,"commands":commands,"rejected":rejected,"max_backlog":debt,
        "step_ms":percentile(&mut costs),"late_ms":percentile(&mut lateness),"hash":hex(w.hash()),"usage":w.usage(),"winner":w.winner()});
    serde_json::to_vec(&report).unwrap()
}
fn hex(hash: [u8; 32]) -> String {
    hash.iter().map(|v| format!("{v:02x}")).collect()
}
