//! Run the same full definitions as candidates and as registered preview kits.
use super::{
    p3_candidates::{cast, full, order},
    *,
};
use sha2::{Digest, Sha256};
mod veigar;

fn trained(seat: u8, champ: Champion) -> World {
    let mut w = full(&[(seat, champ)]);
    let r = &w.rules.general;
    w.grant(seat as usize, 0., 5. * r.xp_start + 10. * r.xp_step);
    for s in Slot::ALL {
        order(&mut w, seat, CommandKind::Learn(s));
    }
    go(&mut w, 1);
    assert_eq!(w.s.heroes[seat as usize].rank, [1; 4]);
    w
}

fn contract(champ: Champion) {
    let w = full(&[(0, champ)]);
    let iter = std::iter::once(w.rules.passive(champ))
        .chain(Slot::ALL.map(|s| w.rules.spell(champ, s).unwrap()));
    for (slot, def) in iter.enumerate() {
        def.validate(champ.key(), slot).unwrap();
        for n in 0..def.effects.len() {
            let mut bad = def.clone();
            bad.effects[n]
                .basic_effects
                .push(def.effects[n].basic_effects[0].clone());
            assert!(
                !bad.valid(champ.key(), slot),
                "duplicate operation {} {}",
                def.name,
                n
            );
            let mut bad = def.clone();
            bad.effects.remove(n);
            assert!(
                !bad.valid(champ.key(), slot),
                "deleted operation {} {}",
                def.name,
                n
            );
        }
    }
}

#[test]
fn amumu_all_slots_have_complete_owners() {
    contract(Champion::Amumu)
}
#[test]
fn kassadin_all_slots_have_complete_owners() {
    contract(Champion::Kassadin)
}
#[test]
fn blitzcrank_contract() {
    contract(Champion::Blitzcrank)
}

#[test]
fn amumu_loses_tracking_but_finishes_at_the_last_known_endpoint() {
    for distance in [1999., 2000., 2100.] {
        let mut w = trained(0, Champion::Amumu);
        let a = at_pos(&mut w, 0, 0., 0.);
        let b = at_pos(&mut w, 5, 740., 0.);
        aim(&mut w, 0, Slot::Q, 1000., 0.);
        go(&mut w, 21);
        let last = w.s.heroes[0].runtime.dash.as_ref().unwrap().end;
        at_pos(&mut w, 5, distance, 0.);
        go(&mut w, 1);
        assert_eq!(w.dash_reveals(Team::Blue, &w.s.units[b]), distance < 2000.);
        let dash = w.s.heroes[0].runtime.dash.as_ref().unwrap();
        assert_eq!(
            dash.end,
            if distance < 2000. {
                w.s.units[b].pos
            } else {
                last
            }
        );
        check_resume(&mut w, 40);
        if distance >= 2000. {
            assert!(w.s.units[a].pos.distance(last) < 1.);
        }
    }
}

#[test]
fn kassadin_has_minion_collision_immunity_and_blink_obeys_root() {
    for c in [Champion::Kassadin, Champion::Nasus] {
        let mut cfg = Config::combat_rift(31);
        cfg.roster[0] = c;
        let mut w = super::p3_candidates::scenario(cfg);
        let pos = rift().reachable(Point::ZERO, 70., Team::Blue);
        let a = at_pos(&mut w, 0, pos.x, pos.y);
        w.s.units[a].previous = pos + Point::new(-5., 0.);
        let mut minion =
            state::Unit::blank(Kind::Melee, Team::Red, pos + Point::new(20., 0.), 90001);
        minion.previous = minion.pos;
        minion.path_radius = 35.;
        minion.hp = 400.;
        minion.max_hp = 400.;
        let b = w.s.units.insert(minion);
        w.rebuild_index();
        let dist = w.s.units[b].pos.distance(pos);
        w.separate();
        assert_eq!(
            w.s.units[b].pos.distance(w.s.units[a].pos) > dist,
            c != Champion::Kassadin
        );
    }
    let mut w = trained(0, Champion::Kassadin);
    let a = w.actor(0);
    w.s.units[a].root = w.tick() + 20;
    assert!(!w.actions(0).cast[3]);
    assert_eq!(point(&mut w, 0, Slot::R, 0., 0.), Err(Reject::Disabled));
}

#[test]
fn blitzcrank_corrupt_charge_is_rejected_and_respawn_cannot_inherit_a_hit() {
    let mut w = trained(0, Champion::Blitzcrank);
    let a = w.actor(0);
    let b = w.actor(5);
    basic(&mut w, a, b);
    let mut bad = restored(&w);
    bad.s.effects.marks.get_mut(&b).unwrap()[0].stacks = 2;
    assert!(matches!(
        World::restore_using(bad.route(), &bad.snapshot().unwrap(), bad.rules.clone()),
        Err(Reject::InvalidSnapshot)
    ));
    w.s.units[b].life += 1;
    go(&mut w, ms(1000) + 1);
    assert!(w.trace().iter().all(|h| h.target != b));
    assert!(w.s.effects.marks_on(b).is_empty());
}

#[test]
fn incompatible_sibling_and_stacked_cost_still_fail_closed() {
    let mut k = super::v3_scenarios::submitted(Champion::Kassadin);
    k.spells[4]
        .cost
        .by_stack
        .as_mut()
        .unwrap()
        .counter
        .push('_');
    assert!(
        k.spells[4]
            .validate("kassadin", 4)
            .unwrap_err()
            .contains("cost.by_stack")
    );
    let mut k = super::v3_scenarios::submitted(Champion::Amumu);
    k.spells[2].name.push('_');
    assert!(
        k.validate_attack_delivery(&shared_rules().champions)
            .is_err()
    );
}

#[test]
fn veigar_edge_knocks_down_an_active_dash_only_at_contact() {
    let mut w = trained(5, Champion::Veigar);
    at_pos(&mut w, 5, -550., 0.);
    let id = at_pos(&mut w, 3, 210., 0.);
    w.s.heroes[3].rank[3] = 1;
    w.s.heroes[3].level = 6;
    cast(&mut w, 5, Slot::E, None);
    go(&mut w, ms(250) + ms(500) + 1);
    assert_eq!(w.s.units[id].stunned, 0);
    aim(&mut w, 3, Slot::R, 650., 0.);
    assert!(w.s.heroes[3].runtime.dash.is_some());
    for _ in 0..8 {
        go(&mut w, 1);
        if w.s.units[id].stunned > w.tick() {
            assert!(w.s.heroes[3].runtime.dash.is_none());
            return;
        }
    }
    panic!("edge never stopped dash");
}

#[test]
fn accelerating_execute_tracks_health_at_impact_and_resumes_in_flight() {
    for hp in [2000., 1000., 600.] {
        let mut w = trained(0, Champion::Veigar);
        let a = at_pos(&mut w, 0, 0., 0.);
        let b = at_pos(&mut w, 5, 640., 0.);
        w.s.units[b].mr = 0.;
        w.s.units[b].max_hp = 2000.;
        w.s.units[b].hp = 2000.;
        let def = w.rules.spell(Champion::Veigar, Slot::R).unwrap();
        assert!(def.valid("veigar", 4));
        for k in ["acceleration", "max_speed"] {
            let mut missing = def.clone();
            missing.stats.remove(k);
            assert!(!missing.valid("veigar", 4));
        }
        cast(&mut w, 0, Slot::R, Some(b));
        go(&mut w, ms(250) + 1);
        let x = w.s.shots.iter().find(|p| p.owner == a).unwrap().pos.x;
        let mut copy = restored(&w);
        let mut contacts = 0;
        for step in 1..=25 {
            let t = step as f64 * DT;
            for g in [&mut w, &mut copy] {
                g.s.units[b].hp = hp;
                go(g, 1);
            }
            assert_eq!(w.hash(), copy.hash());
            let expected = x + 500. * t + 2000. * t * t;
            if expected < 640. {
                let shot = w.s.shots.iter().find(|p| p.owner == a).unwrap();
                assert!((shot.pos.x - expected).abs() < 1e-7);
            }
            for h in w.trace().iter().filter(|h| h.target == b) {
                contacts += 1;
                assert!(expected >= 640.);
                let amount = 175. * (1. + 1.5 * (1. - hp / 2000.)).min(2.);
                assert!((h.loss - amount).abs() < 1e-7, "{} vs {amount}", h.loss);
            }
        }
        assert_eq!(contacts, 1);
    }
}

#[test]
fn starcall_interception_stops_the_real_return_without_healing() {
    use crate::intercept::{Barrier, Center};
    let mut w = super::v3_scenarios::scene(Champion::Soraka);
    at_pos(&mut w, 5, 700., 0.);
    let blocker = at_pos(&mut w, 6, 600., 500.);
    w.register_barrier(Barrier {
        owner: blocker,
        owner_life: w.s.units[blocker].life,
        center: Center::Fixed(Point::new(350., 0.)),
        radius: 65.,
        start: 0,
        until: 100,
        remaining: 1,
        only: None,
    })
    .unwrap();
    aim(&mut w, 0, Slot::Q, 700., 0.);
    go(&mut w, ms(1250));
    assert!(w.s.heroes[0].runtime.returning.is_some());
    let mut copy = restored(&w);
    for game in [&mut w, &mut copy] {
        go(game, ms(650));
        assert!(game.s.heroes[0].runtime.returning.is_none());
        assert!(game.s.heroes[0].runtime.rejuvenation.is_none());
        assert!(game.s.magic.flights.is_empty());
    }
    assert_eq!(w.hash(), copy.hash());
}

#[test]
fn starcall_returns_at_its_own_speed_in_the_partial_fixture() {
    // This isolates travel only. Full admission still requires ground vision.
    let mut w = super::v3_scenarios::scene(Champion::Soraka);
    at_pos(&mut w, 5, 770., 0.);
    aim(&mut w, 0, Slot::Q, 770., 0.);
    for _ in 0..50 {
        go(&mut w, 1);
        if w.s.heroes[0].runtime.returning.is_some() {
            break;
        }
    }
    assert_eq!(w.s.shots.iter().filter(|s| s.speed == 1400.).count(), 1);
    let mut copy = restored(&w);
    let mut ticks = 0;
    while w.s.heroes[0].runtime.rejuvenation.is_none() && ticks < 25 {
        go(&mut w, 1);
        go(&mut copy, 1);
        assert_eq!(w.hash(), copy.hash());
        ticks += 1;
    }
    assert!(w.s.heroes[0].runtime.rejuvenation.is_some());
    assert!((16..=17).contains(&ticks));
}

#[test]
fn splash_length_does_not_supply_a_missing_angle() {
    let w = full(&[(0, Champion::Malphite)]);
    let d = w.rules.spell(Champion::Malphite, Slot::W).unwrap();
    assert_eq!(d.value("cone_range", 1), Some(400.));
    assert!(d.value("cone_angle", 1).is_none());
    assert!(!d.valid("malphite", 2));
}

#[test]
fn blitzcrank_hook_distinguishes_body_tip_and_large_targets() {
    for (x, y, radius, expected) in [
        (700., 125., 60., true),
        (700., 131., 60., false),
        (1114., 29., 60., true),
        (1114., 31., 60., false),
        (1116., 0., 95., false),
        (1116., 0., 100., true),
        (1121., 0., 100., false),
    ] {
        let mut w = trained(0, Champion::Blitzcrank);
        let a = at_pos(&mut w, 0, 0., 0.);
        let b = at_pos(&mut w, 5, x, y);
        w.s.units[b].radius = radius;
        w.s.units[b].mr = 0.;
        w.s.units[a].sight = 0.;
        w.rebuild_index();
        aim(&mut w, 0, Slot::Q, 1115., 0.);
        let mut landed = false;
        for _ in 0..36 {
            let t = w.tick();
            go(&mut w, 1);
            if let Some(h) = w.trace().iter().find(|h| h.target == b) {
                assert!(expected, "unexpected hit {x} {y} {radius}");
                assert_eq!(h.loss, 110.);
                assert!(!w.actions(0).locomotion);
                assert!(w.s.units[b].pushed.is_some());
                assert!(w.visible(Team::Blue, &w.s.units[b]));
                let mut copy = restored(&w);
                while w.s.units[b].pushed.is_some() {
                    assert!(w.tick() <= t + ms(1000));
                    go(&mut w, 1);
                    go(&mut copy, 1);
                    assert_eq!(w.hash(), copy.hash());
                }
                assert!(!w.visible(Team::Blue, &w.s.units[b]));
                assert!((w.s.units[b].pos.len() - 75.).abs() < 1e-5);
                assert!(w.actions(0).locomotion);
                landed = true;
                break;
            }
        }
        assert_eq!(landed, expected, "{x} {y} {radius}");
    }
}

#[test]
fn blitzcrank_mark_reapply_keeps_phase_and_only_new_stacks_need_ready() {
    for seat in [0, 5] {
        let mut w = trained(seat, Champion::Blitzcrank);
        let a = at_pos(&mut w, seat, 0., 0.);
        let b = at_pos(&mut w, (seat + 5) % 10, 140., 0.);
        w.s.units[b].mr = 0.;
        w.s.units[b].max_hp = 5000.;
        w.s.units[b].hp = 5000.;
        let start = w.tick();
        basic(&mut w, a, b);
        go(&mut w, 9);
        basic(&mut w, a, b);
        go(&mut w, 1);
        cast(&mut w, seat, Slot::R, None);
        go(&mut w, 1);
        basic(&mut w, a, b);
        let mut copy = restored(&w);
        let mut times = Vec::new();
        let mut active = 0;
        let mut digest = Sha256::new();
        while w.tick() < start + ms(3100) {
            let t = w.tick();
            go(&mut w, 1);
            go(&mut copy, 1);
            assert_eq!(w.hash(), copy.hash());
            for e in w.trace().iter().filter(|e| e.target == b) {
                if e.loss == 275. {
                    assert!(w.s.units[b].silence > w.tick());
                    active += 1;
                } else {
                    assert!(
                        (e.loss - (50. + w.s.heroes[seat as usize].max_mana * 0.02)).abs() < 1e-7
                    );
                    times.push(t - start);
                }
                digest.update(bincode::serialize(&(t, e.loss)).unwrap());
            }
        }
        assert_eq!(active, 1);
        assert_eq!(times, [ms(1000), ms(2000)]);
        assert!(w.s.effects.marks_on(b).is_empty());
        println!("P33_TRACE blitzcrank {seat} {:x}", digest.finalize());
    }
}

#[test]
fn blitzcrank_overdrive_barrier_and_power_fist() {
    let mut w = trained(0, Champion::Blitzcrank);
    let a = at_pos(&mut w, 0, 0., 0.);
    let b = at_pos(&mut w, 5, 130., 0.);
    w.s.units[b].armor = 0.;
    let cap = w.s.units[a].max_hp;
    w.s.units[a].hp = cap * 0.3 + 70.;
    w.settle(vec![Impact::spell(b, a, 110., DamageType::True)])
        .unwrap();
    assert!((w.trace()[0].absorbed - 40.).abs() < 1e-7);
    let old = w.s.units[a].attack_speed;
    cast(&mut w, 0, Slot::W, None);
    go(&mut w, ms(2900) + 1);
    assert!((w.s.units[a].haste - 0.1).abs() < 1e-8);
    assert!(w.s.units[a].attack_speed > old);
    go(&mut w, sec(5) - ms(2900));
    assert_eq!(w.s.units[a].slow, 0.3);
    assert_eq!(w.s.units[a].attack_speed, old);
    let ad = w.s.units[a].ad;
    cast(&mut w, 0, Slot::E, None);
    order(&mut w, 0, CommandKind::Attack(b));
    let mut damage = 0.;
    for _ in 0..20 {
        go(&mut w, 1);
        damage += w
            .trace()
            .iter()
            .filter(|e| e.target == b)
            .map(|e| e.loss)
            .sum::<f64>();
    }
    assert!((damage - 2. * ad).abs() < 1e-7, "{damage} / {ad}");
    assert!(w.s.units[b].stunned > w.tick());
    assert!(w.s.heroes[0].ready[2] > w.tick());
}
#[test]
fn amumu_activation_contact_and_refresh() {
    for seat in [0, 5] {
        let mut w = trained(seat, Champion::Amumu);
        let i = seat as usize;
        let enemy = (seat + 5) % 10;
        let a = at_pos(&mut w, seat, 0., 0.);
        let b = at_pos(&mut w, enemy, 145., 0.);
        let c = at_pos(&mut w, enemy + 1, 620., 0.);
        w.s.units[b].mr = 0.;
        w.s.units[b].hp = 5000.;
        w.s.units[b].max_hp = 5000.;
        let mut digest = Sha256::new();
        cast(&mut w, seat, Slot::W, None);
        go(&mut w, 1);
        assert_eq!(w.trace().iter().filter(|e| e.target == b).count(), 1);
        assert_eq!(w.trace().iter().find(|e| e.target == b).unwrap().loss, 30.);
        let last = w.s.heroes[i].mana;
        at_pos(&mut w, enemy + 1, 180., 0.);
        go(&mut w, 1);
        assert!(w.trace().is_empty());
        basic(&mut w, a, b);
        let mut copy = restored(&w);
        let mut pulses = 0;
        for elapsed in 2..=ms(3500) {
            go(&mut w, 1);
            go(&mut copy, 1);
            assert_eq!(w.trace(), copy.trace());
            let loss: Vec<_> = w
                .trace()
                .iter()
                .filter(|e| e.target == b)
                .map(|e| e.loss)
                .collect();
            if !loss.is_empty() {
                pulses += 1;
                assert_eq!(elapsed, ms(pulses * 500));
                assert_eq!(loss, [30., 3.]);
                assert_eq!(w.trace().iter().filter(|e| e.target == c).count(), 1);
                digest.update(bincode::serialize(&(elapsed, loss)).unwrap());
            }
        }
        assert_eq!(w.hash(), copy.hash());
        assert_eq!(pulses, 7);
        assert!(w.s.heroes[i].mana < last);
        cast(&mut w, seat, Slot::W, None);
        go(&mut w, 1);
        assert!(w.s.magic.areas.is_empty());
        println!("P33_TRACE amumu {seat} {:x}", digest.finalize());
    }
}

#[test]
fn amumu_retaliation_and_ultimate() {
    let mut w = trained(0, Champion::Amumu);
    let a = at_pos(&mut w, 0, 0., 0.);
    let b = at_pos(&mut w, 5, 260., 0.);
    let c = at_pos(&mut w, 6, 510., 0.);
    for id in [a, b, c] {
        w.s.units[id].mr = 0.;
        w.s.units[id].armor = 0.;
    }
    cast(&mut w, 0, Slot::E, None);
    go(&mut w, ms(250) + 1);
    assert_eq!(
        w.trace()
            .iter()
            .filter(|h| h.source == a)
            .map(|h| (h.target, h.loss))
            .collect::<Vec<_>>(),
        [(b, 65.)]
    );
    let ready = w.s.heroes[0].ready[2];
    w.settle(vec![Impact::basic(b, a, 30.)]).unwrap();
    assert_eq!(w.trace().last().unwrap().loss, 25.);
    assert_eq!(w.s.heroes[0].ready[2] + ms(750), ready);
    cast(&mut w, 0, Slot::R, None);
    go(&mut w, ms(250) + 1);
    for id in [b, c] {
        let hits: Vec<_> = w.trace().iter().filter(|e| e.target == id).collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].loss, 200.);
        assert!(w.s.units[id].stunned > w.tick());
    }
    w.settle(vec![Impact::spell(w.actor(1), b, 100., DamageType::Magic)])
        .unwrap();
    assert_eq!(w.trace().last().unwrap().loss, 10.);
}

#[test]
fn kassadin_passive_and_empowered_hits_are_exclusive() {
    let mut w = trained(0, Champion::Kassadin);
    let a = at_pos(&mut w, 0, 0., 0.);
    let b = at_pos(&mut w, 5, 100., 0.);
    assert!(w.s.units[a].pass_through);
    w.s.units[b].mr = 0.;
    for active in [false, true] {
        if active {
            cast(&mut w, 0, Slot::W, None);
        }
        order(&mut w, 0, CommandKind::Attack(b));
        let mut magic = vec![];
        for _ in 0..20 {
            go(&mut w, 1);
            for e in w
                .trace()
                .iter()
                .filter(|h| h.target == b && h.context.unwrap().damage_type == DamageType::Magic)
            {
                magic.push(e.loss);
            }
        }
        assert_eq!(magic, [if active { 50. } else { 25. }]);
    }
}

#[test]
fn amumu_dash_intercept_and_q_hit() {
    let mut w = trained(0, Champion::Amumu);
    at_pos(&mut w, 0, 0., 0.);
    let v = at_pos(&mut w, 5, 570., 0.);
    w.s.units[v].mr = 0.;
    cast(&mut w, 0, Slot::Q, Some(v));
    let mut landed = false;
    for _ in 0..34 {
        go(&mut w, 1);
        if let Some(h) = w.trace().iter().find(|x| x.target == v) {
            assert!(!landed);
            assert_eq!(h.loss, 70.);
            assert!(w.s.units[v].stunned > w.tick());
            assert!(w.s.heroes[0].runtime.dash.is_some());
            landed = true;
        }
    }
    assert!(landed);
    let mut w = trained(5, Champion::Amumu);
    at_pos(&mut w, 5, 0., 0.);
    let dash = at_pos(&mut w, 3, 120., 0.);
    w.s.heroes[3].rank[3] = 1;
    w.s.heroes[3].level = 6;
    cast(&mut w, 5, Slot::R, None);
    go(&mut w, ms(250) - 1);
    aim(&mut w, 3, Slot::R, 480., 0.);
    go(&mut w, 1);
    assert!(w.s.heroes[3].runtime.dash.is_some());
    go(&mut w, 1);
    assert!(w.s.units[dash].stunned > w.tick());
    assert!(w.s.heroes[3].runtime.dash.is_none());
}

#[test]
fn kassadin_sphere_only_interrupts_at_eligible_contact() {
    for immune in [false, true] {
        let mut w = trained(5, Champion::Kassadin);
        let a = at_pos(&mut w, 5, 0., 0.);
        let v = at_pos(&mut w, 2, 500., 0.);
        w.s.heroes[2].rank[1] = 1;
        aim(&mut w, 2, Slot::W, 500., 0.);
        if immune {
            w.s.units[v].immune_until = 100;
        }
        cast(&mut w, 5, Slot::Q, Some(v));
        go(&mut w, 10);
        assert!(w.s.heroes[2].runtime.phase.is_some());
        assert_eq!(w.s.units[a].magic_only, 80.);
        let mut copy = restored(&w);
        let mut impacts = 0;
        for _ in 0..12 {
            go(&mut w, 1);
            go(&mut copy, 1);
            impacts += w
                .trace()
                .iter()
                .filter(|h| h.target == v && h.loss > 0.)
                .count();
            assert_eq!(w.hash(), copy.hash());
        }
        assert_eq!(impacts, 1);
        assert_eq!(w.s.heroes[2].runtime.phase.is_some(), immune);
        assert_eq!(w.s.units[v].silence, 0);
    }
}

#[test]
fn kassadin_stacked_blink_and_nearby_refund() {
    for seat in [0, 5] {
        let mut w = trained(seat, Champion::Kassadin);
        let i = usize::from(seat);
        let enemy = (seat + 5) % 10;
        at_pos(&mut w, seat, 0., 0.);
        let front = at_pos(&mut w, enemy, 300., 0.);
        let back = at_pos(&mut w, enemy + 1, -300., 0.);
        w.s.units[front].mr = 0.;
        w.s.units[front].max_hp = 5000.;
        w.s.units[front].hp = 5000.;
        aim(&mut w, seat, Slot::E, 500., 0.);
        let ready = w.s.heroes[i].ready[2];
        let other = if seat == 0 { 8 } else { 3 };
        at_pos(&mut w, other, 500., 500.);
        w.s.heroes[other as usize].rank[0] = 1;
        aim(&mut w, other, Slot::Q, 1600., 500.);
        assert_eq!(w.s.heroes[i].ready[2] + ms(750), ready);
        go(&mut w, ms(250) + 1);
        assert!(w.s.units[front].slow_until > w.tick());
        assert_eq!(w.s.units[back].slow_until, 0);
        assert!(w.trace().iter().any(|h| h.target == front && h.loss == 70.));
        let mut digest = Sha256::new();
        let max = w.s.heroes[i].max_mana;
        for n in 0..=5u32 {
            w.s.heroes[i].mana = max;
            w.s.heroes[i].ready[3] = w.tick();
            aim(&mut w, seat, Slot::R, 260., 0.);
            let cost = 40. * f64::from(1 << n.min(4));
            assert_eq!(w.s.heroes[i].mana, max - cost);
            check_resume(&mut w, ms(250) + 1);
            let loss = w.trace().iter().find(|h| h.target == front).unwrap().loss;
            let expected = 80. + max * 0.02 + f64::from(n.min(4)) * (35. + max * 0.01);
            assert!((loss - expected).abs() < 1e-7);
            digest.update(bincode::serialize(&(n, cost, loss)).unwrap());
        }
        println!("P33_TRACE kassadin {seat} {:x}", digest.finalize());
    }
}

fn restored(w: &World) -> World {
    let bytes = w.snapshot().unwrap();
    if w.rules.candidates.is_empty() {
        World::restore(Route::new(18, 4), &bytes).unwrap()
    } else {
        World::restore_using(Route::new(18, 4), &bytes, w.rules.clone()).unwrap()
    }
}
fn check_resume(a: &mut World, ticks: u32) {
    let mut b = restored(a);
    for _ in 0..ticks {
        go(a, 1);
        go(&mut b, 1);
        assert_eq!(a.trace(), b.trace());
        assert_eq!(a.hash(), b.hash(), "tick {}", a.tick());
    }
}

#[test]
fn nasus_clocks_and_restore_boundaries() {
    for seat in [0u8, 5] {
        let enemy = (seat + 5) % 10;
        let mut w = full(&[(seat, Champion::Nasus)]);
        let i = usize::from(seat);
        let a = at_pos(&mut w, seat, 0., 0.);
        let b = at_pos(&mut w, enemy, 145., 0.);
        w.s.units[b].max_hp = 30000.;
        w.s.units[b].hp = 30000.;
        w.s.units[b].mr = 0.;
        super::p3_r::learn_form(&mut w, seat);
        for slot in [Slot::E, Slot::W] {
            order(&mut w, seat, CommandKind::Learn(slot));
        }
        cast(&mut w, seat, Slot::W, Some(b));
        go(&mut w, 42);
        assert!(w.s.units[b].cripple > 0.26);
        check_resume(&mut w, 12);
        cast(&mut w, seat, Slot::R, None);
        go(&mut w, 9);
        let until = w.s.heroes[i].runtime.form.unwrap().until;
        cast(&mut w, seat, Slot::E, Some(b));
        go(&mut w, 10);
        // The delayed field is already scheduled, but has not dealt damage.
        assert_eq!(w.s.magic.areas.len(), 2);
        assert!(w.s.magic.areas.iter().any(|area| area.start > w.tick()));
        assert_eq!(w.s.units[b].shred, 0.);
        let mut copy = restored(&w);
        let mut ticks = Vec::new();
        let mut digest = Sha256::new();
        while w.tick() <= until {
            let now = w.tick();
            if now == 91 {
                assert_eq!(w.s.magic.areas.len(), 2);
                copy = restored(&w);
            }
            if now == until {
                copy = restored(&w);
            }
            go(&mut w, 1);
            go(&mut copy, 1);
            assert_eq!(w.trace(), copy.trace());
            assert_eq!(w.hash(), copy.hash(), "tick {now}");
            for hit in w.trace().iter().filter(|h| h.source == a && h.target == b) {
                ticks.push((now, hit.loss));
            }
            let u = &w.s.units[b];
            digest.update(
                bincode::serialize(&(
                    now,
                    u.hp,
                    u.shred,
                    u.cripple,
                    w.s.units[a].radius,
                    w.s.heroes[i].ready,
                ))
                .unwrap(),
            );
        }
        assert_eq!(ticks.iter().filter(|(_, d)| *d == 10.).count(), 5);
        assert_eq!(ticks.iter().filter(|(_, d)| *d == 50.).count(), 1);
        assert_eq!(ticks.iter().filter(|(_, d)| *d == 120.).count(), 30);
        assert_eq!(ticks.last(), Some(&(until, 120.)));
        assert!(w.s.magic.areas.is_empty());
        println!("P33_TRACE nasus {seat} {:x}", digest.finalize());
        cast(&mut w, seat, Slot::Q, None);
        go(&mut w, 1);
        assert!(w.s.heroes[i].runtime.empowered.is_some());
        check_resume(&mut w, 5);
        order(&mut w, seat, CommandKind::Attack(b));
        go(&mut w, 1);
        assert!(w.s.units[a].swing.is_some());
        check_resume(&mut w, 15);
    }
}

#[test]
fn nasus_field_and_cleaver_expire_independently() {
    let mut w = full(&[(0, Champion::Nasus)]);
    w.grant(0, 5000., 0.);
    order(&mut w, 0, CommandKind::Buy(3071));
    go(&mut w, 1);
    assert!(w.s.heroes[0].items.contains(&3071));
    let a = at_pos(&mut w, 0, 0., 0.);
    let b = at_pos(&mut w, 5, 100., 0.);
    order(&mut w, 0, CommandKind::Learn(Slot::E));
    cast(&mut w, 0, Slot::E, Some(b));
    go(&mut w, 18);
    basic(&mut w, a, b);
    assert_eq!(w.s.units[b].shred, 0.30);
    assert!(w.s.units[b].carve_reduction > 0.);
    let expires = w.s.units[b].carve_until;
    at_pos(&mut w, 5, 1100., 0.);
    go(&mut w, ms(1100));
    assert_eq!(w.s.units[b].shred, 0.);
    assert!(w.s.units[b].carve_reduction > 0.);
    let wait = expires + 1 - w.tick();
    go(&mut w, wait);
    assert_eq!(w.s.units[b].carve_reduction, 0.);
}
