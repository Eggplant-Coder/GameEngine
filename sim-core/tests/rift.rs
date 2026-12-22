use sim_core::*;
#[test]
fn supplied_terrain_has_correct_coordinates() {
    let a = rift();
    assert_eq!(
        a.geo.paths.iter().map(Vec::len).collect::<Vec<_>>(),
        [16, 15, 16]
    );
    assert_eq!(a.geo.forts.len(), 30);
    assert_eq!(a.geo.camps.len(), 16);
    let top: f64 = a.geo.paths[0].windows(2).map(|w| w[0].distance(w[1])).sum();
    assert!((top - 18747.53).abs() < 0.02);
    assert!((a.height(a.geo.spawns[0]) - 182.13).abs() < 0.02);
    assert!((a.height(Point::new(1500., 1500.)) + 71.24).abs() < 0.02);
    assert!(!a.walkable(Point::new(-7425., -7425.), 35., Team::Blue));
    for f in &a.geo.forts {
        assert!(!a.walkable(f.pos, 1., Team::Blue))
    }
}
#[test]
fn routes_across_jungle_and_all_three_lanes() {
    let a = rift();
    for team in [Team::Blue, Team::Red] {
        for end in a
            .geo
            .paths
            .iter()
            .map(|p| p[7])
            .chain(a.geo.camps.iter().map(|c| c.members[0].pos))
        {
            let p = a.reachable(end, 35., team);
            let mut pos = a.geo.spawns[team.side()];
            let path = a.path(pos, p, 35., team);
            for waypoint in path {
                assert!(a.clear(pos, waypoint, 35., team), "{pos:?} -> {waypoint:?}");
                pos = waypoint;
            }
            assert!(
                pos.distance(p) < 0.01,
                "failed to reach {end:?} arrived at {pos:?}"
            )
        }
    }
}
#[test]
fn vision_respects_brush_and_walls() {
    let a = rift();
    let mut found = 0;
    for i in 0..295 * 296 {
        let v = a.center(i);
        let u = v + Point::new(50., 0.);
        if a.brush(v)
            && !a.brush(u)
            && a.walkable(u, 1., Team::Blue)
            && a.walkable(v, 1., Team::Blue)
        {
            assert!(!a.sight(u, v));
            assert!(a.sight(v, u));
            found += 1;
        }
    }
    assert!(found > 30);
    // The diagonal has no opaque terrain in the supplied grid. Sight radius is a separate check.
    assert!(a.sight(a.geo.spawns[0], a.geo.spawns[1]));
    let p = Point::new(-1.1048965454101562, 6617.244201660156);
    let q = p + Point::new(600., 0.);
    assert!(a.walkable(p, 35., Team::Blue) && a.walkable(q, 35., Team::Blue));
    assert!(!a.brush(p) && !a.brush(q) && !a.sight(p, q));
}

fn real() -> World {
    World::new(Route::new(1, 1), Config::rift(9921)).expect("playable Rift")
}
#[test]
fn ten_spawn_and_waves() {
    let mut w = real();
    let s = w.summary();
    assert_eq!(s.structures, 30);
    assert_eq!(s.alive_champions, 10);
    assert_eq!(s.minions, 0);
    let allied = w.observe(0).unwrap();
    assert_eq!(
        allied
            .units
            .iter()
            .filter(|u| u.team == Team::Blue && u.kind == Kind::Hero)
            .count(),
        5
    );
    assert!(
        !allied
            .units
            .iter()
            .any(|u| u.team == Team::Red && u.kind == Kind::Hero)
    );
    w.step_ticks(sec(30)).unwrap();
    assert_eq!(w.summary().minions, 0);
    w.step_ticks(sec(5)).unwrap();
    assert_eq!(w.summary().minions, 36);
    assert_eq!(w.summary().waves, 1);
    let copy = w.snapshot().unwrap();
    let mut b = World::restore(Route::new(2, 1), &copy).unwrap();
    w.step_ticks(sec(60)).unwrap();
    b.step_ticks(sec(60)).unwrap();
    assert_eq!(w.hash(), b.hash());
    assert_eq!(w.summary().waves, 3);
    assert!(w.summary().siege > 0);
    assert!(w.summary().minions < 114);
    assert!(w.summary().lane_damage.iter().all(|d| *d > 0.));
}
#[test]
fn all_seats_march_and_cannot_see_through_base() {
    let mut w = real();
    for seat in 0..10 {
        let origin = w.observe(seat).unwrap().me.pos;
        assert!(origin.len() > 8500.);
        let point = rift().geo.paths[seat as usize % 3][7];
        let c = Command {
            route: w.route(),
            seat,
            seq: 1,
            tick: 0,
            kind: CommandKind::Move(point),
        };
        w.submit(w.seat(seat).unwrap(), c).unwrap();
    }
    for _ in 0..sec(17) {
        w.step_ticks(1).unwrap();
        for i in 0..10 {
            let p = w.observe(i).unwrap().me.pos;
            let r = shared_rules().champions[w.config().roster[i as usize] as usize].path_radius;
            assert!(rift().walkable(p, r, Team::of(i)));
        }
    }
    for i in 0..10 {
        assert!(
            w.observe(i)
                .unwrap()
                .me
                .pos
                .distance(rift().geo.spawns[Team::of(i).side()])
                > 3500.
        )
    }
}

// Recorded clock-only input. No state-dependent control, winner override or shortcuts.
fn orders(w: &mut World) {
    let tick = w.tick();
    let route = w.route();
    for seat in 0..10 {
        let team = Team::of(seat);
        let endpoint = rift()
            .geo
            .forts
            .iter()
            .find(|v| v.team != team && v.role == "nexus")
            .unwrap();
        let point = if seat < 5 {
            endpoint.pos
        } else {
            let path = &rift().geo.paths[[2, 0, 0, 1, 2][(seat - 5) as usize]];
            path[7]
        };
        let kind = CommandKind::AttackMove(point);
        let c = Command {
            seat,
            route,
            seq: u64::from(tick) + 1,
            tick,
            kind,
        };
        w.submit(w.seat(seat).unwrap(), c).unwrap();
    }
}
#[test]
#[ignore = "full-length 5v5 replay; run explicitly"]
fn full_push() {
    let mut w = real();
    let mut copy = None;
    let start = std::time::Instant::now();
    let mut elapsed = 0u32;
    loop {
        if w.tick() == sec(120) {
            copy = Some(World::restore(Route::new(77, 1), &w.snapshot().unwrap()).unwrap())
        }
        orders(&mut w);
        elapsed += 15;
        let steps = sec(elapsed) - w.tick();
        w.step_ticks(steps).unwrap();
        if let Some(other) = copy.as_mut() {
            orders(other);
            other.step_ticks(steps).unwrap();
            assert_eq!(w.hash(), other.hash(), "tick {}", w.tick())
        }
        if elapsed.is_multiple_of(300) || w.done() {
            let s = w.summary();
            let hero = w.observe_since(0, u64::MAX).unwrap().me;
            eprintln!(
                "{}s creeps {} last hits {} towers {:?} {:?} hp {:.0} gold {:.0} elapsed {:?}",
                elapsed_ms(w.tick()) / 1000,
                s.minions,
                s.minion_kills,
                s.towers_fallen,
                hero.pos,
                hero.hp,
                hero.gold,
                start.elapsed()
            );
        }
        if w.done() {
            break;
        }
    }
    assert!(copy.is_some(), "the 120s restore boundary must be visited");
    assert!(w.winner().is_some());
    assert!(!w.truncated());
    assert!(w.summary().towers_fallen.iter().any(|&k| k >= 5))
}

#[test]
fn full_map_single_reset_isolation() {
    let mut host = MatchHost::new();
    let a = host.create(Config::rift(41)).unwrap();
    let b = host.create(Config::rift(42)).unwrap();
    for world in host.worlds_mut() {
        world.step_ticks(sec(68)).unwrap();
    }
    let baseline = host.fork(a).unwrap();
    let saved = host.world(b).unwrap().snapshot().unwrap();
    assert_eq!(host.world(a).unwrap().summary().monsters, 28);
    let p = host.world(b).unwrap().seat(9).unwrap();
    let c = host.reset(b, Config::rift(41)).unwrap();
    assert!(matches!(host.world(b), Err(Reject::StaleWorld)));
    let motion = Command {
        route: c,
        seat: 9,
        kind: CommandKind::Ward(Point::ZERO),
        tick: 0,
        seq: 4,
    };
    assert_eq!(
        host.world_mut(c).unwrap().submit(p, motion),
        Err(Reject::StaleWorld)
    );
    assert_eq!(host.world(c).unwrap().summary().monsters, 0);
    let d = host.restore(&saved).unwrap();
    host.world_mut(c).unwrap().step_ticks(sec(68)).unwrap();
    assert_eq!(host.world(a).unwrap().hash(), host.world(c).unwrap().hash());
    host.close(d).unwrap();
    for world in host.worlds_mut() {
        world.step_ticks(sec(16)).unwrap();
    }
    assert_eq!(
        host.world(baseline).unwrap().hash(),
        host.world(c).unwrap().hash()
    );
    assert_eq!(host.world(a).unwrap().hash(), host.world(c).unwrap().hash())
}

#[test]
fn team_frame_matches_each_seat_including_range() {
    let mut w = real();
    orders(&mut w);
    w.step_ticks(4500).unwrap();
    let hash = w.hash();
    for side in [Team::Blue, Team::Red] {
        for mask in [1023, 0b0101010101, 0b1010101010] {
            let group = w.team_frame(side, mask, 13).unwrap().unwrap();
            for seat in 0..10 {
                if Team::of(seat) != side || mask & (1 << seat) == 0 {
                    assert!(group.actors[seat as usize].is_none());
                    continue;
                }
                let f = w.observe_since(seat, 13).unwrap();
                assert_eq!(Some(f.me), group.actors[seat as usize]);
                assert_eq!(f.events, group.shared.events);
                assert_eq!(f.units.len(), group.shared.units.len());
                for ((unit, view), flags) in
                    f.units.iter().zip(&group.shared.units).zip(&group.range)
                {
                    let expected = UnitView {
                        in_range: flags & (1 << seat) != 0,
                        ..*view
                    };
                    assert_eq!(*unit, expected);
                }
            }
        }
    }
    assert_eq!(hash, w.hash())
}

#[test]
fn display_load_cases_have_real_hits_and_replay() {
    for map in [MapKind::Teamfight, MapKind::Barrage] {
        let cfg = Config {
            map,
            ..Config::rift(7)
        };
        let mut w = World::new(Route::new(5, 1), cfg).unwrap();
        assert_eq!(
            w.observe(0)
                .unwrap()
                .units
                .iter()
                .filter(|u| u.kind == Kind::Hero)
                .count(),
            10
        );
        w.step_ticks(127).unwrap();
        let mut branch = World::restore(Route::new(1, 1), &w.snapshot().unwrap()).unwrap();
        for g in [&mut w, &mut branch] {
            g.step_ticks(sec(60)).unwrap();
        }
        assert_eq!(w.hash(), branch.hash());
        assert!(w.usage().peaks[13] > 1);
        assert_eq!(w.summary().alive_champions, 10);
        if map == MapKind::Barrage {
            assert!(w.usage().peaks[7] >= 90)
        }
        let early = w.observe(0).unwrap();
        assert!(early.events.iter().any(|v| v.kind == EventKind::Hit))
    }
}

#[test]
#[ignore = "up to 30 minutes of lane activity on the supplied map"]
fn lane_flow() {
    use std::collections::BTreeMap;
    let mut w = real();
    let mut cursors = [0u64; 2];
    let mut history = BTreeMap::new();
    let mut peak = 0;
    let mut age = 0;
    for second in 0..1800 {
        if second % 15 == 0 {
            orders(&mut w)
        }
        w.step_ticks(sec(second + 1) - w.tick()).unwrap();
        for (side, seat) in [0u8, 5].into_iter().enumerate() {
            let frame = w.observe_since(seat, cursors[side]).unwrap();
            assert!(
                frame.first_event <= cursors[side] + 1,
                "missing combat evidence"
            );
            cursors[side] = frame.next_event - 1;
            for e in frame.events {
                if e.kind == EventKind::Hit
                    && e.value > 0.
                    && let Some(id) = e.source
                    && let Some((_, active, _)) = history.get_mut(&(side, id))
                {
                    *active = e.tick
                }
            }
            for u in frame
                .units
                .iter()
                .filter(|u| u.kind.minion() && u.team == Team::of(seat) && u.hp > 0.)
            {
                let (origin, active, born) =
                    history
                        .entry((side, u.id))
                        .or_insert((u.pos, w.tick(), w.tick()));
                if u.pos.distance(*origin) >= 20. {
                    *active = w.tick();
                    *origin = u.pos;
                }
                let idle = w.tick() - *active;
                age = age.max(w.tick() - *born);
                peak = peak.max(idle);
                assert!(
                    idle < sec(180),
                    "no movement or hit for 180 s, tick {} unit {:?} position {:?}",
                    w.tick(),
                    u.id,
                    u.pos
                );
            }
        }
        if w.done() {
            break;
        }
    }
    eprintln!(
        "tracked {} minions, longest lifetime {:.1}s, longest inactivity {:.1}s",
        history.len(),
        seconds(age),
        seconds(peak)
    );
    assert!(history.len() > 500)
}
