use crate::{state::*, *};
fn start() -> World {
    World::new(Route::new(1, 1), Config::rift(585)).unwrap()
}
fn position(w: &mut World, i: u8, p: Point) {
    let id = w.actor(i);
    let u = &mut w.s.units[id];
    u.pos = p;
    u.previous = p;
    w.rebuild_index()
}
fn send(w: &mut World, i: u8, n: u64, kind: CommandKind) -> Result<Receipt, Reject> {
    w.submit(
        w.seat(i).unwrap(),
        Command {
            route: w.route(),
            seat: i,
            tick: w.tick(),
            seq: n,
            kind,
        },
    )
}
#[test]
fn hidden_ward_never_changes_opponent_ids_or_counts() {
    let mut w = start();
    let mut b = w.clone();
    let p = w.s.heroes[5].home;
    send(&mut w, 5, 1, CommandKind::Ward(p)).unwrap();
    for a in [&mut w, &mut b] {
        a.step_ticks(60 * 36).unwrap();
    }
    assert_eq!(w.summary().wards, 1);
    assert_ne!(b.hash(), w.hash());
    for i in 0..5 {
        assert_eq!(w.observe(i), b.observe(i))
    }
    let saved = w.snapshot().unwrap();
    let z = World::restore(w.route(), &saved).unwrap();
    assert_eq!(w.observe(0), z.observe(0));
}
#[test]
fn last_seen_does_not_follow_hidden_units() {
    let mut w = start();
    let p = Point::ZERO;
    position(&mut w, 0, p);
    let q = Point::new(170., -170.);
    position(&mut w, 5, q);
    w.step_ticks(1).unwrap();
    let i = w.actor(5);
    let prev = w.observe(0).unwrap();
    assert!(prev.units.iter().any(|u| u.id == i && u.attackable));
    position(&mut w, 5, rift().geo.spawns[1]);
    send(&mut w, 5, 1, CommandKind::Learn(Slot::W)).unwrap();
    w.step_ticks(40).unwrap();
    let frame = w.observe(0).unwrap();
    assert!(!frame.units.iter().any(|v| v.id == i));
    let info = frame.last_seen.iter().find(|o| o.seat == 5).unwrap();
    assert_eq!(info.pos, q);
    assert_eq!(info.tick, 1);
    assert_eq!(prev.next_event, frame.next_event);
    assert_eq!(
        send(&mut w, 0, 1, CommandKind::Attack(i)),
        Err(Reject::InvalidTarget)
    );
    position(&mut w, 5, q);
    w.step_ticks(1).unwrap();
    let visible = w.observe(0).unwrap();
    assert!(!visible.last_seen.iter().any(|o| o.seat == 5));
    assert!(
        !visible
            .events
            .iter()
            .any(|e| e.kind == EventKind::Learned(Slot::W))
    );
}
#[test]
fn brush_attack_reveals_for_a_finite_interval() {
    let mut w = start();
    let nav = rift();
    let (a, b) = (0..295 * 296)
        .find_map(|i| {
            let a = nav.center(i);
            let b = a + Point::new(50., 0.);
            (a.len() < 4300.
                && nav.brush(a)
                && !nav.brush(b)
                && nav.sight(a, b)
                && !nav.sight(b, a)
                && nav.walkable(a, 35., Team::Red)
                && nav.walkable(b, 35., Team::Blue))
            .then_some((a, b))
        })
        .unwrap();
    position(&mut w, 5, a);
    position(&mut w, 0, b);
    let enemy = w.actor(5);
    let seen = |w: &World| w.observe(0).unwrap().units.iter().any(|u| u.id == enemy);
    assert!(!seen(&w));
    let victim = w.actor(0);
    send(&mut w, 5, 1, CommandKind::Attack(victim)).unwrap();
    w.step_ticks(30).unwrap();
    assert!(seen(&w));
    send(&mut w, 5, 2, CommandKind::Stop).unwrap();
    w.step_ticks(2 * HZ + 1).unwrap();
    assert!(!seen(&w));
}
#[test]
fn shots_and_cooldowns_have_filtered_owners() {
    let mut w = start();
    position(&mut w, 0, Point::ZERO);
    let caster = w.actor(5);
    let unit = &w.s.units[caster];
    let shot = Shot {
        owner: caster,
        team: Team::Red,
        pos: unit.pos,
        dir: Point::new(1., 0.),
        left: 2000.,
        speed: 111.,
        radius: 20.,
        damage: 10.,
        kind: Payload::Volley { cast: 7 },
    };
    w.s.shots.push(shot.clone());
    w.s.shots.push(Shot {
        pos: Point::new(250., -250.),
        ..shot
    });
    let hash = w.hash();
    let frame = w.observe(0).unwrap();
    assert_eq!(w.hash(), hash);
    assert!(frame.me.actions.learn[1]);
    assert!(!frame.me.actions.cast[1]);
    assert_eq!(frame.projectiles.len(), 1);
    assert_eq!(frame.projectiles[0].owner, None);
    send(&mut w, 0, 1, CommandKind::Learn(Slot::W)).unwrap();
    w.step_ticks(1).unwrap();
    assert!(w.observe(0).unwrap().me.actions.cast[1])
}

#[test]
fn advancing_past_an_idle_ally_obeys_pathing_radius() {
    let mut w = start();
    let source = Point::new(-250., 250.);
    let destination = Point::new(250., -250.);
    position(&mut w, 0, source);
    position(&mut w, 1, Point::ZERO);
    let a = w.actor(0);
    let b = w.actor(1);
    let radius = w.s.units[a].path_radius + w.s.units[b].path_radius;
    send(&mut w, 0, 1, CommandKind::Move(destination)).unwrap();
    let mut closest = f64::INFINITY;
    for _ in 0..200 {
        w.step_ticks(1).unwrap();
        let p = w.s.units[a].pos;
        closest = closest.min(p.distance(w.s.units[b].pos));
        assert!(rift().walkable(p, w.s.units[a].path_radius, Team::Blue))
    }
    assert!(
        closest >= radius - 0.01,
        "closest {closest} expected {radius}"
    );
    assert_eq!(w.s.units[b].pos, Point::ZERO);
    assert!(w.s.units[a].pos.distance(destination) < 0.1);
}

#[test]
fn repeated_attack_move_is_idempotent_during_windup() {
    let mut a = start();
    position(&mut a, 0, Point::ZERO);
    position(&mut a, 5, Point::new(420., -420.));
    let mut b = a.clone();
    let attack = CommandKind::AttackMove(Point::new(1700., -1750.));
    send(&mut a, 0, 1, attack).unwrap();
    for i in 1..=32 {
        send(&mut b, 0, i, attack).unwrap();
        a.step_decision().unwrap();
        b.step_decision().unwrap();
    }
    let foe = a.actor(5);
    let hits = |w: &World| {
        w.observe(0)
            .unwrap()
            .events
            .iter()
            .filter_map(|e| (e.kind == EventKind::Hit && e.target == Some(foe)).then_some(e.tick))
            .collect::<Vec<_>>()
    };
    assert!(hits(&a).len() >= 2);
    assert_eq!(hits(&a), hits(&b));
    assert_eq!(a.s.units[foe].hp, b.s.units[foe].hp)
}

// Source fixture: seed 7001, first order from each supplied blue controller.
#[test]
fn opening_bottleneck_two_bound_for_top_and_blue() {
    let mut w = start();
    let route = [
        (-3954., 5836.),
        (-5917., 3828.),
        (-3603.511474609375, -476.05419921875),
        (-4473., 3951.),
        (-3954., 5836.),
    ];
    for (i, (x, y)) in route.into_iter().enumerate() {
        send(&mut w, i as u8, 1, CommandKind::Move(Point::new(x, y))).unwrap();
    }
    w.step_ticks(12 * HZ).unwrap();
    for i in [1, 2] {
        let u = &w.s.units[w.actor(i)];
        assert!(
            u.pos.distance(w.s.heroes[i as usize].home) > 2700.,
            "seat {i} {:?} {:?} next {}",
            u.pos,
            u.path.points,
            u.path.next
        );
    }
}

#[test]
fn only_observed_heroes_publish_item_and_attack_data() {
    let mut w = start();
    send(&mut w, 5, 1, CommandKind::Buy(1036)).unwrap();
    w.step_ticks(1).unwrap();
    assert!(
        !w.observe(0)
            .unwrap()
            .units
            .iter()
            .any(|u| u.seat == Some(5))
    );
    position(&mut w, 0, Point::ZERO);
    position(&mut w, 5, Point::new(100., 0.));
    w.step_ticks(1).unwrap();
    let snapshot = w.observe(0).unwrap();
    let visible = snapshot.units.iter().find(|u| u.seat == Some(5)).unwrap();
    assert_eq!(visible.score.unwrap().items[0], 1036);
    assert!(visible.ad >= 65.);
    position(&mut w, 5, rift().geo.spawns[1]);
    w.step_ticks(1).unwrap();
    let view = w.observe(0).unwrap();
    assert!(!view.units.iter().any(|u| u.seat == Some(5)));
    assert_eq!(view.last_seen.iter().find(|v| v.seat == 5).unwrap().tick, 2)
}

#[test]
fn moving_speed_opener_recall_and_combat_lock() {
    let mut w = start();
    let id = w.actor(0);
    let foe = w.actor(5);
    let base = w.s.units[id].ms;
    assert_eq!(base, 325.);
    assert_eq!(w.observe(0).unwrap().me.ms, 676.875);
    send(&mut w, 0, 1, CommandKind::Move(Point::ZERO)).unwrap();
    w.step_ticks(18 * HZ).unwrap();
    assert_eq!(w.observe(0).unwrap().me.ms, base);
    position(&mut w, 0, Point::ZERO);
    w.s.units[id].order = Order::Idle;
    send(&mut w, 0, 2, CommandKind::Move(Point::new(330., -0.1))).unwrap();
    w.step_ticks(HZ).unwrap();
    assert!((w.s.units[id].pos.len() - base).abs() < 0.001);
    w.step_ticks(HZ).unwrap();
    send(&mut w, 0, 3, CommandKind::Recall).unwrap();
    w.step_ticks(w.rules.general.recall_ticks + 2).unwrap();
    assert!(w.observe(0).unwrap().me.ms > 500.);
    let home = w.s.heroes[0].home;
    position(&mut w, 5, home);
    w.settle(vec![crate::combat::Impact::basic(foe, id, 60.)])
        .unwrap();
    assert_eq!(w.observe(0).unwrap().me.ms, base)
}
