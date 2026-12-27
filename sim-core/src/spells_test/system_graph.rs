//! Observable contracts for the V3 interaction diagrams, exercised on the
//! current engine. No mock dispatcher or replacement damage implementation.
use super::*;
use crate::resolution::{Fault, Health, Ledger, Limits, Proposal, resolve};

fn launch_field() -> (World, EntityId, EntityId) {
    let mut w = game();
    let lux = at_pos(&mut w, 8, 0., 0.);
    let victim = at_pos(&mut w, 0, 900., 0.);
    w.s.heroes[8].ap = 0.;
    aim(&mut w, 8, Slot::E, 900., 0.);
    (w, lux, victim)
}

#[test]
fn lux_e_expiry_and_duplicate_recast_cannot_emit_two_blasts() {
    for offset in [1, 0] {
        let (mut w, lux, victim) = launch_field();
        go(&mut w, 40);
        let cast = w.s.magic.areas[0].spell.cast;
        let wait = w.s.magic.areas[0].until - w.tick() - offset;
        go(&mut w, wait);
        let mana = w.s.heroes[8].mana;
        // One tick before expiry the first recast wins. At the expiry
        // boundary the timer already owns the end, so neither input wins.
        assert_eq!(point(&mut w, 8, Slot::E, 900., 0.).is_ok(), offset == 1);
        assert!(point(&mut w, 8, Slot::E, 900., 0.).is_err());
        assert_eq!(w.s.heroes[8].mana, mana);
        go(&mut w, 1);
        assert_eq!(w.trace().len(), 1);
        let hit = &w.trace()[0];
        assert_eq!((hit.source, hit.target, hit.loss), (lux, victim, 65.));
        assert!(w.s.magic.areas.is_empty());
        assert!(!w.s.zones.iter().any(|z| z.area_cast == Some(cast)));
        go(&mut w, 1);
        assert!(w.trace().is_empty());
    }
}

#[test]
fn area_refreshes_slow_then_movement_reads_it_next_tick() {
    let (mut w, lux, victim) = launch_field();
    // Inside the sight radius (650), outside the slowing area (310).
    w.s.units[lux].sight = 0.;
    let observer = at_pos(&mut w, 1, 1450., 0.);
    assert!(!w.visible(Team::Red, &w.s.units[observer]));
    let full = w.s.units[victim].moving_speed(w.tick());
    // Start moving only on the arrival tick. First sample the actual flight.
    go(&mut w, ms(250) + 1);
    assert_eq!(w.s.magic.flights.len(), 1);
    assert!(w.s.magic.areas.is_empty());
    let flight_ticks = at(900. / 1200.);
    go(&mut w, flight_ticks - 1);
    assert!(!w.visible(Team::Red, &w.s.units[observer]));
    w.s.units[victim].order = Order::Move(Point::new(900., 1800.));
    go(&mut w, 1);
    assert!(w.s.magic.flights.is_empty());
    assert_eq!(w.s.magic.areas.len(), 1);
    let cast = w.s.magic.areas[0].spell.cast;
    assert!(
        w.s.zones
            .iter()
            .any(|z| z.area_cast == Some(cast) && z.owner == lux)
    );
    assert!(w.visible(Team::Red, &w.s.units[observer]));
    assert_eq!(w.s.units[observer].slow, 0.);
    assert!(w.trace().is_empty());
    let y = w.s.units[victim].pos.y;
    assert!((y - full * DT).abs() < 1e-7);
    let slowed = w.s.units[victim].moving_speed(w.tick());
    assert!((slowed - full * 0.75).abs() < 1e-7);
    let first_end = w.s.units[victim].slow_until;
    go(&mut w, 1);
    assert!((w.s.units[victim].pos.y - y - slowed * DT).abs() < 1e-7);
    assert_eq!(w.s.units[victim].slow_until, first_end + 1);

    // Leave through the boundary under normal movement. At the final scan
    // neither unit takes damage, and the existing slow keeps its own deadline.
    let edge = 310. + w.s.units[victim].radius;
    for _ in 0..60 {
        if w.s.units[victim].pos.y > edge {
            break;
        }
        go(&mut w, 1);
    }
    assert!(w.s.units[victim].pos.y > edge);
    let deadline = w.s.units[victim].slow_until;
    // tick() now names the next tick. The last tick was already outside.
    assert_eq!(deadline, w.tick() - 2 + ms(1000));
    aim(&mut w, 8, Slot::E, 900., 0.);
    go(&mut w, 1);
    assert!(w.s.magic.areas.is_empty());
    assert!(!w.s.zones.iter().any(|z| z.area_cast == Some(cast)));
    assert!(!w.visible(Team::Red, &w.s.units[observer]));
    assert!(w.trace().is_empty());
    assert_eq!(w.s.units[victim].slow_until, deadline);
    assert_eq!(w.s.units[victim].moving_speed(w.tick()), slowed);
    let wait = deadline - w.tick();
    go(&mut w, wait);
    assert_eq!(w.s.units[victim].moving_speed(w.tick()), full);
}

#[test]
fn lux_e_one_end_one_hit_and_at_most_one_reflection() {
    for manual in [false, true] {
        for shield in [12.5, 50.] {
            let (mut w, lux, victim) = launch_field();
            go(&mut w, 40);
            let end = w.s.magic.areas[0].until;
            if !manual {
                let wait = end - w.tick();
                go(&mut w, wait);
            }
            let t = w.tick();
            w.s.units[victim].mr = 100.;
            // These are resolver test inputs, not equipment definitions.
            for id in [lux, victim] {
                w.s.units[id].reflect = 0.5;
            }
            w.s.effects.apply(
                victim,
                &mut w.s.units[victim],
                victim,
                t,
                Status::Shield,
                t + sec(5),
                shield,
            );
            if manual {
                aim(&mut w, 8, Slot::E, 900., 0.);
            }
            let mut copy = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
            for x in [&mut w, &mut copy] {
                go(x, 1);
                assert!(x.s.magic.areas.is_empty());
                let entries = x.trace();
                // 65 raw magic damage, 100 MR, then the ordinary shield.
                let absorbed = shield.min(32.5);
                let loss = 32.5 - absorbed;
                assert_eq!(entries.len(), if loss > 0. { 2 } else { 1 });
                let direct = &entries[0];
                assert_eq!(
                    (direct.source, direct.target, direct.parent),
                    (lux, victim, None)
                );
                assert_eq!((direct.absorbed, direct.loss), (absorbed, loss));
                assert_eq!(x.s.units[victim].shield, shield - absorbed);
                if loss > 0. {
                    let reflected = &entries[1];
                    assert_eq!((reflected.source, reflected.target), (victim, lux));
                    assert_eq!(reflected.loss, loss * 0.5);
                    assert_eq!(reflected.parent, Some(direct.root));
                    assert_ne!(reflected.event_id, direct.event_id);
                }
                assert!(
                    x.mark_index(lux, victim, crate::spellbook::MarkKind::Illumination)
                        .is_some()
                );
                go(x, 1);
                assert!(x.trace().is_empty());
            }
            assert_eq!(w.hash(), copy.hash());
        }
    }
}

#[test]
fn independent_roots_share_one_resolution_budget_without_reflecting_reflections() {
    let w = game();
    let (a, b) = (w.actor(8), w.actor(0));
    let mut body = Health::new(100.);
    body.reflect = 0.5;
    let before = Ledger::new([(a, body), (b, body)]);
    let snapshot = before.clone();
    let hits = [
        Proposal::hit(0, 11, a, b, 20.),
        Proposal::hit(0, 12, b, a, 20.),
    ];
    let run = |max_events, max_depth| {
        resolve(
            &before,
            &hits,
            Limits {
                max_events,
                max_depth,
            },
        )
    };
    for bounds in [(3, 1), (4, 0)] {
        assert!(matches!(
            run(bounds.0, bounds.1),
            Err(Fault::Budget { round: 1, .. })
        ));
        assert_eq!(before, snapshot);
    }
    let result = run(4, 1).unwrap();
    assert_eq!(result.entries.len(), 4);
    for key in [11, 12] {
        let chain: Vec<_> = result.entries.iter().filter(|e| e.root == key).collect();
        assert_eq!(chain.len(), 2);
        assert_eq!((chain[0].parent, chain[1].parent), (None, Some(key)));
        assert_eq!((chain[0].loss, chain[1].loss), (20., 10.));
    }
    assert_eq!(result.ledger.health[&a].hp, 70.);
    assert_eq!(result.ledger.health[&b].hp, 70.);
}
