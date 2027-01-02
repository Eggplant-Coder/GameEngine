use super::*;

mod attack;

// Top lane in match 3510402581. These two were Move orders, not attacks.
#[test]
fn darius_can_approach_an_occupied_edge_without_walking_through_the_wave() {
    let (mut w, hero, pack) = caster_pack(
        Team::Red,
        &[
            Point::new(-4536.688076772476, -5785.186431746496),
            Point::new(-4539.6778041222315, -5713.761476817395),
            Point::new(-4467.8259285409695, -5717.561161570177),
        ],
    );
    let origin = Point::new(-4501.760196896084, -5665.032129346226);
    let dest = Point::new(-4501.863246496766, -5773.915357345099);
    position(&mut w, 6, origin);
    w.break_travel(hero);
    send(&mut w, 6, 1, CommandKind::Move(dest)).unwrap();
    let mut previous = origin;
    for _ in 0..sec(2) {
        let budget = w.s.units[hero].moving_speed(w.tick()) * DT;
        w.step_ticks(1).unwrap();
        let u = &w.s.units[hero];
        assert!(u.pos.distance(previous) <= budget + 1e-5);
        assert!(rift().clear(previous, u.pos, u.path_radius, u.team));
        for &id in &pack {
            let other = &w.s.units[id];
            assert!(u.pos.distance(other.pos) >= u.path_radius + other.path_radius - 0.01);
        }
        previous = u.pos;
    }
    assert!(previous.distance(dest) < 45., "{previous:?}");
    w.step_ticks(15).unwrap();
    assert!(w.s.units[hero].pos.distance(previous) < 0.1);
    for &id in &pack {
        w.s.units[id].hp = 0.;
    }
    w.step_ticks(15).unwrap();
    assert_eq!(w.s.units[hero].pos, dest);
}

#[test]
fn garen_waits_in_a_fully_closed_pocket_then_takes_the_opening() {
    let (mut w, _, pack) = caster_pack(
        Team::Red,
        &[
            Point::new(-4124.123095540831, -5960.749374345748),
            Point::new(-4169.642042243495, -5867.268743689422),
            Point::new(-4037.4506255052324, -5868.311869707601),
        ],
    );
    for &id in &pack {
        w.s.units[id].kind = Kind::Melee;
    }
    w.s.units[pack[0]].team = Team::Blue;
    let origin = Point::new(-4103.745266019779, -5893.004044928606);
    let dest = Point::new(-2902.367026539884, -6173.570829278316);
    position(&mut w, 1, origin);
    let hero = w.actor(1);
    w.break_travel(hero);
    send(&mut w, 1, 1, CommandKind::Move(dest)).unwrap();
    w.step_ticks(8).unwrap();
    assert!(w.s.units[hero].pos.distance(origin) < 0.1);
    w.s.units[pack[0]].hp = 0.;
    let mut previous = origin;
    for _ in 0..sec(1) {
        let budget = w.s.units[hero].moving_speed(w.tick()) * DT;
        w.step_ticks(1).unwrap();
        let u = &w.s.units[hero];
        assert!(u.pos.distance(previous) <= budget + 1e-5);
        for &id in &pack[1..] {
            let other = &w.s.units[id];
            assert!(u.pos.distance(other.pos) >= u.path_radius + other.path_radius - 0.01);
        }
        previous = u.pos;
    }
    assert!(
        previous.distance(dest) < origin.distance(dest) - 150.,
        "{previous:?}"
    );
}

// Casters holding their firing positions. Use real path radii, no movement
// script, so only the hero's movement and the contact solver can move them.
fn caster_pack(team: Team, offsets: &[Point]) -> (World, EntityId, Vec<EntityId>) {
    let mut w = start();
    position(&mut w, 6, Point::new(-250., 0.));
    let hero = w.actor(6);
    let mut pack = Vec::new();
    for &p in offsets {
        let stats = &w.rules.lane.minions[1];
        w.s.serial += 1;
        let mut u = Unit::blank(Kind::Caster, team, p, w.s.serial);
        u.path_radius = stats.path_radius;
        u.radius = stats.radius;
        u.hp = stats.hp;
        u.max_hp = stats.hp;
        u.ms = w.rules.lane.speed;
        u.previous = p;
        pack.push(w.s.units.insert(u));
    }
    w.rebuild_index();
    (w, hero, pack)
}

#[test]
fn champion_rounds_packed_casters_without_jumping() {
    let dest = Point::new(250., 0.);
    let mut failures = vec![];
    for team in [Team::Red, Team::Blue] {
        for (front, side) in [
            (0., 0.),
            (63., 0.),
            (-63., 0.),
            (0., 34.),
            (0., -34.),
            (60., 17.),
        ] {
            let points = [
                Point::new(0., side),
                Point::new(front, side - 72.),
                Point::new(front, side + 72.),
            ];
            let (mut w, hero, pack) = caster_pack(team, &points);
            send(&mut w, 6, 1, CommandKind::Move(dest)).unwrap();
            let mut last = Point::ZERO;
            let mut peak = 0f64;
            let mut flips = 0;
            let mut deepest = 0f64;
            for _ in 0..120 {
                let pre = w.s.units[hero].pos;
                let budget = w.s.units[hero].moving_speed(w.tick()) * DT;
                w.step_ticks(1).unwrap();
                let u = &w.s.units[hero];
                let delta = u.pos - pre;
                peak = peak.max(delta.len() / budget);
                if last.len() > 0.5 && delta.len() > 0.5 && last.unit().dot(delta.unit()) < -0.7 {
                    flips += 1;
                }
                last = delta;
                for &id in &pack {
                    let other = &w.s.units[id];
                    deepest =
                        deepest.max(u.path_radius + other.path_radius - u.pos.distance(other.pos));
                }
            }
            let left = w.s.units[hero].pos.distance(dest);
            if left > 0.1 || peak > 1.0001 || flips > 1 || deepest > 0.05 {
                failures.push(format!("{team:?} {front}/{side} left={left:.1} peak={peak:.3}x flips={flips} penetration={deepest:.2}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn champion_leaves_a_caster_pocket_on_the_top_lane() {
    let lane = rift().geo.paths[0][10];
    let dir = (rift().geo.paths[0][9] - lane).unit();
    for spacing in [72., 96., 118.] {
        let positions = [
            lane - dir.perp() * spacing,
            lane,
            lane + dir.perp() * spacing,
        ];
        let (mut w, hero, pack) = caster_pack(Team::Red, &positions);
        w.s.heroes[6].level = 5;
        w.refresh_stats(6);
        w.break_travel(hero);
        // Approach the notch between two nearly touching casters after
        // spending a tick near the front edge, as when changing direction.
        let goal = lane + dir * 310.;
        let gap = w.s.units[hero].path_radius + w.s.units[pack[0]].path_radius;
        let depth = (gap * gap - (spacing * 0.5).powi(2)).sqrt();
        position(
            &mut w,
            6,
            lane - dir * (depth + 0.01) + dir.perp() * (spacing * 0.5),
        );
        send(&mut w, 6, 1, CommandKind::Move(goal)).unwrap();
        let mut old = w.s.units[hero].pos;
        for _ in 0..100 {
            let speed = w.s.units[hero].moving_speed(w.tick()) * DT;
            w.step_ticks(1).unwrap();
            let p = w.s.units[hero].pos;
            assert!(old.distance(p) <= speed + 1e-5);
            assert!(rift().clear(old, p, w.s.units[hero].path_radius, Team::Red));
            for &id in &pack {
                assert!(p.distance(w.s.units[id].pos) >= gap - 0.01);
            }
            old = p;
        }
        assert!(old.distance(goal) < 0.1, "{spacing} {old:?} {goal:?}");
    }
}

#[test]
fn blocked_move_settles_then_resumes_when_a_caster_leaves() {
    let (mut w, hero, pack) = caster_pack(Team::Red, &[Point::ZERO]);
    send(&mut w, 6, 1, CommandKind::Move(Point::ZERO)).unwrap();
    w.step_ticks(45).unwrap();
    let stop = w.s.units[hero].pos;
    assert!(
        (stop.len() - w.s.units[hero].path_radius - w.s.units[pack[0]].path_radius).abs() < 0.01
    );
    w.step_ticks(15).unwrap();
    assert!(w.s.units[hero].pos.distance(stop) < 1e-6);
    w.s.units[pack[0]].hp = 0.;
    w.step_ticks(20).unwrap();
    assert_eq!(w.s.units[hero].pos, Point::ZERO);
}

#[test]
fn walking_against_marching_casters_keeps_a_single_step_budget() {
    let (mut w, hero, pack) = caster_pack(
        Team::Blue,
        &[
            Point::new(200., -72.),
            Point::new(200., 0.),
            Point::new(200., 72.),
        ],
    );
    let dest = Point::new(370., 0.);
    w.s.units[hero].order = Order::Move(dest);
    let mut peak = 0f64;
    for _ in 0..100 {
        let pos = w.s.units[hero].pos;
        let step = w.s.units[hero].moving_speed(w.tick()) * DT;
        w.movement();
        for &id in &pack {
            let p = w.s.units[id].pos;
            w.walk(id, p - Point::new(100., 0.));
        }
        w.separate();
        w.rebuild_index();
        w.s.tick += 1;
        peak = peak.max(pos.distance(w.s.units[hero].pos) / step);
    }
    assert!(peak <= 1.0001, "{peak}");
    assert!(w.s.units[hero].pos.distance(dest) < 0.1);
}

#[test]
fn ghosted_units_and_open_gaps_need_no_detour() {
    for gap in [0., 64.] {
        let (mut w, hero, ids) =
            caster_pack(Team::Red, &[Point::new(0., gap), Point::new(0., -gap)]);
        if gap == 0. {
            for id in ids {
                w.s.units[id].ghost = sec(5);
            }
        }
        send(&mut w, 6, 1, CommandKind::Move(Point::new(250., 0.))).unwrap();
        for _ in 0..55 {
            w.step_ticks(1).unwrap();
            assert_eq!(w.s.units[hero].pos.y, 0.);
        }
        assert_eq!(w.s.units[hero].pos.x, 250.);
    }
}

#[test]
fn caster_detour_survives_restore_and_does_not_override_a_new_order() {
    let (mut w, hero, _) = caster_pack(
        Team::Blue,
        &[Point::ZERO, Point::new(0., 72.), Point::new(0., -72.)],
    );
    send(&mut w, 6, 1, CommandKind::Move(Point::new(250., 0.))).unwrap();
    w.step_ticks(13).unwrap();
    let mid = w.s.units[hero].pos;
    assert!(mid.y.abs() > 1.);
    let mut copy = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    let mut back = w.clone();
    let target = mid - Point::new(200., 0.);
    send(&mut back, 6, 2, CommandKind::Move(target)).unwrap();
    back.step_ticks(1).unwrap();
    assert!(back.s.units[hero].pos.x < mid.x);
    assert_eq!(back.s.units[hero].pos.y, mid.y);
    w.step_ticks(80).unwrap();
    copy.step_ticks(80).unwrap();
    assert_eq!(w.hash(), copy.hash());
}

// A real wave converges on the top lane bend. Walking straight through
// the three casters used to cause 82 reversals in the next 120 ticks.
#[test]
fn darius_crosses_live_top_lane_wave() {
    let mut w = World::new(Route::new(1, 1), Config::combat_rift(7001)).unwrap();
    let id = w.actor(6);
    assert_eq!(w.s.heroes[6].champion, Champion::Darius);
    let start = Point::new(-4400., -5850.);
    send(&mut w, 6, 1, CommandKind::Move(start)).unwrap();
    w.step_ticks(2100).unwrap();
    let dest = Point::new(-5152.31613951182, -5271.976224919963);
    send(&mut w, 6, 2, CommandKind::Move(dest)).unwrap();
    let mut last = Point::ZERO;
    let mut closest = f64::INFINITY;
    for _ in 0..120 {
        let from = w.s.units[id].pos;
        let budget = w.s.units[id].moving_speed(w.tick()) * DT;
        w.step_ticks(1).unwrap();
        let hero = &w.s.units[id];
        let step = hero.pos - from;
        assert!(step.len() <= budget + 1e-6);
        if last.len() > 0.5 && step.len() > 0.5 {
            assert!(
                last.unit().dot(step.unit()) >= -0.7,
                "reversal on tick {}",
                w.tick()
            );
        }
        last = step;
        for (_, caster) in w.s.units.iter().filter(|(_, u)| {
            u.team == Team::Red && u.kind == Kind::Caster && u.lane == Some(0) && u.alive()
        }) {
            closest = closest.min(hero.pos.distance(caster.pos));
        }
    }
    assert!(
        closest < 120.,
        "expected to pass the wave, nearest caster {closest}"
    );
    assert!(w.s.units[id].pos.distance(dest) < 0.1);
}
