use sim_core::{CommandKind::*, *};

fn send(
    world: &mut World,
    seat: u8,
    seq: u64,
    tick: u32,
    kind: CommandKind,
) -> Result<Receipt, Reject> {
    let token = world.seat(seat)?;
    world.submit(
        token,
        Command {
            route: world.route(),
            seat,
            seq,
            tick,
            kind,
        },
    )
}

#[test]
fn ten_distinct_seats_and_local_clock() {
    let mut a = World::new(Route::new(11, 1), Config::fixture(53)).unwrap();
    let mut b = World::new(Route::new(12, 1), Config::fixture(53)).unwrap();
    let mut solo = b.clone();
    assert_eq!(a.hash(), b.hash());
    let start = a.observe(0).unwrap().me.pos;
    for seat in 0..10 {
        let origin = a.observe(seat).unwrap().me.pos;
        for w in [&mut a, &mut b, &mut solo] {
            send(
                w,
                seat,
                1,
                0,
                Move(origin + Point::new(500.0, 15.0 * f64::from(seat))),
            )
            .unwrap();
        }
    }
    send(&mut a, 0, 2, 3, Stop).unwrap();
    for w in [&mut a, &mut b, &mut solo] {
        assert_eq!(w.step_ticks(8).unwrap(), 8);
        assert_eq!(w.step_ticks(7).unwrap(), 7);
        assert_eq!(w.tick(), 15);
    }
    assert!(
        (a.observe(0).unwrap().me.pos.x - start.x - a.observe(0).unwrap().me.ms * 3.0 * DT).abs()
            < 1e-6
    );
    assert!(
        (b.observe(0).unwrap().me.pos.x - start.x - a.observe(0).unwrap().me.ms * 15.0 * DT).abs()
            < 1e-6
    );
    for i in 1..10 {
        assert_eq!(a.observe(i).unwrap().me, b.observe(i).unwrap().me);
    }
    let stale = a.seat(0).unwrap();
    let cmd = Command {
        route: a.route(),
        seat: 0,
        seq: 3,
        tick: 16,
        kind: Stop,
    };
    a.reset(Config::fixture(55)).unwrap();
    assert_eq!(a.tick(), 0);
    assert_eq!(a.route(), Route::new(11, 2));
    assert_eq!(a.submit(stale, cmd), Err(Reject::StaleWorld));
    b.step_ticks(45).unwrap();
    solo.step_ticks(45).unwrap();
    assert_eq!(b.hash(), solo.hash());
    assert_eq!(b.tick(), 60);
}

#[test]
fn authorize_before_acceptance_and_reject_duplicates() {
    let mut a = World::new(Route::new(11, 1), Config::fixture(12)).unwrap();
    let b = World::new(Route::new(12, 1), Config::fixture(12)).unwrap();
    let cmd = Command {
        route: a.route(),
        seat: 0,
        seq: 4,
        tick: 0,
        kind: Stop,
    };
    assert_eq!(a.submit(b.seat(0).unwrap(), cmd), Err(Reject::StaleWorld));
    assert_eq!(a.submit(a.seat(5).unwrap(), cmd), Err(Reject::WrongSeat));
    assert_eq!(a.seat(10), Err(Reject::BadSeat));
    a.submit(a.seat(0).unwrap(), cmd).unwrap();
    let h = a.hash();
    assert_eq!(a.submit(a.seat(0).unwrap(), cmd), Err(Reject::Duplicate));
    assert_eq!(a.hash(), h);
    a.step_ticks(1).unwrap();
    assert_eq!(send(&mut a, 0, 5, 0, Stop), Err(Reject::Past));
    assert_eq!(
        send(&mut a, 0, 5, 1, Move(Point::new(f64::NAN, 0.0))),
        Err(Reject::InvalidPoint)
    );
    assert_eq!(
        send(
            &mut a,
            0,
            5,
            1,
            Attack(EntityId {
                slot: 99,
                generation: 1
            })
        ),
        Err(Reject::InvalidTarget)
    );
}
#[test]
fn observation_is_pure_and_hidden_orders_stay_hidden() {
    let mut a = World::new(Route::new(1, 1), Config::fixture(11)).unwrap();
    let mut b = a.clone();
    let enemy = b.observe(5).unwrap().me;
    assert_eq!(
        send(&mut b, 0, 1, 0, Attack(enemy.id)),
        Err(Reject::InvalidTarget)
    );
    send(&mut b, 5, 1, 0, Move(enemy.pos + Point::new(0.0, 100.0))).unwrap();
    send(&mut b, 6, 1, 0, Learn(Slot::W)).unwrap();
    for _ in 0..15 {
        a.step_ticks(1).unwrap();
        b.step_ticks(1).unwrap();
        let before = b.hash();
        let f = b.observe(0).unwrap();
        assert_eq!(f, a.observe(0).unwrap());
        for _ in 0..10 {
            assert_eq!(f, b.observe(0).unwrap());
        }
        assert_eq!(b.hash(), before);
    }
    assert_ne!(a.hash(), b.hash());
}

#[test]
fn checkpoint_includes_future_commands_and_replay() {
    let mut a = World::new(Route::new(1, 1), {
        let mut cfg = Config::fixture(21);
        cfg.roster[0] = Champion::Ashe;
        cfg
    })
    .unwrap();
    let start = a.observe(0).unwrap().me;
    send(&mut a, 0, 1, 2, Buy(1036)).unwrap();
    send(&mut a, 0, 2, 3, Learn(Slot::W)).unwrap();
    send(
        &mut a,
        0,
        3,
        10,
        Cast {
            slot: Slot::W,
            point: start.pos + Point::new(900., 0.),
            target: None,
        },
    )
    .unwrap();
    send(&mut a, 0, 4, 44, Recall).unwrap();
    a.step_ticks(1).unwrap();
    let save = a.snapshot().unwrap();
    let mut b = World::restore(Route::new(17, 3), &save).unwrap();
    assert_eq!(a.hash(), b.hash());
    for _ in 0..80 {
        a.step_ticks(1).unwrap();
        b.step_ticks(1).unwrap();
        assert_eq!(a.hash(), b.hash());
    }
    let hero = a.observe(0).unwrap().me;
    assert!(hero.gold < start.gold);
    assert!(hero.mana < start.mana);
    assert!(hero.recall_until > a.tick());
    let mut corrupt = save;
    let i = corrupt.len() / 2;
    corrupt[i] ^= 1;
    assert!(World::restore(Route::new(3, 1), &corrupt).is_err());
}

#[test]
fn explicit_steps_do_not_drift() {
    let mut w = World::new(Route::new(1, 1), Config::rift(42)).unwrap();
    let mut a = w.clone();
    for _ in 0..250 {
        w.step_ticks(4).unwrap();
    }
    for _ in 0..1000 {
        a.step_ticks(1).unwrap();
    }
    assert_eq!(elapsed_ms(w.tick()), 33_000);
    assert_eq!(w.hash(), a.hash());
}
