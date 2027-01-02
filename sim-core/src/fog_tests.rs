use crate::{state::*, *};
fn start() -> World {
    World::new(Route::new(1, 1), Config::combat_rift(585)).unwrap()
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
fn hidden_ward_is_filtered_even_when_the_raw_handle_is_known() {
    let mut w = start();
    let p = w.s.heroes[5].home;
    send(&mut w, 5, 1, CommandKind::Ward(p)).unwrap();
    w.step_ticks(sec(36)).unwrap();
    let (ward, _) =
        w.s.units
            .iter()
            .find(|(_, u)| u.kind == Kind::Ward)
            .unwrap();
    assert!(w.observe(5).unwrap().units.iter().any(|u| u.id == ward));
    for i in 0..5 {
        let f = w.observe(i).unwrap();
        assert!(
            !f.units
                .iter()
                .any(|u| u.id == ward || u.owner == Some(ward) || u.target == Some(ward))
        );
        assert!(
            !f.events
                .iter()
                .any(|e| e.source == Some(ward) || e.target == Some(ward))
        );
        assert_eq!(
            send(&mut w, i, 1, CommandKind::Attack(ward)),
            Err(Reject::InvalidTarget)
        );
    }
    let saved = w.snapshot().unwrap();
    let z = World::restore(w.route(), &saved).unwrap();
    assert_eq!(w.observe(0), z.observe(0));
}

#[test]
fn rift_both_teams_observe_the_same_recycled_handle() {
    let mut w = start();
    position(&mut w, 0, Point::ZERO);
    position(&mut w, 5, Point::new(40., -40.));
    let mut unit = Unit::blank(Kind::Melee, Team::Red, Point::new(90., -90.), 1000);
    unit.hp = 500.;
    unit.max_hp = 500.;
    let old = w.s.units.insert(unit.clone());
    w.s.units.remove(old).unwrap();
    let current = w.s.units.insert(unit);
    w.rebuild_index();
    assert_eq!(old.slot, current.slot);
    assert_ne!(old.generation, current.generation);
    w.emit(EventKind::Hit, w.actor(0), Some(current), 10.);
    for seat in [0, 5] {
        let frame = w.observe(seat).unwrap();
        assert!(frame.units.iter().any(|u| u.id == current));
        assert_eq!(frame.events.last().unwrap().target, Some(current));
    }
    assert_eq!(
        send(&mut w, 0, 1, CommandKind::Attack(old)),
        Err(Reject::InvalidTarget)
    );
    send(&mut w, 0, 1, CommandKind::Attack(current)).unwrap();
    w.step_ticks(1).unwrap();
    assert_eq!(w.observe(0).unwrap().me.order, Order::Attack(current));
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
    w.step_ticks(sec(2) + 1).unwrap();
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
        kind: Payload::Hawk { trail: 0. },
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
        a.step_ticks(4).unwrap();
        b.step_ticks(4).unwrap();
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
    w.step_ticks(sec(12)).unwrap();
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
fn ultimate_light_only_reports_allied_cooldowns() {
    let mut w = start();
    assert_eq!(w.observe(0).unwrap().ally_ultimate_ready, 0);
    for i in [0, 3, 5, 9] {
        w.s.heroes[i].rank[3] = 1;
    }
    w.s.heroes[0].mana = 0.;
    w.s.heroes[5].ready[3] = 1;
    w.s.heroes[3].ready[3] = 100;
    w.s.heroes[3].runtime.recasts = 1;
    w.s.heroes[3].runtime.recast_ready = 1;
    w.s.heroes[3].runtime.recast_until = 2;
    assert_eq!(w.observe(1).unwrap().ally_ultimate_ready, 1);
    assert_eq!(w.observe(7).unwrap().ally_ultimate_ready, 1 << 9);
    w.step_ticks(1).unwrap();
    assert_eq!(w.observe(1).unwrap().ally_ultimate_ready, 1 | (1 << 3));
    assert_eq!(
        w.observe(7).unwrap().ally_ultimate_ready,
        (1 << 5) | (1 << 9)
    );
    w.step_ticks(1).unwrap();
    assert_eq!(w.observe(1).unwrap().ally_ultimate_ready, 1);
}

#[test]
fn tab_remembers_a_single_visible_tick_without_observer_reads() {
    let mut w = start();
    send(&mut w, 5, 1, CommandKind::Buy(1036)).unwrap();
    w.step_ticks(1).unwrap();
    let unseen = TabInventory {
        champion: Some(Champion::Ezreal),
        items: [0; 6],
    };
    assert_eq!(w.observe(0).unwrap().tab[5], unseen);
    assert_eq!(w.observe(9).unwrap().tab[5].items[0], 1036);
    position(&mut w, 0, Point::ZERO);
    position(&mut w, 5, Point::new(100., 0.));
    w.step_ticks(1).unwrap();
    // No observation was requested during this one tick of shared vision.
    position(&mut w, 5, rift().geo.spawns[1]);
    send(&mut w, 5, 2, CommandKind::Sell(0)).unwrap();
    w.step_ticks(1).unwrap();
    let hash = w.hash();
    let tab = w.observe(4).unwrap().tab;
    assert_eq!(tab[5].champion, Some(Champion::Ezreal));
    assert_eq!(tab[5].items, [1036, 0, 0, 0, 0, 0]);
    assert_eq!(w.observe(0).unwrap().tab, tab);
    assert_eq!(w.observe(5).unwrap().tab[5].items, [0; 6]);
    assert_eq!(hash, w.hash());
    let saved = w.snapshot().unwrap();
    w = World::restore(w.route(), &saved).unwrap();
    assert_eq!(w.observe(0).unwrap().tab, tab);
    position(&mut w, 5, Point::new(100., 0.));
    w.step_ticks(1).unwrap();
    assert_eq!(w.observe(0).unwrap().tab[5].items, [0; 6]);
    w.reset(Config::combat_rift(586)).unwrap();
    assert_eq!(w.observe(0).unwrap().tab[5], unseen);
}

#[test]
fn visible_death_clears_position_but_keeps_tab_inventory() {
    let mut w = start();
    send(&mut w, 5, 1, CommandKind::Buy(1036)).unwrap();
    w.step_ticks(1).unwrap();
    position(&mut w, 0, Point::ZERO);
    position(&mut w, 5, Point::new(100., 0.));
    w.step_ticks(1).unwrap();
    w.settle(vec![crate::combat::Impact::basic(
        w.actor(0),
        w.actor(5),
        10000.,
    )])
    .unwrap();
    let view = w.observe(0).unwrap();
    assert!(!w.s.units[w.actor(5)].alive());
    assert!(!view.last_seen.iter().any(|g| g.seat == 5));
    assert_eq!(view.tab[5].items[0], 1036);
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
    w.step_ticks(sec(18)).unwrap();
    assert_eq!(w.observe(0).unwrap().me.ms, base);
    position(&mut w, 0, Point::ZERO);
    w.s.units[id].order = Order::Idle;
    send(&mut w, 0, 2, CommandKind::Move(Point::new(450., -0.1))).unwrap();
    w.step_ticks(sec(1)).unwrap();
    assert!((w.s.units[id].pos.len() - base * seconds(sec(1))).abs() < 0.001);
    w.step_ticks(sec(1)).unwrap();
    send(&mut w, 0, 3, CommandKind::Recall).unwrap();
    w.step_ticks(ms(w.rules.general.recall_ms) + 2).unwrap();
    assert!(w.observe(0).unwrap().me.ms > 500.);
    let home = w.s.heroes[0].home;
    position(&mut w, 5, home);
    w.settle(vec![crate::combat::Impact::basic(foe, id, 60.)])
        .unwrap();
    assert_eq!(w.observe(0).unwrap().me.ms, base)
}

mod crowd;
