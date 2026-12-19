use sim_core::*;

fn cmd(route: Route, seat: u8, seq: u64, tick: u32, kind: CommandKind) -> Command {
    Command {
        route,
        seat,
        seq,
        tick,
        kind,
    }
}
#[test]
fn host_can_pause_reassign_fork_close_and_reuse() {
    let mut host = MatchHost::new();
    let a = host.create(Config::fixture(9)).unwrap();
    let b = host.create(Config::fixture(9)).unwrap();
    assert_eq!(host.len(), 2);
    let p = host.world(a).unwrap().seat(0).unwrap();
    host.world_mut(a)
        .unwrap()
        .submit(p, cmd(a, 0, 1, 5, CommandKind::Move(Point::ZERO)))
        .unwrap();
    host.world_mut(a).unwrap().transfer(0).unwrap();
    assert_eq!(
        host.world_mut(a)
            .unwrap()
            .submit(p, cmd(a, 0, 2, 1, CommandKind::Stop)),
        Err(Reject::WrongSeat)
    );
    let initial = host.world(a).unwrap().observe(0).unwrap().me.pos;
    host.world_mut(a).unwrap().pause(true);
    assert_eq!(
        host.world_mut(a).unwrap().step_ticks(1),
        Err(Reject::Paused)
    );
    host.world_mut(b).unwrap().step_ticks(30).unwrap();
    host.world_mut(a).unwrap().pause(false);
    host.world_mut(a).unwrap().step_ticks(30).unwrap();
    assert_eq!(host.world(a).unwrap().observe(0).unwrap().me.pos, initial);
    let branch = host.fork(a).unwrap();
    assert_ne!(branch, a);
    assert_eq!(
        host.world(a).unwrap().hash(),
        host.world(branch).unwrap().hash()
    );
    host.world_mut(branch).unwrap().step_ticks(2).unwrap();
    assert_eq!(host.world(a).unwrap().tick(), 30);
    host.close(a).unwrap();
    assert_eq!(host.close(a), Err(Reject::StaleWorld));
    let c = host.create(Config::fixture(9)).unwrap();
    assert_ne!(c, a);
    assert!(host.world(a).is_err());
    let before = host.world(b).unwrap().hash();
    let c = host.reset(c, Config::fixture(10)).unwrap();
    assert_eq!(host.world(c).unwrap().tick(), 0);
    assert_eq!(host.world(b).unwrap().hash(), before);
}
#[test]
fn playback_records_only_accepted_inputs_in_time_order() {
    let route = Route::new(9, 1);
    let mut session = Recorded::new(route, Config::fixture(89)).unwrap();
    let permit = session.world().seat(0).unwrap();
    let first = cmd(route, 0, 1, 0, CommandKind::Buy(1036));
    session.issue(permit, first).unwrap();
    assert_eq!(session.issue(permit, first), Err(Reject::Duplicate));
    session
        .issue(permit, cmd(route, 0, 2, 10, CommandKind::Move(Point::ZERO)))
        .unwrap();
    session.step_ticks(17).unwrap();
    session
        .issue(permit, cmd(route, 0, 3, 19, CommandKind::Stop))
        .unwrap();
    session.step_ticks(100).unwrap();
    let tape = session.tape();
    assert_eq!(tape.orders.len(), 3);
    let bytes = serde_json::to_vec(&tape).unwrap();
    let tape: Replay = serde_json::from_slice(&bytes).unwrap();
    let b = tape.play(Route::new(8, 3)).unwrap();
    assert_eq!(session.world().hash(), b.hash());
    let mut corrupt = tape;
    corrupt.orders[0].kind = CommandKind::Hold;
    assert!(corrupt.play(route).is_err());
}
#[test]
fn orders_at_boundary_and_real_termination() {
    let route = Route::new(7, 1);
    let mut config = Config::fixture(52);
    config.limit = 13;
    let mut world = World::new(route, config).unwrap();
    let p = world.seat(1).unwrap();
    assert_eq!(world.step_lockstep(&[], 0x3ff), Err(Reject::MissingInput));
    assert_eq!(world.tick(), 0);
    assert_eq!(
        world.step_lockstep(&[(p, cmd(route, 1, 1, 0, CommandKind::Hold))], 2),
        Ok(8)
    );
    assert_eq!(world.step_decision(), Ok(5));
    assert!(world.truncated());
    let h = world.hash();
    assert_eq!(world.step_decision(), Ok(0));
    assert_eq!(h, world.hash());
}
#[test]
fn attacks_reach_other_seats_and_hidden_target_drops() {
    let route = Route::new(5, 1);
    let mut w = World::new(route, Config::fixture(22)).unwrap();
    for s in [0, 5] {
        let p = w.seat(s).unwrap();
        w.submit(
            p,
            cmd(
                route,
                s,
                1,
                0,
                CommandKind::Move(Point::new(if s == 0 { -175. } else { 175. }, -440.)),
            ),
        )
        .unwrap();
    }
    w.step_ticks(420).unwrap();
    let victim = w.observe(5).unwrap().me;
    w.submit(
        w.seat(0).unwrap(),
        cmd(route, 0, 2, 420, CommandKind::Attack(victim.id)),
    )
    .unwrap();
    w.step_ticks(35).unwrap();
    assert!(w.observe(5).unwrap().me.hp < victim.hp);
    let dest = Point::new(2800., -440.);
    for s in [0, 5] {
        let kind = if s == 5 {
            CommandKind::Move(dest)
        } else {
            CommandKind::Stop
        };
        w.submit(w.seat(s).unwrap(), cmd(route, s, 3, 455, kind))
            .unwrap();
    }
    w.step_ticks(350).unwrap();
    assert!(
        !w.observe(0)
            .unwrap()
            .units
            .iter()
            .any(|u| u.id == victim.id)
    );
    assert_eq!(
        w.submit(
            w.seat(0).unwrap(),
            cmd(route, 0, 4, w.tick(), CommandKind::Attack(victim.id))
        ),
        Err(Reject::InvalidTarget)
    );
}
