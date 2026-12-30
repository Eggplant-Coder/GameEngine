use super::*;

// Match 3510402581, red side of blue mid outer at ticks 24952 and 25520.
// Keep the casters in place so a tower killing the blocker cannot rescue us.
fn siege(seat: u8) -> (World, EntityId, EntityId, Vec<EntityId>) {
    let (p, casters) = match seat {
        8 => (
            Point::new(-848.8867031453149, 853.0677825909),
            vec![
                Point::new(-919.1255343472984, 844.630310065485),
                Point::new(-931.8222686051678, 914.9812560110446),
            ],
        ),
        5 => (
            Point::new(-870.8673373820429, 780.1165945260577),
            vec![
                Point::new(-926.0953502181038, 824.3268992121353),
                Point::new(-989.8917439093383, 856.5834149607872),
                Point::new(-1031.5713641981747, 798.5035665650653),
            ],
        ),
        _ => unreachable!(),
    };
    let (mut w, _, pack) = caster_pack(Team::Red, &casters);
    if seat == 5 {
        position(&mut w, 8, Point::new(-891.6996797633013, 886.1461704573339));
    }
    position(&mut w, seat, p);
    let hero = w.actor(seat);
    w.break_travel(hero);
    let tower =
        w.s.units
            .iter()
            .find(|(_, u)| u.kind == Kind::Turret && u.pos == Point::new(-1579., 1029.))
            .unwrap()
            .0;
    w.s.units[tower].attacks_at = sec(10);
    let u = &w.s.units[hero];
    let gap = p.distance(w.s.units[tower].pos) - u.range - u.radius - w.s.units[tower].radius;
    assert!((47.0..48.0).contains(&gap));
    send(&mut w, seat, 1, CommandKind::Attack(tower)).unwrap();
    (w, hero, tower, pack)
}

fn assert_siege(seat: u8) {
    let (mut w, hero, tower, pack) = siege(seat);
    let mut previous = Point::ZERO;
    for _ in 0..sec(3) {
        let before = w.s.units[hero].pos;
        let budget = w.s.units[hero].moving_speed(w.tick()) * DT;
        w.step_ticks(1).unwrap();
        let u = &w.s.units[hero];
        let delta = u.pos - before;
        assert!(delta.len() <= budget + 1e-5);
        assert!(rift().clear(before, u.pos, u.path_radius, u.team));
        assert!(
            previous.unit().dot(delta.unit()) > -0.8,
            "reversal at {}",
            w.tick()
        );
        previous = delta;
        assert_eq!(u.order, Order::Attack(tower));
        for &key in &pack {
            let other = &w.s.units[key];
            assert!(u.pos.distance(other.pos) >= u.path_radius + other.path_radius - 0.01);
        }
        if let Some(swing) = u.swing {
            assert_eq!(swing.target, tower);
            assert!(
                u.pos.distance(w.s.units[tower].pos)
                    <= u.range + u.radius + w.s.units[tower].radius + 1e-6
            );
        }
        if w.observe(seat)
            .unwrap()
            .events
            .iter()
            .any(|e| e.source == Some(hero) && e.target == Some(tower) && e.kind == EventKind::Hit)
        {
            return;
        }
    }
    panic!(
        "one click should hit the tower, ended at {:?}",
        w.s.units[hero].pos
    );
}

#[test]
fn lux_attacks_past_a_pair_of_friendly_casters() {
    assert_siege(8);
}
#[test]
fn ezreal_attacks_past_three_friendly_casters() {
    assert_siege(5);
}

#[test]
fn melee_chase_can_hit_a_hero_behind_a_wave_and_does_not_switch_targets() {
    let pack_at = [
        Point::new(-260., 0.),
        Point::new(-260., 72.),
        Point::new(-260., -72.),
    ];
    for side in [Team::Blue, Team::Red] {
        let (mut w, hero, blockers) = caster_pack(side, &pack_at);
        position(&mut w, 6, Point::new(-322., 0.));
        position(&mut w, 1, Point::ZERO);
        let target = w.actor(1);
        w.break_travel(hero);
        send(&mut w, 6, 1, CommandKind::Attack(target)).unwrap();
        let mut swung = false;
        for _ in 0..sec(3) {
            w.step_ticks(1).unwrap();
            let u = &w.s.units[hero];
            assert_eq!(u.order, Order::Attack(target));
            for &id in &blockers {
                let b = &w.s.units[id];
                assert!(u.pos.distance(b.pos) >= u.path_radius + b.path_radius - 0.01);
            }
            if let Some(hit) = u.swing {
                assert_eq!(hit.target, target);
                swung = true;
                break;
            }
        }
        assert!(swung, "{side:?} {:?}", w.s.units[hero].pos);
    }
}

#[test]
fn rooted_attacker_waits_and_resumes_without_another_click() {
    let (mut w, hero, tower, _) = siege(5);
    let origin = w.s.units[hero].pos;
    w.s.units[hero].root = 15;
    w.step_ticks(15).unwrap();
    assert_eq!(w.s.units[hero].pos, origin);
    w.step_ticks(60).unwrap();
    assert_eq!(w.s.units[hero].order, Order::Attack(tower));
    assert!(w.s.units[hero].attacks_at > 15);
}

#[test]
fn a_chase_uses_the_near_edge_of_attack_range_from_either_side() {
    // Direct and offset approaches to the same wave, including the gap
    // immediately outside attack range that used to disable all detours.
    for offset in [-60., -30., 0., 30., 60.] {
        for extra in [2., 48., 100., 260.] {
            let (mut w, _, pack) = caster_pack(Team::Red, &[Point::ZERO; 3]);
            let hero = w.actor(5);
            let target = w.actor(1);
            let range = w.s.units[hero].range + w.s.units[hero].radius + w.s.units[target].radius;
            for (&id, dy) in pack.iter().zip([0., 72., -72.]) {
                let gap = w.s.units[hero].path_radius + w.s.units[id].path_radius + 0.01;
                let body = &mut w.s.units[id];
                body.pos = Point::new(-range - extra + gap, offset + dy);
                body.previous = body.pos;
            }
            position(&mut w, 5, Point::new(-range - extra, 0.));
            position(&mut w, 1, Point::ZERO);
            w.break_travel(hero);
            send(&mut w, 5, 1, CommandKind::Attack(target)).unwrap();
            for _ in 0..sec(3) {
                let before = w.s.units[hero].pos;
                let budget = w.s.units[hero].moving_speed(w.tick()) * DT;
                w.step_ticks(1).unwrap();
                let u = &w.s.units[hero];
                assert!(u.pos.distance(before) <= budget + 1e-5);
                for &id in &pack {
                    let b = &w.s.units[id];
                    assert!(u.pos.distance(b.pos) >= u.path_radius + b.path_radius - 0.01);
                }
                if let Some(swing) = u.swing {
                    assert_eq!(swing.target, target);
                    assert!(u.pos.distance(w.s.units[target].pos) <= range + 1e-6);
                    break;
                }
            }
            assert!(
                w.s.units[hero].swing.is_some(),
                "offset={offset} gap={extra} {:?}",
                w.s.units[hero].pos
            );
        }
    }
}

#[test]
fn losing_a_target_while_detouring_does_not_redirect_the_attack() {
    let (mut w, hero, tower, _) = siege(5);
    w.step_ticks(3).unwrap();
    let before = w.s.units[hero].pos;
    w.s.units[tower].hp = 0.;
    w.step_ticks(3).unwrap();
    assert_eq!(w.s.units[hero].order, Order::Idle);
    assert_eq!(w.s.units[hero].pos, before);
    assert!(w.s.units[hero].swing.is_none());
}

#[test]
fn blocked_attack_respects_replacement_order_and_snapshot() {
    let (mut w, hero, tower, _) = siege(8);
    let origin = w.s.units[hero].pos;
    w.step_ticks(3).unwrap();
    let mid = w.s.units[hero].pos;
    assert!(origin.distance(mid) > 1.);
    let mut copy = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    let mut stop = w.clone();
    send(&mut stop, 8, 2, CommandKind::Stop).unwrap();
    stop.step_ticks(8).unwrap();
    assert_eq!(stop.s.units[hero].pos, mid);
    assert_eq!(stop.s.units[hero].order, Order::Idle);
    let dest = mid + Point::new(160., 0.);
    send(&mut stop, 8, 3, CommandKind::Move(dest)).unwrap();
    stop.step_ticks(20).unwrap();
    assert!(stop.s.units[hero].pos.distance(dest) < 0.01);
    w.step_ticks(60).unwrap();
    copy.step_ticks(60).unwrap();
    assert_eq!(w.hash(), copy.hash());
    assert_eq!(w.s.units[hero].order, Order::Attack(tower));
}
