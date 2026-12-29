use sim_core::*;
use sim_host::audit::{Tape, verify};

#[test]
fn primary_and_restored_state_agree_with_checkpoint() {
    let input = Input {
        submitted: 0,
        tick: 0,
        seat: 1,
        seq: 1,
        kind: CommandKind::Move(Point::ZERO),
    };
    let mut pilot = Recorded::new(Route::new(1, 1), Config::rift(731)).unwrap();
    let w = pilot.world();
    pilot
        .issue(
            w.seat(1).unwrap(),
            Command {
                route: w.route(),
                seat: 1,
                tick: 0,
                seq: 1,
                kind: input.kind,
            },
        )
        .unwrap();
    pilot.step_ticks(4200).unwrap();
    let hash = pilot
        .tape()
        .hash
        .iter()
        .map(|k| format!("{k:02x}"))
        .collect::<String>();
    let mut spec = Tape {
        seed: 731,
        commands: vec![input],
        checks: vec![],
        until: 4200,
        expected: Some(hash),
        winner: None,
        version: 3,
        r: Some(version::R),
        rules_fingerprint: Some(version::FINGERPRINT),
        digest_version: Some(version::DIGEST),
        map: Some(MapKind::Rift),
        limit: Some(HOUR_TICKS),
        roster: Some(DEFAULT_ROSTER),
    };
    let mut w = World::new(Route::new(4, 1), Config::rift(731)).unwrap();
    let r = verify(&mut w, &spec).unwrap();
    assert_eq!(r["replay_equal"], true);
    assert_eq!(r["tick"], 4200);
    spec.expected = None;
    w.reset(Config::rift(731)).unwrap();
    assert!(verify(&mut w, &spec).is_err());
    assert_eq!(w.tick(), 0);
    spec.expected = Some("00".repeat(32));
    w.reset(Config::rift(731)).unwrap();
    assert!(verify(&mut w, &spec).is_err());
}
