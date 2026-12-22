use crate::{state::*, *};
fn arena(champ: Champion) -> World {
    let mut cfg = Config::fixture(712);
    cfg.roster[0] = champ;
    let mut w = World::new(Route::new(9, 1), cfg).unwrap();
    for seat in [0usize, 5] {
        w.s.heroes[seat].rank = [1; 4];
        w.s.heroes[seat].level = 6;
        w.s.heroes[seat].skill_points = 0;
        let id = w.actor(seat as u8);
        let u = &mut w.s.units[id];
        u.pos = Point::new(if seat == 0 { 0. } else { 200. }, 0.);
        u.previous = u.pos;
    }
    w.rebuild_index();
    w
}
fn issue(w: &mut World, seat: u8, kind: CommandKind) {
    let seq = w.s.last_seq[seat as usize].unwrap_or(0) + 1;
    w.submit(
        w.seat(seat).unwrap(),
        Command {
            seat,
            route: w.route(),
            tick: w.tick(),
            seq,
            kind,
        },
    )
    .unwrap();
}
fn cast(w: &mut World, slot: Slot) {
    let id = w.actor(5);
    issue(
        w,
        0,
        CommandKind::Cast {
            slot,
            point: Point::new(1600., 0.),
            target: if slot == Slot::R && w.s.heroes[0].champion == Champion::Garen {
                Some(id)
            } else {
                None
            },
        },
    )
}
fn step(w: &mut World, n: u32) {
    assert_eq!(w.step_ticks(n), Ok(n))
}
#[test]
fn volley_consumes_each_arrow_but_one_damage_per_target() {
    let mut w = arena(Champion::Ashe);
    let id = w.actor(5);
    let u = &mut w.s.units[id];
    u.armor = 40.;
    u.radius = 100.;
    let hp = u.hp;
    w.s.heroes[0].bonus_ad = 10.;
    cast(&mut w, Slot::W);
    step(&mut w, ms(250));
    assert_eq!(w.s.shots.len(), 0);
    step(&mut w, 1);
    assert_eq!(w.s.shots.len(), 7);
    step(&mut w, 6);
    assert_eq!(w.s.shots.len(), 0);
    let u = &w.s.units[id];
    assert_eq!(hp - u.hp, 50.);
    assert!(u.slow_until > w.tick());
    assert!(u.moving_speed(w.tick()) < u.ms);
}
#[test]
fn hawkshot_provides_temporary_sight_and_recharges() {
    let mut w = arena(Champion::Ashe);
    let id = w.actor(5);
    w.s.units[id].pos = Point::new(1710., 0.);
    w.rebuild_index();
    assert!(!w.visible(Team::Blue, &w.s.units[id]));
    w.s.heroes[0].e_charges = 1;
    cast(&mut w, Slot::E);
    step(&mut w, 90);
    assert_eq!(w.s.heroes[0].e_charges, 0);
    assert!(w.visible(Team::Blue, &w.s.units[id]));
    step(&mut w, 360);
    assert!(!w.visible(Team::Blue, &w.s.units[id]));
    step(&mut w, 5000);
    assert_eq!(w.s.heroes[0].e_charges, 1);
}
#[test]
fn crystal_arrow_stops_on_champion_and_splashes() {
    let mut w = arena(Champion::Ashe);
    let id = w.actor(5);
    let splash = w.actor(6);
    w.s.units[splash].pos = Point::new(260., 260.);
    w.s.units[id].mr = 0.;
    w.s.units[splash].mr = 0.;
    let start = w.s.units[id].hp;
    let mut creep = Unit::blank(Kind::Melee, Team::Red, Point::new(80., 0.), 42);
    creep.hp = 500.;
    creep.max_hp = 500.;
    let creep = w.s.units.insert(creep);
    cast(&mut w, Slot::R);
    step(&mut w, ms(400));
    assert_eq!(start - w.s.units[id].hp, 200.);
    assert!(w.s.units[id].stunned >= sec(1));
    assert_eq!(w.s.units[splash].max_hp - w.s.units[splash].hp, 200.);
    assert_eq!(w.s.units[splash].stunned, 0);
    assert_eq!(w.s.units[creep].hp, 300.);
}
#[test]
fn focus_five_arrows_one_on_hit() {
    let mut w = arena(Champion::Ashe);
    let id = w.actor(5);
    let me = w.actor(0);
    w.s.heroes[0].focus = 4;
    w.s.heroes[0].focus_decay_ms = 8000;
    w.s.heroes[0].on_hit = 15.;
    w.s.units[id].armor = 0.;
    let hp = w.s.units[id].hp;
    cast(&mut w, Slot::Q);
    issue(&mut w, 0, CommandKind::Attack(id));
    step(&mut w, ms(410));
    assert!(w.s.units[me].attack_speed > 0.658);
    assert_eq!(w.s.heroes[0].focus, 0);
    step(&mut w, ms(415));
    let u = &w.s.units[id];
    let hits: Vec<_> = w
        .observe(0)
        .unwrap()
        .events
        .into_iter()
        .filter(|e| e.kind == EventKind::Hit && e.target == Some(id))
        .collect();
    assert_eq!(hits.len(), 5);
    assert_eq!(hits.iter().filter(|e| e.value > 20.).count(), 1);
    let damage: f64 = hits.iter().map(|e| e.value).sum();
    let enemy = &w.s.heroes[5];
    let def = &w.rules.champions[enemy.champion as usize];
    let regen = (def.hp5 + def.hp5_up * w.rules.general.growth(enemy.level)) / 10.;
    assert!((damage - (hp - u.hp + regen)).abs() < 1e-8);
    assert!(
        (damage - (59. * 1.1 + 15.)).abs() < 0.0001,
        "damage {damage}"
    );
}
#[test]
fn garen_q_arms_without_swinging_then_commits_at_the_window_boundary() {
    let mut w = arena(Champion::Garen);
    let a = w.actor(0);
    let b = w.actor(5);
    cast(&mut w, Slot::Q);
    step(&mut w, 1);
    let until = w.s.heroes[0].q_until;
    assert_eq!(until, ms(4500));
    assert!(w.s.units[a].swing.is_none());
    assert!(
        w.observe(0)
            .unwrap()
            .units
            .iter()
            .find(|u| u.id == a)
            .unwrap()
            .garen_q_active
    );
    step(&mut w, until - 2);
    issue(&mut w, 0, CommandKind::Attack(b));
    step(&mut w, 1);
    let started = w.s.units[a].swing.unwrap();
    assert_eq!(started.garen_q_rank, Some(1));
    assert_eq!(started.finish, until - 1 + ms(315));
    let next = w.s.units[a].attacks_at;
    let hp = w.s.units[b].hp;
    issue(&mut w, 0, CommandKind::Move(Point::new(-500., 0.)));
    assert_eq!(w.cast(0, Slot::E, Point::ZERO, None), Err(Reject::Disabled));
    step(&mut w, started.finish - until);
    assert_eq!(w.s.units[a].pos, Point::ZERO);
    assert_eq!(w.s.units[b].hp, hp);
    step(&mut w, 1);
    assert!(w.s.units[b].silence > w.tick());
    assert!(w.s.units[b].hp < hp);
    assert_eq!(w.s.heroes[0].q_until, 0);
    step(&mut w, 1);
    assert!(w.s.units[a].pos.x < 0.);
    assert_eq!(w.s.units[a].attacks_at, next);
    assert!(next > w.tick());
}

#[test]
fn garen_q_commit_survives_control_but_does_not_retarget() {
    for dead in [true, false] {
        let mut w = arena(Champion::Garen);
        let a = w.actor(0);
        let b = w.actor(5);
        cast(&mut w, Slot::Q);
        issue(&mut w, 0, CommandKind::Attack(b));
        step(&mut w, 1);
        w.s.units[a].stunned = 50;
        w.s.units[a].interrupt_basic();
        if dead {
            w.s.units[b].hp = 0.
        } else {
            w.s.units[b].untargetable = 50
        }
        step(&mut w, 21);
        assert_eq!(w.s.units[b].silence > w.tick(), !dead);
        assert!(w.s.units[a].swing.is_none());
    }
}

#[test]
fn garen_cleanses_and_silences() {
    let mut w = arena(Champion::Garen);
    let id = w.actor(5);
    let me = w.actor(0);
    w.s.units[me].slow = 0.3;
    w.s.units[me].slow_until = 80;
    cast(&mut w, Slot::Q);
    issue(&mut w, 0, CommandKind::Attack(id));
    step(&mut w, 1);
    assert!(w.s.units[me].moving_speed(0) > 340.);
    step(&mut w, 21);
    assert!(w.s.units[id].silence > w.tick());
    let h = w.s.heroes[5].mana;
    issue(
        &mut w,
        5,
        CommandKind::Cast {
            slot: Slot::Q,
            point: Point::ZERO,
            target: None,
        },
    );
    step(&mut w, 1);
    assert_eq!(h, w.s.heroes[5].mana);
    assert!(
        w.observe(5)
            .unwrap()
            .events
            .iter()
            .any(|v| v.kind == EventKind::Rejected(Reject::Disabled))
    )
}
#[test]
fn garen_w_shield_and_passive() {
    let mut w = arena(Champion::Garen);
    let me = w.actor(0);
    w.s.units[me].hp = 350.;
    cast(&mut w, Slot::W);
    step(&mut w, 1);
    assert_eq!(w.s.units[me].shield, 65.);
    step(&mut w, 59);
    assert!(w.s.units[me].hp > 352.);
    assert_eq!(w.s.units[me].shield, 0.);
}
#[test]
fn judgment_damages_shreds_and_can_recast() {
    let mut w = arena(Champion::Garen);
    let id = w.actor(5);
    cast(&mut w, Slot::E);
    step(&mut w, 162);
    assert!(w.s.units[id].shred_until > w.tick());
    assert!(w.s.units[id].hp < w.s.units[id].max_hp);
    cast(&mut w, Slot::E);
    step(&mut w, 1);
    assert!(w.s.heroes[0].spin.is_none());
}
#[test]
fn justice_uses_missing_hp_and_ignores_resistances() {
    let mut w = arena(Champion::Garen);
    let id = w.actor(5);
    let t = &mut w.s.units[id];
    t.hp = 400.;
    t.max_hp = 600.;
    t.mr = 500.;
    t.armor = 500.;
    cast(&mut w, Slot::R);
    step(&mut w, ms(435));
    assert_eq!(w.s.units[id].hp, 400.);
    step(&mut w, 1);
    assert_eq!(w.s.units[id].hp, 225.);
}
#[test]
fn item_recipes_are_atomic() {
    let mut w = World::new(Route::new(1, 1), Config::fixture(9001)).unwrap();
    w.s.heroes[0].gold = 1100.;
    for item in [1001, 1042, 1042, 3006] {
        issue(&mut w, 0, CommandKind::Buy(item));
    }
    step(&mut w, 1);
    let h = w.observe(0).unwrap().me;
    assert_eq!(h.items, [3006, 0, 0, 0, 0, 0]);
    assert_eq!(h.gold, 0.);
    assert_eq!(h.ms, 370.);
    assert!((h.attack_speed - 0.658 * 1.3).abs() < 1e-8);
    issue(&mut w, 0, CommandKind::Buy(1036));
    step(&mut w, 1);
    assert_eq!(w.observe(0).unwrap().me.items, h.items)
}

#[test]
fn move_before_and_after_basic_launch() {
    // The command phase runs before release_basic at the same tick.
    for seat in [0u8, 1, 5] {
        for offset in [-4i32, -3, -2, -1, 0, 1, 3, 7, 12] {
            let mut w = World::new(Route::new(1, 1), Config::fixture(42)).unwrap();
            let attacker = w.actor(seat);
            let origin = Point::ZERO;
            w.s.units[attacker].pos = origin;
            let distance = if seat == 1 { 150. } else { 550. };
            let mut m = Unit::blank(
                Kind::Melee,
                Team::of(seat).opp(),
                Point::new(distance, 0.),
                100,
            );
            m.radius = 48.;
            m.max_hp = 500.;
            m.hp = 500.;
            let victim = w.s.units.insert(m);
            w.rebuild_index();
            issue(&mut w, seat, CommandKind::Attack(victim));
            step(&mut w, 1);
            let release = w.s.units[attacker].swing.unwrap().finish;
            let ready = w.s.units[attacker].attacks_at;
            let click = release.checked_add_signed(offset).unwrap();
            step(&mut w, click - 1);
            if offset == 1 && seat != 1 {
                assert!(w.s.shots.iter().any(|p| p.owner == attacker));
                assert_eq!(w.s.units[victim].hp, 500.);
            }
            issue(&mut w, seat, CommandKind::Move(Point::new(-900., 0.)));
            step(&mut w, 40);
            let committed = offset >= -1; // Last 33 ms, including the release tick.
            let events = w.observe(seat).unwrap().events;
            let count = |kind| {
                events
                    .iter()
                    .filter(|e| {
                        e.kind == kind && e.source == Some(attacker) && e.target == Some(victim)
                    })
                    .count()
            };
            assert_eq!(count(EventKind::Basic), 1);
            assert_eq!(count(EventKind::BasicRelease), usize::from(committed));
            let hits = count(EventKind::Hit);
            assert_eq!(
                hits,
                usize::from(committed),
                "seat={seat} release={release} click={click}"
            );
            assert_eq!(w.s.units[victim].hp < 500., committed);
            assert!(w.s.units[attacker].pos.x < 0.);
            if committed {
                assert_eq!(w.s.units[attacker].attacks_at, ready);
            }
            if offset == 1 {
                println!(
                    "seat {seat}: release {release}, click {click}, next attack {ready}, hits {hits}"
                );
            }
        }
    }
}

#[test]
fn levels_growth_and_attack_cancellation() {
    let mut w = World::new(Route::new(22, 1), Config::fixture(73)).unwrap();
    let target = w.actor(5);
    let me = w.actor(0);
    w.s.units[me].pos = Point::ZERO;
    w.s.units[target].pos = Point::new(588., 0.);
    w.rebuild_index();
    issue(&mut w, 0, CommandKind::Attack(target));
    step(&mut w, 1);
    assert!(w.s.units[me].swing.is_some());
    issue(&mut w, 0, CommandKind::Stop);
    step(&mut w, 30);
    assert_eq!(w.s.shots.len(), 0);
    assert_eq!(w.s.units[target].hp, w.s.units[target].max_hp);
    w.grant(0, 0., 280.);
    assert_eq!(w.s.heroes[0].level, 2);
    assert!((w.s.units[me].ad - 61.16).abs() < 1e-8);
    w.grant(0, 0., 100000.);
    assert_eq!(w.s.heroes[0].level, 18);
    assert_eq!(w.s.units[me].ad, 110.);
}

#[test]
fn simultaneous_deaths_and_trace() {
    use crate::combat::{DamageType, Impact};
    let mut w = arena(Champion::Ashe);
    let (a, b) = (w.actor(0), w.actor(5));
    w.s.units[a].hp = 51.;
    w.s.units[b].hp = 50.;
    let hits = vec![
        Impact::spell(b, a, 100., DamageType::True),
        Impact::spell(a, b, 80., DamageType::True),
    ];
    let mut other = w.clone();
    w.settle(hits.clone()).unwrap();
    other.settle(hits.into_iter().rev().collect()).unwrap();
    assert_eq!(w.hash(), other.hash());
    assert_eq!(w.trace().len(), 2);
    assert!(w.trace().iter().all(|e| e.lethal));
    for seat in [0, 5] {
        let h = &w.s.heroes[seat];
        assert_eq!((h.deaths, h.kills), (1, 1))
    }
}
#[test]
fn barrier_absorption_and_immunity_are_separate() {
    use crate::combat::{DamageType, Impact};
    let mut w = arena(Champion::Garen);
    let (a, b) = (w.actor(0), w.actor(5));
    w.s.units[b].immune_until = 40;
    let hp = w.s.units[b].hp;
    let mut h = Impact::spell(a, b, 50., DamageType::True);
    h.stun = 60;
    w.settle(vec![h]).unwrap();
    assert_eq!(w.s.units[b].stunned, 0);
    assert_eq!(w.s.units[b].hp, hp - 50.);
    w.s.units[b].immune_until = 0;
    w.s.units[b].shield = 100.;
    w.s.units[b].shield_until = 100;
    w.settle(vec![h]).unwrap();
    assert_eq!(w.s.units[b].stunned, 60);
    assert_eq!(w.s.units[b].shield, 50.);
}
#[test]
fn multiple_claims_and_event_visibility() {
    use crate::combat::{DamageType, Impact};
    let mut w = arena(Champion::Garen);
    let a = w.actor(0);
    let b = w.actor(5);
    let c = w.actor(6);
    let pool = crate::state::SharedBarrier {
        id: 10,
        capacity: 100.,
        expires: 200,
        holders: vec![b, c],
    };
    w.s.barriers.push(pool);
    let hp = w.s.units[b].hp + w.s.units[c].hp;
    w.settle(vec![
        Impact::spell(a, b, 70., DamageType::True),
        Impact::spell(a, c, 70., DamageType::True),
    ])
    .unwrap();
    assert_eq!(w.s.units[b].hp + w.s.units[c].hp, hp - 40.);
    assert_eq!(w.s.barriers[0].capacity, 0.);
    let seat = w.observe(0).unwrap();
    assert!(!seat.units.iter().any(|u| u.id == c));
    assert!(!seat.events.iter().any(|e| e.target == Some(c)));
    assert!(
        w.observe(6)
            .unwrap()
            .events
            .iter()
            .any(|e| e.target == Some(c))
    );
}

pub(crate) fn install_test_catalog(w: &mut World, catalog: Catalog) {
    assert!(catalog.valid());
    let mut kits = std::array::from_fn(|_| None);
    for k in catalog.kits {
        let index = catalog
            .champions
            .iter()
            .position(|v| v.key == k.key)
            .unwrap();
        kits[index] = Some(k);
    }
    let r = Rules {
        champions: catalog.champions,
        general: catalog.general,
        lane: catalog.lane,
        jungle: catalog.jungle,
        objectives: catalog.objectives,
        kits,
        carve: effects::SharedStackRule::carve(&catalog.items),
        items: catalog.items.into_iter().map(|it| (it.id, it)).collect(),
        hash: [1; 32],
    };
    w.rules = std::sync::Arc::new(r);
}
#[test]
fn live_volley_is_driven_by_typed_json_pack() {
    let mut w = arena(Champion::Ashe);
    let mut catalog = read_catalog(PACK).unwrap();
    let spell = &mut catalog
        .kits
        .iter_mut()
        .find(|k| k.key == "ashe")
        .unwrap()
        .spells[2];
    spell.stats.insert("count".into(), vec![8.]);
    spell.stats.insert("angle".into(), vec![36.5]);
    let BasicEffect::Damage { amount, .. } = &mut spell.effects[0].basic_effects[0] else {
        panic!()
    };
    amount.by_rank = vec![91.5];
    install_test_catalog(&mut w, catalog);
    cast(&mut w, Slot::W);
    step(&mut w, ms(250) + 1);
    let arrows: Vec<_> = w.s.shots.iter().collect();
    assert_eq!(arrows.len(), 8);
    assert_eq!(arrows[0].damage, 91.5);
    let spread = arrows[0].dir.dot(arrows[7].dir).acos().to_degrees();
    assert!((spread - 36.5).abs() < 1e-8);
}

// Contestant identity follows the credited champion when roles or teams are
// exchanged. A local tie must not advance the shared RNG stream.
#[test]
fn three_champions_contesting_one_hit_follow_the_champion_across_team_swaps() {
    use crate::combat::{DamageType, Impact};
    let champions = [Champion::Ashe, Champion::Garen, Champion::MasterYi];
    let winner = |seed, roles: [usize; 3], victim: u8, reverse: bool| {
        let mut cfg = Config::fixture(seed);
        for (k, i) in roles.iter().copied().enumerate() {
            cfg.roster[i] = champions[k]
        }
        cfg.roster[victim as usize] = Champion::Ezreal;
        let mut w = World::new(Route::new(270, 1), cfg).unwrap();
        let rng = w.s.rng;
        let target = w.actor(victim);
        w.s.units[target].hp = 50.;
        let mut claims =
            roles.map(|s| Impact::spell(w.actor(s as u8), target, 100., DamageType::True));
        if reverse {
            claims.reverse();
            w.s.units.reverse_rows();
            w.rebuild_index()
        }
        w.settle(claims.to_vec()).unwrap();
        assert_eq!(w.s.rng, rng);
        assert_eq!(w.trace().iter().filter(|e| e.lethal).count(), 1);
        let credited = w.trace().iter().find(|e| e.lethal).unwrap().source;
        w.s.heroes[w.s.units[credited].seat.unwrap() as usize].champion
    };
    let mut victories = [0; 3];
    for seed in 0..96 {
        let k = winner(seed, [0, 1, 2], 5, false);
        assert_eq!(k, winner(seed, [2, 1, 0], 5, true));
        assert_eq!(k, winner(seed, [6, 7, 5], 0, true));
        victories[champions.iter().position(|v| *v == k).unwrap()] += 1;
    }
    println!("three claimants: {victories:?}");
    assert!(victories.iter().all(|&n| n > 0));
}

#[test]
fn tied_shared_barrier_arbitrates_all_holders_once() {
    use crate::combat::{DamageType, Impact};
    let mut first = [0; 2];
    for seed in 1..=64 {
        let mut w = World::new(Route::new(77, 1), Config::fixture(seed)).unwrap();
        let mut claims = Vec::new();
        let caster = w.actor(2);
        let holders = [w.actor(5), w.actor(6)];
        w.s.barriers.push(SharedBarrier {
            id: 10,
            capacity: 75.,
            expires: 200,
            holders: holders.to_vec(),
        });
        for id in holders {
            claims.push(Impact::spell(caster, id, 75., DamageType::True));
        }
        claims.push(Impact::spell(w.actor(4), w.actor(8), 40., DamageType::True));
        let mut other = World::restore(Route::new(80, 2), &w.snapshot().unwrap()).unwrap();
        w.settle(claims.clone()).unwrap();
        claims.reverse();
        other.settle(claims).unwrap();
        assert_eq!(w.trace(), other.trace());
        assert_eq!(w.hash(), other.hash());
        assert_eq!(w.trace().iter().map(|x| x.absorbed).sum::<f64>(), 75.);
        assert_eq!(w.s.barriers[0].capacity, 0.);
        assert_eq!(w.trace()[2].target, w.actor(8));
        let id = w.trace().iter().find(|e| e.absorbed > 0.).unwrap().target;
        first[holders.iter().position(|&v| v == id).unwrap()] += 1;
    }
    assert!(first.iter().all(|&n| n > 0));
}

// Symmetric inputs from outside, on, and just inside attack range. The first
// actor in the update loop cannot donate an early attack to the second.
#[test]
fn equal_approach_crosses_range_on_the_same_tick_for_all_ten_champions() {
    for champion in Champion::ALL {
        let mut cfg = Config::fixture(7740);
        cfg.roster = [champion; SEATS];
        let initial = World::new(Route::new(1, 1), cfg).unwrap();
        for direct in [true, false] {
            for steps in [-0.25, 0., 0.5, 1.5, 2.5, 3.25, 6.5] {
                let mut w = initial.clone();
                let a = w.actor(2);
                let b = w.actor(7);
                let u = &w.s.units[a];
                let half = (u.range + 2. * u.radius + steps * u.ms * DT) / 2.;
                for (id, x) in [(a, -half), (b, half)] {
                    w.s.units[id].pos = Point::new(x, 0.);
                    w.s.units[id].previous = w.s.units[id].pos;
                }
                w.rebuild_index();
                for (seat, tgt) in [(7, a), (2, b)] {
                    let mode = if direct {
                        CommandKind::Attack(tgt)
                    } else {
                        CommandKind::AttackMove(w.s.units[tgt].pos)
                    };
                    issue(&mut w, seat, mode)
                }
                let mut restored =
                    World::restore(Route::new(2, 1), &w.snapshot().unwrap()).unwrap();
                restored.s.units.reverse_rows();
                restored.rebuild_index();
                for _ in 0..7 {
                    for g in [&mut w, &mut restored] {
                        g.step_ticks(1).unwrap();
                    }
                    assert_eq!(
                        w.s.units[a].attacks_at,
                        w.s.units[b].attacks_at,
                        "{champion:?}, direct={direct}, delta={steps}, {}",
                        w.tick()
                    );
                    assert!(
                        (w.s.units[a].pos.x + w.s.units[b].pos.x).abs() < 1e-8,
                        "{champion:?} {steps}"
                    );
                }
                let f = w.observe(2).unwrap();
                let turns: Vec<_> = f
                    .events
                    .iter()
                    .filter(|e| e.kind == EventKind::Basic)
                    .map(|e| e.tick)
                    .collect();
                assert_eq!(turns, vec![((steps / 2.).ceil().max(0.)) as u32; 2]);
                assert_eq!(w.hash(), restored.hash());
            }
        }
    }
}
#[test]
fn attack_range_is_sampled_before_either_side_withdraws() {
    for attacker in [2u8, 7] {
        let mut cfg = Config::fixture(771);
        cfg.roster = [Champion::Ashe; SEATS];
        let mut w = World::new(Route::new(7, 1), cfg).unwrap();
        let enemy = 9 - attacker;
        let a = w.actor(attacker);
        let b = w.actor(enemy);
        let distance = w.s.units[a].radius * 2. + w.s.units[a].range - 0.5;
        for (id, x) in [(a, 0.), (b, distance)] {
            w.s.units[id].pos = Point::new(x, 0.);
            w.s.units[id].previous = w.s.units[id].pos;
        }
        w.rebuild_index();
        issue(&mut w, attacker, CommandKind::Attack(b));
        issue(&mut w, enemy, CommandKind::Move(Point::new(3000., 0.)));
        w.step_ticks(1).unwrap();
        assert!(
            w.s.units[a].swing.is_some(),
            "seat {attacker} lost its in-range windup"
        );
        assert!(w.s.units[b].pos.x > distance);
    }
}
