use super::*;
use crate::duels::install_test_catalog;

#[test]
fn w_delay_acquire_deadline_and_first_eligible_tick() {
    for delay in [0, 1, ms(250), ms(2500), ms(2500) + 1] {
        let mut w = game();
        at_pos(&mut w, 3, 0., 0.);
        aim(&mut w, 3, Slot::W, 0., 0.);
        if delay > 0 {
            go(&mut w, delay)
        }
        assert!(w.s.magic.flights.is_empty());
        let target = at_pos(&mut w, 5, 350., 0.);
        let launch = ms(250).max(delay);
        if launch > w.tick() {
            let n = launch - w.tick();
            go(&mut w, n)
        }
        assert!(w.s.magic.flights.is_empty());
        go(&mut w, 1);
        assert!(w.s.heroes[3].runtime.pending.is_none());
        let shots =
            w.s.magic
                .flights
                .iter()
                .filter(|(_, f)| f.homing.is_some_and(|p| p.0 == target))
                .count();
        assert_eq!(shots, if delay > ms(2500) { 0 } else { 3 });
    }
}

#[test]
fn w_minion_threshold_is_strict_on_launch() {
    for (hp, expected) in [
        (199., [32, 32, 80]),
        (200., [16, 16, 40]),
        (201., [16, 16, 40]),
    ] {
        let mut w = game();
        at_pos(&mut w, 3, 0., 0.);
        aim(&mut w, 3, Slot::W, 0., 0.);
        // None of these minions is a lethal target, so use the fallback scan.
        go(&mut w, ms(400));
        let mut creep = state::Unit::blank(Kind::Melee, Team::Red, Point::new(360., 0.), 400);
        creep.max_hp = 1000.;
        creep.hp = hp;
        w.s.units.insert(creep);
        w.rebuild_index();
        go(&mut w, 1);
        let mut hits =
            w.s.shots
                .iter()
                .filter(|s| s.owner == w.actor(3))
                .map(|s| s.damage as u32)
                .collect::<Vec<_>>();
        hits.sort();
        assert_eq!(hits, expected);
    }
}

#[test]
fn r_target_count_expires_and_interruption_does_not_emit_arrival() {
    for (n, interrupt) in [(0, false), (1, false), (2, false), (4, false), (3, true)] {
        let mut w = game();
        let owner = at_pos(&mut w, 3, 0., 0.);
        for i in 0..n {
            at_pos(&mut w, 5 + i, 550. + f64::from(i) * 120., 0.);
        }
        aim(&mut w, 3, Slot::R, 290., 0.);
        if interrupt {
            w.s.heroes[3].runtime.dash = None
        }
        let mut targets = Vec::new();
        for _ in 0..32 {
            go(&mut w, 1);
            targets.extend(
                w.trace()
                    .iter()
                    .filter(|e| e.source == owner)
                    .map(|e| e.target),
            )
        }
        assert_eq!(targets.len(), if interrupt { 0 } else { n.min(3) as usize });
        targets.sort();
        targets.dedup();
        assert_eq!(targets.len(), if interrupt { 0 } else { n.min(3) as usize });
        assert_eq!(w.s.heroes[3].runtime.recasts, 2);
        let wait = w.s.heroes[3].runtime.recast_until - w.tick();
        go(&mut w, wait);
        assert_eq!(point(&mut w, 3, Slot::R, 500., 0.), Err(Reject::Cooldown));
    }
}

#[test]
fn credit_window_extension_keeps_longer_remainder_and_clamps_grants() {
    let mut w = game();
    at_pos(&mut w, 3, 0., 0.);
    aim(&mut w, 3, Slot::R, 300., 0.);
    for (n, remaining) in [(2, 13), (8, 10)] {
        let ticks = sec(n) - w.tick();
        go(&mut w, ticks);
        w.essence(3, true);
        let r = &w.s.heroes[3].runtime;
        assert_eq!(
            r.recast_until,
            if n == 2 {
                sec(15)
            } else {
                w.tick() + sec(remaining)
            }
        );
        assert_eq!(r.recasts, 3);
    }
}

#[test]
fn launch_and_recast_graph_does_not_require_a_specific_hero_name() {
    // Test-only swap of existing complete spell definitions. Neither the
    // selectable roster nor the shipped JSON is altered.
    let mut c = read_catalog(PACK).unwrap();
    let src = c.kits.iter().position(|k| k.key == "ahri").unwrap();
    let dst = c.kits.iter().position(|k| k.key == "lux").unwrap();
    c.kits[dst].spells[2] = c.kits[src].spells[2].clone();
    c.kits[dst].spells[4] = c.kits[src].spells[4].clone();
    assert!(!c.valid(), "missing passive time reference");
    c.kits[dst].spells[0] = c.kits[src].spells[0].clone();
    assert!(c.valid());
    let mut w = game();
    install_test_catalog(&mut w, c);
    let owner = at_pos(&mut w, 8, 0., 0.);
    let target = at_pos(&mut w, 0, 610., 0.);
    aim(&mut w, 8, Slot::W, 0., 0.);
    go(&mut w, ms(250) + 1);
    assert_eq!(w.s.shots.len(), 3);
    aim(&mut w, 8, Slot::R, 300., 0.);
    go(&mut w, ms(1000));
    let mana = w.s.heroes[8].mana;
    aim(&mut w, 8, Slot::R, 380., 0.);
    assert_eq!(w.s.heroes[8].mana, mana);
    assert_eq!(w.s.heroes[8].runtime.recasts, 1);
    go(&mut w, 10);
    w.settle(vec![Impact::basic(owner, target, 9000.)]).unwrap();
    assert_eq!(w.s.heroes[8].runtime.recasts, 2);
}

#[test]
fn authored_in_flight_policy_rejects_reservation_without_blocking_landed_recast() {
    let mut c = read_catalog(PACK).unwrap();
    let a = &mut c.kits.iter_mut().find(|k| k.key == "lux").unwrap().spells[3];
    let op = a.effects.iter_mut().find(|e| e.key == "detonate").unwrap();
    op.basic_effects[0] = BasicEffect::EndArea {
        if_in_flight: definitions::InFlight::Reject,
    };
    let mut w = game();
    install_test_catalog(&mut w, c);
    at_pos(&mut w, 8, 0., 0.);
    aim(&mut w, 8, Slot::E, 700., 0.);
    go(&mut w, 11);
    assert_eq!(point(&mut w, 8, Slot::E, 700., 0.), Err(Reject::Cooldown));
    assert!(!w.s.magic.flights.iter().next().unwrap().1.burst);
    go(&mut w, 20);
    assert_eq!(w.s.magic.areas.len(), 1);
    aim(&mut w, 8, Slot::E, 700., 0.);
    go(&mut w, 1);
    assert!(w.s.magic.areas.is_empty());
}
