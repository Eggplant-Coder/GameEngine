use super::*;

fn rows(masks: &[u32]) -> Vec<Output> {
    masks
        .iter()
        .enumerate()
        .map(|(i, &mask)| {
            let key = Route::new(i as u32 + 1, 1);
            let mut w = World::new(key, Config::rift(7800 + i as u64)).unwrap();
            let t = Task {
                key,
                tick: 0,
                steps: 4,
                mask,
                first: 0,
                commands: 0,
                after: [0; 2],
            };
            let mut out = perform(&mut w, t, &[], 9, false);
            out[RESULTS][40..56].fill(0);
            out
        })
        .collect()
}

#[test]
fn direct_into_reused_packet_matches_reference() {
    let mut buf = Vec::new();
    for masks in [vec![1023; 32], vec![0], vec![31, 992, 1023], vec![1023; 42]] {
        let mut inputs = rows(&masks);
        let old = buf.capacity();
        let ptr = buf.as_ptr();
        let mut slow = Output::default();
        for mut input in rows(&masks) {
            let mixed = slow[META_TEAMS]
                .chunks_exact(stride(META_TEAMS))
                .map(|team| u32_at(team, 4))
                .sum::<u32>();
            for team in input[META_TEAMS].chunks_exact_mut(stride(META_TEAMS)) {
                for (at, count) in [
                    (UNIT_START, mixed),
                    (SHOT_START, slow.count(SHOT_VALUES)),
                    (AREA_START, slow.count(AREA_VALUES)),
                    (EVENT_START, slow.count(EVENTS)),
                    (DEATH_START, slow.count(META_DEATHS)),
                    (GHOST_START, slow.count(GHOSTS)),
                    (LIVE_START, slow.count(UNIT_VALUES)),
                    (INACTIVE_START, slow.count(INACTIVE)),
                ] {
                    let start = u32_at(team, at) + count;
                    team[at..at + 4].copy_from_slice(&start.to_le_bytes());
                }
            }
            for (dst, src) in slow.tables.iter_mut().zip(input.tables) {
                dst.extend(src)
            }
        }
        assemble(&mut buf, &mut inputs, 9, 56, 0, MAX_BYTES).unwrap();
        let p = decode(&buf).unwrap();
        slow[MERGE].extend_from_slice(p.section(MERGE).unwrap());
        assert_eq!(slow.finish(9, 56, masks.len()).unwrap(), buf);
        if old >= buf.len() {
            assert_eq!(ptr, buf.as_ptr());
            assert_eq!(old, buf.capacity());
        }
    }
}

#[test]
fn overflow_preserves_every_result_and_receipt() {
    let mut inputs = rows(&[1023, 1023]);
    inputs[0][RECEIPTS].resize(stride(RECEIPTS), 0);
    inputs[0][RESULTS][32..36].copy_from_slice(&1u32.to_le_bytes());
    let mut buf = Vec::new();
    assemble(&mut buf, &mut inputs, 9, 73, 0, 512).unwrap();
    let p = decode(&buf).unwrap();
    assert_eq!(p.count, 2);
    assert_eq!(p.rows(RECEIPTS).len(), 1);
    assert_eq!(p.rows(HEROES).len(), 0);
    assert_eq!(u64_at(p.section(MERGE).unwrap(), 48), 1);
    for r in p.rows(RESULTS) {
        assert_eq!(u32_at(r, 8), 4);
        assert_eq!(u32_at(r, 12), 4);
        assert_eq!(u32_at(r, 20), 0);
    }
}

fn step_bytes(id: u64, tasks: &[(Route, u32, u32)]) -> Vec<u8> {
    let mut data = Vec::new();
    for &(k, tick, mask) in tasks {
        for v in [k.match_id, k.generation, tick, 4, mask, 0, 0, 0, 0, 0, 0] {
            data.extend_from_slice(&v.to_le_bytes());
        }
    }
    build(9, id, tasks.len(), 0, &[(TASKS, &data)]).unwrap()
}

#[test]
fn write_failure_stops_the_pipe_after_one_commit() {
    struct Fail(bool);
    impl Write for Fail {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.0 {
                Err(io::ErrorKind::BrokenPipe.into())
            } else {
                Ok(buf.len())
            }
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }
    for fail_write in [true, false] {
        let mut service = Service::new(1).unwrap();
        let k = service.scheduler.host.create(Config::rift(801)).unwrap();
        let mut input = step_bytes(91, &[(k, 0, 1023)]);
        input.extend(step_bytes(92, &[(k, 4, 1023)]));
        let e = serve_io(&mut service, &input[..], Fail(fail_write)).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::BrokenPipe);
        assert_eq!(service.scheduler.host.world(k).unwrap().tick(), 4);
        assert_eq!(service.reuse.capacity(), 0);
    }
}

#[test]
fn partial_and_status_only_native_tasks_can_share_a_request() {
    let mut service = Service::new(2).unwrap();
    let a = service.scheduler.host.create(Config::rift(7501)).unwrap();
    let b = service.scheduler.host.create(Config::rift(7502)).unwrap();
    let c = service.scheduler.host.create(Config::rift(7503)).unwrap();
    let reply = service.call(&step_bytes(2, &[(c, 0, 0), (b, 0, 31), (a, 0, 0)]));
    let p = decode(&reply).unwrap();
    assert_eq!(p.rows(META_TEAMS).len(), 6);
    assert_eq!(p.rows(HEROES).len(), 60);
    assert_eq!(
        p.rows(RESULTS)
            .map(|row| u32_at(row, 20))
            .collect::<Vec<_>>(),
        [0, 31, 0]
    );
    assert!(p.rows(HEROES).take(20).flatten().all(|v| *v == 0));
    assert!(p.rows(HEROES).skip(20).take(10).flatten().any(|v| *v != 0));
    assert!(p.rows(HEROES).skip(30).flatten().all(|v| *v == 0));
}
