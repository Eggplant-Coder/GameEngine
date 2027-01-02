//! P1–P10: Only the interception policy and test barriers are injected.
//! Cast, travel, contact, state changes and cleanup run through normal World steps.
use super::*;
use crate::definitions::InterceptPass;
use crate::duels::install_test_catalog;
use crate::intercept::{Barrier, Center, End, Termination};

fn arena() -> World {
    let mut cfg = Config::combat_fixture(27);
    cfg.roster[9] = Champion::Lux;
    let mut w = game_with_config(cfg);
    let mut c = read_catalog(PACK).unwrap();
    // Only inject outbound interception into the three test casters.
    // Other kits can require a different pass as part of their contract.
    for kit in c
        .kits
        .iter_mut()
        .filter(|k| matches!(k.key.as_str(), "lux" | "ahri" | "leona"))
    {
        for s in &mut kit.spells {
            if let Some(p) = s.projectile_mut() {
                p.interception = InterceptPass::Outbound;
            }
        }
    }
    install_test_catalog(&mut w, c);
    at_pos(&mut w, 8, 0., 0.);
    w
}

fn gate(w: &World, x: f64) -> Barrier {
    Barrier {
        owner: w.actor(0),
        owner_life: w.s.units[w.actor(0)].life,
        center: Center::Fixed(Point::new(x + 10., 0.)),
        radius: 10.,
        start: w.tick(),
        until: w.tick() + 100,
        remaining: 1,
        only: None,
    }
}

fn launch(w: &mut World) {
    aim(w, 8, Slot::E, 800., 0.);
    go(w, 10);
    assert_eq!(w.s.magic.flights.len(), 1);
}

fn finish(w: &mut World, ticks: u32) -> Vec<Termination> {
    let mut log = Vec::new();
    for _ in 0..ticks {
        go(w, 1);
        log.extend_from_slice(w.projectile_ends());
    }
    log
}

#[test]
fn p1_ground_shot_ignores_bodies_and_arrives_exactly_once() {
    let mut w = arena();
    let body = at_pos(&mut w, 0, 270., 0.);
    let target = at_pos(&mut w, 1, 800., 0.);
    launch(&mut w);
    let log = finish(&mut w, 30);
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].reason, End::Arrived);
    assert_eq!(w.s.units[body].hp, 5000.);
    assert_eq!(w.s.magic.areas.len(), 1);
    assert_eq!(
        w.s.zones
            .iter()
            .filter(|z| z.area_cast == Some(log[0].cast))
            .count(),
        1
    );
    let wait = w.s.magic.areas[0].until - w.tick();
    go(&mut w, wait + 1);
    assert_eq!(w.trace().iter().filter(|e| e.target == target).count(), 1);
    assert!(w.s.magic.areas.is_empty());
}

#[test]
fn p2_p3_p9_interception_drops_reservation_even_after_restore_and_reuse() {
    for reserved in [false, true] {
        let mut w = arena();
        let target = at_pos(&mut w, 1, 800., 0.);
        launch(&mut w);
        let flight = w.s.magic.flights.iter().next().unwrap().0;
        let mut barrier = gate(&w, 330.);
        barrier.only = Some(flight);
        let handle = w.register_barrier(barrier).unwrap();
        if reserved {
            aim(&mut w, 8, Slot::E, 800., 0.)
        }
        let mut resume =
            World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()).unwrap();
        for x in [&mut w, &mut resume] {
            let result = finish(x, 210);
            assert_eq!(result.len(), 1);
            assert_eq!(result[0].reason, End::Intercepted(handle));
            assert_eq!(result[0].flight, flight);
            assert!(x.s.magic.flights.is_empty() && x.s.magic.areas.is_empty());
            assert!(x.s.zones.iter().all(|z| z.area_cast.is_none()));
            assert_eq!(x.s.units[target].hp, 5000.);
            assert_eq!(
                x.s.units[target].moving_speed(x.tick()),
                x.s.units[target].ms
            );
            assert_eq!(x.burst_cast(x.actor(8), Slot::E), None);
            assert_eq!(point(x, 8, Slot::E, 800., 0.), Err(Reject::Cooldown));
            let wait = x.s.heroes[8].ready[2] - x.tick();
            go(x, wait);
            launch(x);
            let id = x.s.magic.flights.iter().next().unwrap().0;
            assert_eq!(id.slot, flight.slot);
            assert_ne!(id.generation, flight.generation);
            let mut stale = gate(x, 330.);
            stale.only = Some(flight);
            assert_eq!(x.register_barrier(stale), Err(Reject::InvalidTarget));
            assert_eq!(finish(x, 26)[0].reason, End::Arrived);
            assert_eq!(x.s.magic.areas.len(), 1);
            assert!(x.s.magic.areas[0].until > x.tick());
        }
        assert_eq!(w.hash(), resume.hash());
    }
}

#[test]
fn p4_contact_before_equal_after_destination() {
    for x in [799., 800., 801.] {
        let mut w = arena();
        launch(&mut w);
        let handle = w.register_barrier(gate(&w, x)).unwrap();
        let log = finish(&mut w, 30);
        assert_eq!(log.len(), 1);
        assert_eq!(
            log[0].reason,
            if x <= 800. {
                End::Intercepted(handle)
            } else {
                End::Arrived
            }
        );
        assert_eq!(w.s.magic.areas.len(), usize::from(x > 800.));
    }
}

#[test]
fn p5_single_capacity_uses_cast_order_not_travel_fraction_or_storage() {
    for order in [false, true] {
        for offset in [-4., 4.] {
            let mut w = arena();
            at_pos(&mut w, 9, offset, 0.);
            aim(&mut w, 8, Slot::E, 800., 0.);
            aim(&mut w, 9, Slot::E, 800., 0.);
            go(&mut w, 10);
            let guard = w.register_barrier(gate(&w, 300.)).unwrap();
            if order {
                let shots = w.s.shots.iter().collect::<Vec<_>>();
                w.s.shots = Default::default();
                for shot in shots.into_iter().rev() {
                    w.s.shots.push(shot)
                }
            }
            let ends = finish(&mut w, 30);
            assert_eq!(ends.len(), 2);
            assert_eq!(ends[0].owner, w.actor(8));
            assert_eq!(ends[0].reason, End::Intercepted(guard));
            assert_eq!(ends[1].reason, End::Arrived);
            assert_eq!(w.s.magic.areas[0].spell.owner, w.actor(9));
        }
    }
}

#[test]
fn p5_equal_barriers_only_the_winner_spends_capacity() {
    for rev in [true, false] {
        let mut w = arena();
        launch(&mut w);
        let first = w.register_barrier(gate(&w, 210.)).unwrap();
        let mut other = gate(&w, 210.);
        other.owner = w.actor(1);
        let second = w.register_barrier(other).unwrap();
        if rev {
            w.s.magic.guards.reverse()
        }
        let log = finish(&mut w, 20);
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].reason, End::Intercepted(first));
        assert_eq!(w.s.magic.guards.len(), 1);
        assert_eq!(w.s.magic.guards[0].0, second);
        assert_eq!(w.s.magic.guards[0].1.remaining, 1);
    }
}

#[test]
fn p6_friendly_inactive_expired_and_opt_out_are_ignored() {
    for case in 0..4 {
        let mut w = if case == 3 { game() } else { arena() };
        at_pos(&mut w, 8, 0., 0.);
        launch(&mut w);
        let mut b = gate(&w, 300.);
        match case {
            0 => b.owner = w.actor(9),
            1 => b.start = w.tick() + 20,
            2 => b.until = w.tick() + 1,
            _ => {}
        }
        w.register_barrier(b).unwrap();
        assert_eq!(finish(&mut w, 30)[0].reason, End::Arrived);
    }
}

#[test]
fn p7_only_one_homing_projectile_is_eaten() {
    let mut w = arena();
    // Move the earlier opposing caster away so all three homing shots select v.
    at_pos(&mut w, 8, -1800., 0.);
    at_pos(&mut w, 3, 0., 0.);
    let v = at_pos(&mut w, 5, 490., 0.);
    aim(&mut w, 3, Slot::W, 0., 0.);
    go(&mut w, ms(250) + 1);
    assert_eq!(w.s.magic.flights.len(), 3);
    assert!(
        w.s.magic
            .flights
            .iter()
            .all(|(_, f)| f.homing == Some((v, w.s.units[v].life)))
    );
    let mut g = gate(&w, 220.);
    g.owner = v;
    let wanted = w.s.magic.flights.iter().nth(1).unwrap().0;
    g.only = Some(wanted);
    let handle = w.register_barrier(g).unwrap();
    let log = finish(&mut w, 25);
    assert_eq!(log.len(), 3);
    assert!(
        log.iter()
            .any(|e| e.flight == wanted && e.reason == End::Intercepted(handle))
    );
    assert_eq!(log.iter().filter(|e| e.reason == End::Hit).count(), 2);
    assert!(w.s.units[v].hp < 5000.);
}

#[test]
fn p8_piercing_contacts_before_wall_remain_committed() {
    for before in [false, true] {
        let mut w = arena();
        let a = at_pos(&mut w, 0, 330., 0.);
        let b = at_pos(&mut w, 1, 670., 0.);
        aim(&mut w, 8, Slot::Q, 1000., 0.);
        let handle = w
            .register_barrier(gate(&w, if before { 150. } else { 490. }))
            .unwrap();
        let log = finish(&mut w, 33);
        assert_eq!(log[0].reason, End::Intercepted(handle));
        assert_eq!(w.s.units[a].hp < 5000., !before);
        assert_eq!(w.s.units[b].hp, 5000.);
    }
}

#[test]
fn p10_expired_cancelled_and_lost_each_terminate_once() {
    let mut w = arena();
    aim(&mut w, 8, Slot::Q, 1100., 0.);
    let log = finish(&mut w, 52);
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].reason, End::Expired);
    launch(&mut w);
    let id = w.s.magic.flights.iter().next().unwrap().0;
    w.cancel_flight(id).unwrap();
    let log = finish(&mut w, 22);
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].reason, End::Cancelled);
    assert_eq!(w.cancel_flight(id), Err(Reject::InvalidTarget));
    // Move the earlier opposing caster away so all three homing shots select v.
    at_pos(&mut w, 8, -1800., 0.);
    at_pos(&mut w, 3, 0., 0.);
    let v = at_pos(&mut w, 5, 490., 0.);
    aim(&mut w, 3, Slot::W, 0., 0.);
    go(&mut w, ms(250) + 1);
    assert_eq!(w.s.magic.flights.len(), 3);
    assert!(
        w.s.magic
            .flights
            .iter()
            .all(|(_, f)| f.homing == Some((v, w.s.units[v].life)))
    );
    w.s.units[v].untargetable = w.tick() + 100;
    let log = finish(&mut w, 25);
    assert_eq!(log.len(), 3);
    assert!(log.iter().all(|e| e.reason == End::TargetLost));
    assert!(w.s.magic.flights.is_empty());
}

#[test]
fn cancelled_or_intercepted_flight_releases_only_its_own_lock() {
    let mut w = arena();
    at_pos(&mut w, 4, 0., 0.);
    aim(&mut w, 4, Slot::E, 840., 0.);
    go(&mut w, 10);
    let flight = w.s.magic.flights.iter().next().unwrap().0;
    assert!(
        w.s.heroes[4]
            .runtime
            .locked(parameters::Action::Move, w.tick())
    );
    w.cancel_flight(flight).unwrap();
    go(&mut w, 1);
    assert!(
        !w.s.heroes[4]
            .runtime
            .locked(parameters::Action::Move, w.tick())
    );
    assert!(w.s.heroes[4].runtime.dash.is_none());
}

#[test]
fn p8_two_contacts_and_barrier_can_share_one_step() {
    let mut w = arena();
    let blocker = w.actor(0);
    at_pos(&mut w, 0, -1000., 0.);
    aim(&mut w, 8, Slot::Q, 1000., 0.);
    go(&mut w, ms(250) + 5);
    let shot = w.s.shots.iter().next().unwrap();
    let a = w.actor(1);
    let b = w.actor(2);
    let distance = |id: EntityId, offset: f64| {
        shot.pos.x + ((shot.radius + w.s.units[id].radius).powi(2) - 80. * 80.).sqrt() + offset
    };
    let (x, y) = (distance(a, 2.), distance(b, 20.));
    at_pos(&mut w, 1, x, 80.);
    at_pos(&mut w, 2, y, -80.);
    let mut bar = gate(&w, shot.pos.x + shot.radius + 10.);
    bar.owner = blocker;
    let handle = w.register_barrier(bar).unwrap();
    go(&mut w, 1);
    assert_eq!(w.projectile_ends()[0].reason, End::Intercepted(handle));
    assert!(w.trace().iter().any(|h| h.target == a));
    assert!(w.trace().iter().all(|h| h.target != b));
}
