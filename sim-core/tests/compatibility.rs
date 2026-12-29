use serde_json::{Value, json};
use sim_core::*;

fn recorded() -> Recorded {
    let route = Route::new(15, 1);
    let mut s = Recorded::new(route, Config::rift(183)).unwrap();
    let permit = s.world().seat(0).unwrap();
    for (seq, kind) in [
        (1, CommandKind::Buy(1036)),
        (2, CommandKind::AttackMove(Point::ZERO)),
    ] {
        s.issue(
            permit,
            Command {
                route,
                seat: 0,
                seq,
                tick: 1,
                kind,
            },
        )
        .unwrap();
    }
    s.step_ticks(1801).unwrap();
    s.issue(
        permit,
        Command {
            route,
            seat: 0,
            seq: 3,
            tick: 1803,
            kind: CommandKind::Stop,
        },
    )
    .unwrap();
    s
}

#[test]
fn new_formats_bind_rules_not_build_or_adapter() {
    let s = recorded();
    let mut v = serde_json::to_value(s.tape()).unwrap();
    assert_eq!(v["version"], 3);
    assert_eq!(v["digest_version"], 2);
    assert_eq!(v["r"], version::R);
    assert_eq!(v["rules_fingerprint"].as_array().unwrap().len(), 32);
    assert_ne!(s.tape().hash, s.world().hash());
    v["a"] = json!(88);
    v["b"] = json!(998);
    let play = |v: Value| {
        serde_json::from_value::<Replay>(v)
            .unwrap()
            .play(Route::new(8, 2))
    };
    let mut replay = play(v.clone()).unwrap();
    let mut restored = World::restore(Route::new(4, 1), &s.world().snapshot().unwrap()).unwrap();
    for _ in 0..5 {
        assert_eq!(replay.hash(), restored.hash());
        replay.step_ticks(1).unwrap();
        restored.step_ticks(1).unwrap();
    }
    for field in ["version", "r", "digest_version"] {
        let mut bad = v.clone();
        bad[field] = json!(99);
        assert!(matches!(play(bad), Err(Reject::WrongVersion)));
    }
    let mut bad = v.clone();
    bad["rules_fingerprint"] = json!(vec![0u8; 32]);
    assert!(matches!(play(bad), Err(Reject::WrongVersion)));
    for field in ["hash", "orders", "until"] {
        let mut bad = v.clone();
        bad[field] = match field {
            "orders" => json!(&s.tape().orders[..2]),
            "hash" => json!(vec![0u8; 32]),
            _ => json!(1802),
        };
        assert!(play(bad).is_err());
    }
}

#[test]
fn ls12_checks_format_rules_and_integrity() {
    let w = World::new(Route::new(1, 1), Config::rift(1)).unwrap();
    let good = w.snapshot().unwrap();
    assert_eq!(&good[..4], b"LS12");
    assert_eq!(&good[4..8], version::R.to_le_bytes());
    let mut previous = good.clone();
    previous[..4].copy_from_slice(b"LS11");
    assert!(World::restore(w.route(), &previous).is_err());
    for i in [3, 4, 8, 39, 40, 71, good.len() - 1] {
        let mut bad = good.clone();
        bad[i] ^= 1;
        assert!(World::restore(w.route(), &bad).is_err());
    }
    for size in [0, 4, 36, 68, 71, 72, good.len() - 1] {
        assert!(World::restore(w.route(), &good[..size]).is_err());
    }
}

#[test]
fn admission_history_matters_even_when_result_is_overwritten() {
    let record = |submitted| {
        let route = Route::new(1, 1);
        let mut s = Recorded::new(route, Config::fixture(91)).unwrap();
        s.step_ticks(submitted).unwrap();
        s.issue(
            s.world().seat(0).unwrap(),
            Command {
                route,
                seat: 0,
                seq: 1,
                tick: 1,
                kind: CommandKind::Stop,
            },
        )
        .unwrap();
        s.step_ticks(2 - submitted).unwrap();
        (s.world().hash(), s.tape().hash)
    };
    let early = record(0);
    let late = record(1);
    assert_eq!(early.0, late.0);
    assert_ne!(early.1, late.1);
}
