use crate::{
    combat::{DamageType, Impact},
    *,
};
fn game() -> World {
    World::new(Route::new(4, 1), Config::combat_rift(844)).unwrap()
}
fn fort(w: &World, role: &str, lane: Option<u8>) -> EntityId {
    let i = rift()
        .geo
        .forts
        .iter()
        .position(|f| f.team == Team::Red && f.role == role && f.lane == lane)
        .unwrap();
    w.s.battle.as_ref().unwrap().forts[i].id
}
fn destroy(w: &mut World, id: EntityId) {
    w.settle(vec![
        Impact::basic(w.actor(0), id, 300_000.),
        Impact::basic(w.actor(1), id, 300_000.),
    ])
    .unwrap();
}
#[test]
fn tower_chain_and_exactly_once_nexus_win() {
    let mut w = game();
    let nexus = fort(&w, "nexus", None);
    let inhib = fort(&w, "inhibitor", Some(1));
    let inner = fort(&w, "inner-turret", Some(1));
    for id in [inhib, inner, nexus] {
        assert!(!w.exposed(&w.s.units[id]));
        destroy(&mut w, id);
        assert_eq!(w.s.units[id].hp, w.s.units[id].max_hp)
    }
    let tower = fort(&w, "outer-turret", Some(1));
    let before = w.s.heroes[0].gold;
    destroy(&mut w, tower);
    assert_eq!(w.summary().towers_fallen, [0, 1]);
    let after = w.s.heroes[0].gold;
    assert!(after >= before + 50.);
    destroy(&mut w, tower);
    assert_eq!(w.s.heroes[0].gold, after);
    let base = fort(&w, "inhibitor-turret", Some(1));
    for id in [inner, base, inhib] {
        assert!(w.exposed(&w.s.units[id]));
        destroy(&mut w, id)
    }
    let defenses: Vec<_> =
        w.s.battle
            .as_ref()
            .unwrap()
            .forts
            .iter()
            .map(|f| f.id)
            .filter(|&id| {
                let u = &w.s.units[id];
                u.team == Team::Red && u.kind == Kind::Turret && u.lane.is_none()
            })
            .collect();
    for id in defenses {
        assert!(!w.exposed(&w.s.units[nexus]));
        destroy(&mut w, id)
    }
    assert!(w.exposed(&w.s.units[nexus]));
    let mut b = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    destroy(&mut w, nexus);
    destroy(&mut b, nexus);
    assert_eq!(w.winner(), Some(Team::Blue));
    assert_eq!(w.step_ticks(1000), Ok(0));
    assert_eq!(w.hash(), b.hash());
    for s in [0, 5] {
        assert_eq!(
            w.observe(s)
                .unwrap()
                .events
                .iter()
                .filter(|e| e.kind == EventKind::Victory)
                .count(),
            1
        )
    }
}
#[test]
fn turret_switch_and_projectile_cancel() {
    let mut w = game();
    let tower = fort(&w, "outer-turret", Some(1));
    let p = w.s.units[tower].pos;
    let hero = w.actor(0);
    let foe = w.actor(5);
    let mut m = crate::state::Unit::blank(Kind::Siege, Team::Blue, p + Point::new(410., 0.), 500);
    m.hp = 500.;
    m.max_hp = 500.;
    let minion = w.s.units.insert(m);
    w.s.units[hero].pos = p + Point::new(520., 0.);
    w.s.units[foe].pos = p + Point::new(550., 0.);
    w.rebuild_index();
    w.step_ticks(2).unwrap();
    assert_eq!(w.s.units[tower].order, Order::Attack(minion));
    w.settle(vec![Impact::spell(hero, foe, 50., DamageType::Magic)])
        .unwrap();
    assert_eq!(w.s.units[tower].order, Order::Attack(hero));
    w.step_ticks(ms(260)).unwrap();
    assert!(w.s.shots.iter().any(|s| s.owner == tower));
    let hp = w.s.units[hero].hp;
    destroy(&mut w, tower);
    w.step_ticks(60).unwrap();
    assert_eq!(w.s.units[hero].hp, hp);
    assert_eq!(w.s.units[minion].hp, 500.);
}
#[test]
fn last_hit_and_shared_experience() {
    let mut w = game();
    w.step_ticks(sec(30) + 1).unwrap();
    let creep =
        w.s.units
            .iter()
            .find(|(_, u)| u.team == Team::Red && u.lane == Some(1) && u.kind == Kind::Melee)
            .unwrap()
            .0;
    let before = w.s.heroes[0].gold;
    for seat in 0..2 {
        let id = w.actor(seat);
        w.s.units[id].pos = w.s.units[creep].pos
    }
    w.rebuild_index();
    w.settle(vec![Impact::basic(w.actor(0), creep, 900.)])
        .unwrap();
    assert_eq!(w.s.heroes[0].cs, 1);
    assert_eq!(w.s.heroes[0].gold, before + 20.);
    assert_eq!(w.s.heroes[1].gold, before);
    let earned = w.observe(0).unwrap();
    let last_hits: Vec<_> = earned
        .events
        .iter()
        .filter(|e| e.kind == EventKind::LastHit)
        .collect();
    assert_eq!(last_hits.len(), 1);
    assert_eq!(last_hits[0].source, Some(w.actor(0)));
    assert_eq!(last_hits[0].value, 20.);
    assert!(
        !w.observe(5)
            .unwrap()
            .events
            .iter()
            .any(|e| e.kind == EventKind::LastHit)
    );
    for hero in &w.s.heroes[..2] {
        assert_eq!(hero.xp, 62. * 1.3 / 2.)
    }
    w.step_ticks(1).unwrap();
    assert!(w.s.units.get(creep).is_none())
}

#[test]
fn lane_advantage_is_dynamic_and_lane_specific() {
    let mut w = game();
    w.step_ticks(sec(30) + 1).unwrap();
    let first = |side| {
        w.s.units
            .iter()
            .find(|(_, u)| u.team == side && u.kind == Kind::Melee && u.lane == Some(1))
            .unwrap()
            .0
    };
    let red = first(Team::Red);
    let blue = first(Team::Blue);
    w.s.heroes[0].level = 11;
    w.s.tick = sec(210) - 1;
    assert_eq!(
        w.lane_adjustment(&w.s.units[blue], &w.s.units[red]),
        (1., 0.)
    );
    w.s.tick += 1;
    assert_eq!(
        w.lane_adjustment(&w.s.units[blue], &w.s.units[red]),
        (1.1, 0.)
    );
    let mid = fort(&w, "outer-turret", Some(1));
    destroy(&mut w, mid);
    assert_eq!(
        w.lane_adjustment(&w.s.units[blue], &w.s.units[red]),
        (1.2, 0.)
    );
    assert_eq!(
        w.lane_adjustment(&w.s.units[red], &w.s.units[blue]),
        (1., 3.)
    );
    for h in &mut w.s.heroes {
        h.level = 10
    }
    assert_eq!(
        w.lane_adjustment(&w.s.units[red], &w.s.units[blue]),
        (1., 0.)
    )
}
#[test]
fn super_armor_precedes_turret_damage_and_death_grace_can_be_claimed() {
    let mut w = game();
    w.step_ticks(sec(30) + 1).unwrap();
    let red =
        w.s.units
            .iter()
            .find(|(_, u)| u.kind == Kind::Melee && u.team == Team::Red)
            .unwrap()
            .0;
    let blue =
        w.s.units
            .iter()
            .find(|(_, u)| u.kind == Kind::Melee && u.team == Team::Blue)
            .unwrap()
            .0;
    let tower = fort(&w, "outer-turret", Some(1));
    let a = &mut w.s.units[blue];
    a.kind = Kind::Super;
    a.armor = 100.;
    a.max_hp = 1700.;
    a.hp = 1700.;
    w.settle(vec![Impact::basic(tower, blue, 1.)]).unwrap();
    assert!((w.s.units[blue].hp - 1630.).abs() < 0.001);
    w.s.units[red].hp = 1.5;
    w.settle(vec![Impact::basic(blue, red, 60.)]).unwrap();
    assert_eq!(w.s.units[red].hp, 1.);
    let mut branch = w.clone();
    w.settle(vec![Impact::basic(w.actor(0), red, 10.)]).unwrap();
    assert_eq!(w.s.heroes[0].cs, 1);
    branch.step_ticks(ms(66)).unwrap();
    assert!(branch.s.units[red].alive());
    branch.step_ticks(1).unwrap();
    assert!(!branch.s.units[red].alive());
    assert_eq!(branch.s.heroes[0].cs, 0)
}
#[test]
fn spawn_laser_bypasses_shields_and_regenerates_life() {
    let mut w = game();
    let id = w.actor(0);
    let p = rift().geo.spawns[1];
    let u = &mut w.s.units[id];
    u.pos = p;
    u.shield = 4500.;
    u.shield_until = 10000;
    w.rebuild_index();
    w.step_ticks(1).unwrap();
    assert_eq!(w.s.units[id].hp, 0.);
    assert_eq!(w.s.heroes[0].deaths, 1);
    let rev = w.s.heroes[0].respawn_tick;
    w.step_ticks(rev).unwrap();
    assert!(w.s.units[id].alive());
    assert_eq!(w.s.units[id].shield, 0.);
    assert_eq!(w.s.heroes[0].deaths, 1);
}
#[test]
fn overgrowth_cannot_double_proc() {
    let mut w = game();
    let tower = fort(&w, "outer-turret", Some(1));
    w.step_ticks(sec(101)).unwrap();
    let site = w.s.units[tower].site.unwrap() as usize;
    let f = &mut w.s.battle.as_mut().unwrap().forts[site];
    f.unguarded_until = w.s.tick + sec(3);
    assert!(f.crystal);
    let hp = w.s.units[tower].hp;
    w.settle(vec![
        Impact::basic(w.actor(0), tower, 100.),
        Impact::basic(w.actor(3), tower, 100.),
    ])
    .unwrap();
    assert!((hp - w.s.units[tower].hp - 305.).abs() < 1e-6);
    assert!(!w.s.battle.as_ref().unwrap().forts[site].crystal)
}

#[test]
fn fractional_last_hit_grace_is_never_immortal() {
    let mut w = game();
    w.step_ticks(sec(30) + 1).unwrap();
    let first = |t| {
        w.s.units
            .iter()
            .find(|(_, v)| v.team == t && v.kind == Kind::Melee)
            .unwrap()
            .0
    };
    let red = first(Team::Red);
    let blue = first(Team::Blue);
    w.s.units[red].hp = 0.31;
    w.settle(vec![Impact::basic(blue, red, 16.)]).unwrap();
    assert_eq!(w.s.units[red].hp, 1.);
    assert_eq!(w.s.units[red].grace, Some((blue, w.tick() + ms(66))));
    w.step_ticks(ms(66) + 1).unwrap();
    assert!(!w.s.units[red].alive());
}

// A simultaneous attack on the two different bases competes for a single
// victory. Distinct arrival times always outrank the tie resolver.
#[test]
fn simultaneous_nexus_victory_has_one_replayable_winner_and_no_fixed_side() {
    let mut base = game();
    let targets = [Team::Blue, Team::Red].map(|side| {
        base.s
            .units
            .iter()
            .find(|(_, u)| u.team == side && u.kind == Kind::Nexus)
            .unwrap()
            .0
    });
    let others: Vec<_> = base
        .s
        .units
        .iter()
        .filter(|(_, u)| u.kind.structure() && u.kind != Kind::Nexus)
        .map(|(id, _)| id)
        .collect();
    for id in others {
        base.s.units[id].hp = 0.;
    }
    assert!(targets.iter().all(|&id| base.exposed(&base.s.units[id])));
    let mut wins = [0usize; 2];
    for seed in 0..64 {
        for tick in 0..3 {
            let mut w = base.clone();
            w.s.cfg.seed = seed;
            w.s.tick = tick;
            let h = Impact::basic(w.actor(0), targets[1], 500_000.);
            let g = Impact::basic(w.actor(5), targets[0], 500_000.);
            let mut other = w.clone();
            other.s.units.reverse_rows();
            other.rebuild_index();
            w.settle(vec![h, g]).unwrap();
            other.settle(vec![g, h]).unwrap();
            assert_eq!(w.hash(), other.hash());
            let win = w.winner().unwrap();
            wins[win.side()] += 1;
            for side in [0, 5] {
                assert_eq!(
                    w.observe(side)
                        .unwrap()
                        .events
                        .iter()
                        .filter(|e| e.kind == EventKind::Victory)
                        .count(),
                    1
                );
            }
        }
    }
    println!("simultaneous nexus: {wins:?}");
    assert!(wins.iter().all(|&n| n > 0), "fixed side {wins:?}");
}

// Wiki Minion, SR wave sequence. The interval leading to a wave does not
// change the composition of a wave which has already started.
#[test]
fn wave_interval_and_caster_count_use_distinct_boundary_times() {
    for (time, number, next, melee, caster, cannon) in [
        (810, 27, 840, 3, 3, 1),
        (840, 28, 865, 3, 3, 0),
        (865, 29, 890, 2, 3, 1),
        (1465, 53, 1490, 2, 3, 1),
        (1490, 54, 1515, 3, 3, 0),
        (1515, 55, 1540, 2, 3, 1),
        (1790, 66, 1810, 2, 3, 1),
        (1810, 67, 1830, 2, 2, 1),
    ] {
        let mut w = game();
        let b = w.s.battle.as_mut().unwrap();
        w.s.tick = sec(time);
        b.waves = number - 1;
        b.next_wave_ms = time * 1000;
        w.step_ticks(sec(6)).unwrap();
        assert_eq!(
            w.s.battle.as_ref().unwrap().next_wave_ms,
            next * 1000,
            "start {time}"
        );
        for team in [Team::Blue, Team::Red] {
            for lane in 0..=2 {
                let count = |kind| {
                    w.s.units
                        .iter()
                        .filter(|(_, u)| u.team == team && u.kind == kind && u.lane == Some(lane))
                        .count()
                };
                assert_eq!(
                    [count(Kind::Melee), count(Kind::Caster), count(Kind::Siege)],
                    [melee, caster, cannon],
                    "wave {number}, {time}s"
                );
            }
        }
    }
}
#[test]
fn super_regeneration_respects_the_upgrade_curve_and_cap() {
    for (level, hp5) in [(8, 67.5), (9, 68.275), (25, 80.675), (38, 80.675)] {
        let mut w = game();
        w.s.tick = sec(30 + (level - 1) * 90);
        let inhib = fort(&w, "inhibitor", Some(1));
        w.s.units[inhib].hp = 0.;
        let b = w.s.battle.as_mut().unwrap();
        b.forts.iter_mut().find(|f| f.id == inhib).unwrap().respawn = w.s.tick + sec(300);
        b.next_wave_ms = elapsed_ms(w.s.tick);
        w.map_upkeep();
        let id =
            w.s.units
                .iter()
                .find(|(_, u)| u.kind == Kind::Super)
                .unwrap()
                .0;
        w.s.units[id].hp = 100.;
        w.objective_clocks(&mut vec![]);
        let gain = (w.s.units[id].hp - 100.) * 5.;
        assert!(
            (gain - hp5).abs() < 1e-7,
            "upgrade {level} regenerated {gain}"
        );
        w.s.units[id].hp = w.s.units[id].max_hp - 1.;
        w.s.tick = sec(31 + (level - 1) * 90);
        w.objective_clocks(&mut vec![]);
        assert_eq!(w.s.units[id].hp, w.s.units[id].max_hp)
    }
}
#[test]
fn mixed_build_structure_attack_adds_both_stats_then_selects_damage_type() {
    for kind in [Kind::Nexus, Kind::Inhibitor, Kind::Turret] {
        for (ap, bonus, expected) in [
            (50., 40., 130. / 1.2),
            (100., 40., 160.),
            (0., 40., 100. / 1.2),
        ] {
            let mut w = World::new(Route::new(22, 1), Config::combat_fixture(552)).unwrap();
            let a = w.actor(0);
            w.s.heroes[0].bonus_ad = bonus;
            w.s.heroes[0].ap = ap;
            w.s.units[a].ad = 100.;
            let mut fort = crate::state::Unit::blank(kind, Team::Red, Point::ZERO, 100);
            fort.max_hp = 5000.;
            fort.hp = 5000.;
            fort.armor = 20.;
            fort.mr = 0.;
            let v = w.s.units.insert(fort);
            w.rebuild_index();
            let mut b = World::restore(Route::new(23, 1), &w.snapshot().unwrap()).unwrap();
            for g in [&mut w, &mut b] {
                g.settle(vec![Impact::basic(a, v, 100.)]).unwrap();
                let amount = 5000. - g.s.units[v].hp;
                assert!(
                    (amount - expected).abs() < 1e-6,
                    "{kind:?}, AP {ap}, lost {amount} expected {expected}"
                );
            }
            assert_eq!(w.hash(), b.hash())
        }
    }
}
fn lane_target_fixture() -> (World, EntityId, EntityId, EntityId) {
    let mut w = game();
    w.s.tick = sec(120);
    let b = w.s.battle.as_mut().unwrap();
    b.waves = 3;
    b.next_wave_ms = elapsed_ms(w.s.tick);
    w.map_upkeep();
    let a =
        w.s.units
            .iter()
            .find(|(_, u)| u.kind == Kind::Melee && u.lane == Some(1) && u.team == Team::Blue)
            .unwrap()
            .0;
    let b =
        w.s.units
            .iter()
            .find(|(_, u)| u.kind == Kind::Melee && u.lane == Some(1) && u.team == Team::Red)
            .unwrap()
            .0;
    let hero = w.actor(5);
    for (id, x) in [(a, 0.), (b, 305.), (hero, 150.), (w.actor(0), -100.)] {
        w.s.units[id].pos = Point::new(x, 0.);
        w.s.units[id].previous = w.s.units[id].pos;
    }
    w.s.units[a].attacks_at = w.tick();
    w.rebuild_index();
    (w, a, b, hero)
}

#[test]
fn chase_without_a_swing_rescans_for_a_higher_priority_wave() {
    let (mut w, a, b, hero) = lane_target_fixture();
    w.s.units[hero].pos = Point::new(390., 0.);
    w.s.units[a].order = Order::Attack(hero);
    w.s.units[a].attacks_at = w.tick() - 1;
    let start = w.tick();
    let period = at(1. / w.s.units[a].attack_speed);
    for dt in 0..=period {
        w.s.tick = start + dt;
        let pos = w.s.units[a].pos;
        w.s.units[hero].pos = pos + Point::new(390., 0.);
        w.s.units[b].pos = pos + Point::new(305., 0.);
        w.rebuild_index();
        w.march();
        if w.s.units[a].order == Order::Attack(b) {
            return;
        }
    }
    panic!("no re-evaluation during the entire chase");
}

#[test]
fn river_pull_allows_continued_vision_then_breaks_when_out_of_range() {
    let (mut w, a, b, other) = lane_target_fixture();
    let hero = w.actor(7);
    let river = Point::new(1., 1.).unit();
    w.s.units[b].hp = 0.;
    w.s.units[other].pos = Point::new(5000., -5000.);
    let start = w.tick();
    w.s.units[hero].revealed_until[0] = start + sec(4);
    for i in 0..sec(2) {
        w.s.tick = start + i;
        let p = river * (300. + i as f64 * w.rules.lane.speed * DT);
        w.s.units[hero].pos = p;
        w.s.units[hero].previous = p;
        w.rebuild_index();
        w.march();
        assert_eq!(w.s.units[a].order, Order::Attack(hero), "visible at {i}");
    }
    assert!(w.s.units[a].pos.dot(river) > w.rules.lane.aggro_range);
    w.s.units[hero].pos = w.s.units[a].pos + river * 900.;
    w.s.tick += 1;
    w.rebuild_index();
    assert!(w.visible(Team::Blue, &w.s.units[hero]));
    w.march();
    assert!(matches!(w.s.units[a].order, Order::Move(_)));
}

#[test]
fn brush_removes_aggro_only_when_the_team_loses_sight() {
    let (mut w, a, b, hero) = lane_target_fixture();
    let ally = w.actor(0);
    let nav = rift();
    let (inside, outside) = (0..295 * 296)
        .find_map(|i| {
            let p = nav.center(i);
            let q = p + Point::new(350., 0.);
            (p.len() < 3000.
                && nav.brush(p)
                && !nav.brush(q)
                && nav.walkable(p, 55., Team::Red)
                && nav.walkable(q, 55., Team::Blue)
                && nav.sight(p, q)
                && !nav.sight(q, p))
            .then_some((p, q))
        })
        .unwrap();
    w.s.units[b].hp = 0.;
    w.s.units[hero].pos = inside;
    w.s.units[a].pos = outside;
    w.s.units[ally].pos = inside;
    w.s.units[a].order = Order::Attack(hero);
    w.rebuild_index();
    w.march();
    assert_eq!(w.s.units[a].order, Order::Attack(hero));
    w.s.units[ally].pos = outside;
    w.s.tick += 1;
    w.rebuild_index();
    assert!(!w.visible(Team::Blue, &w.s.units[hero]));
    w.march();
    assert!(matches!(w.s.units[a].order, Order::Move(_)));
}

#[test]
fn a_last_hit_does_not_outrank_an_enemy_minion_but_defending_a_hero_does() {
    let (mut w, a, b, hero) = lane_target_fixture();
    let ally = w.actor(0);
    w.s.units[hero].order = Order::Attack(a);
    w.s.units[hero].attacks_at = w.tick() + sec(1);
    w.settle(vec![Impact::basic(hero, a, 25.)]).unwrap();
    w.march();
    assert_eq!(w.s.units[a].order, Order::Attack(b));
    w.s.units[hero].order = Order::Attack(ally);
    w.settle(vec![Impact::basic(hero, ally, 25.)]).unwrap();
    assert_eq!(w.s.units[a].order, Order::Attack(hero));
}

#[test]
fn simultaneous_help_calls_pick_the_nearest_attacker_per_minion() {
    for swap in [false, true] {
        for reverse in [false, true] {
            let (mut w, a, _, hero) = lane_target_fixture();
            let other = w.actor(7);
            let ally = w.actor(0);
            let (near, far) = if swap { (other, hero) } else { (hero, other) };
            let second = w
                .s
                .units
                .iter()
                .find(|(_, u)| u.team == Team::Blue && u.kind == Kind::Melee && u.lane == Some(0))
                .unwrap()
                .0;
            w.s.units[second].pos = Point::new(500., 0.);
            w.s.units[near].pos = Point::new(120., 0.);
            w.s.units[far].pos = Point::new(380., 0.);
            w.rebuild_index();
            let mut hits = vec![
                Impact::basic(near, ally, 25.),
                Impact::basic(far, ally, 25.),
            ];
            if reverse {
                hits.reverse();
            }
            w.settle(hits).unwrap();
            assert_eq!(w.s.units[a].order, Order::Attack(near));
            assert_eq!(w.s.units[second].order, Order::Attack(far));
        }
    }
}

#[test]
fn a_fight_past_a_waypoint_does_not_send_either_wave_backwards() {
    for team in [Team::Blue, Team::Red] {
        for lane in 0..3 {
            let mut w = game();
            w.s.tick = sec(120);
            let battle = w.s.battle.as_mut().unwrap();
            battle.waves = 3;
            battle.next_wave_ms = elapsed_ms(w.s.tick);
            w.map_upkeep();
            let id =
                w.s.units
                    .iter()
                    .find(|(_, u)| u.kind == Kind::Melee && u.lane == Some(lane) && u.team == team)
                    .unwrap()
                    .0;
            let victim = w.actor(if team == Team::Blue { 5 } else { 0 });
            let path = &rift().geo.paths[lane as usize];
            let k = path.len() / 2;
            let forward = (path[if team == Team::Blue { k + 1 } else { k - 1 }] - path[k]).unit();
            let p = path[k] + forward * 250.;
            let u = &mut w.s.units[id];
            u.pos = p;
            u.previous = p;
            u.order = Order::Attack(victim);
            w.s.units[victim].hp = 0.;
            w.rebuild_index();
            w.march();
            let Order::Move(goal) = w.s.units[id].order else {
                panic!("expected march")
            };
            assert!(
                (goal - p).dot(forward) > 0.,
                "{team:?} lane {lane} went back to {goal:?}"
            );
        }
    }
}
#[test]
fn lane_spacing_over_three_minutes() {
    let mut w = game();
    let mut overlaps = 0;
    let mut worst = 0.;
    let mut frozen = 0;
    let mut flips = 0;
    let mut prior = std::collections::HashMap::new();
    let mut sequences = std::collections::HashMap::new();
    let mut longest = 0;
    for _ in 0..sec(180) {
        w.step_ticks(1).unwrap();
        let units: Vec<_> =
            w.s.units
                .iter()
                .filter(|(_, u)| u.alive() && u.kind.minion() && u.ghost < w.tick())
                .collect();
        for (i, &(id, a)) in units.iter().enumerate() {
            let delta = a.pos - a.previous;
            if let Some(v) = prior.insert(id, delta)
                && delta.len() > 0.5
                && v.len() > 0.5
                && delta.unit().dot(v.unit()) < -0.8
            {
                flips += 1;
            }
            for &(other, b) in &units[i + 1..] {
                let overlap = a.path_radius + b.path_radius - a.pos.distance(b.pos);
                if overlap > 1. {
                    overlaps += 1;
                    if a.pos == a.previous && b.pos == b.previous {
                        frozen += 1
                    }
                    let v = sequences.entry((id, other)).or_insert((0, 0));
                    v.1 = if v.0 + 1 == w.tick() { v.1 + 1 } else { 1 };
                    v.0 = w.tick();
                    if v.1 > longest {
                        longest = v.1;
                    }
                    if overlap > worst {
                        worst = overlap;
                    }
                }
            }
        }
    }
    println!(
        "overlaps={overlaps} worst={worst:.2} frozen={frozen} longest={longest} reversals={flips}"
    );
    // A brief overlap is expected as first-wave ghosting expires. It must
    // resolve within a quarter second, without persistent oscillation.
    assert!(longest <= ms(250), "overlap lasted {longest} ticks");
    assert!(flips < 180, "{flips} consecutive-tick reversals");
    assert!(w.summary().minion_kills > 0);
}

#[test]
fn ghost_expiry_separates_stationary_minion_from_idle_champion() {
    let (mut w, a, _, hero) = opening_lane();
    w.s.units[hero].pos = Point::ZERO;
    w.s.units[hero].previous = Point::ZERO;
    w.s.units[a].previous = Point::ZERO;
    w.rebuild_index();
    w.separate();
    assert_eq!(w.s.units[a].pos, Point::ZERO);
    w.s.units[a].ghost = w.tick();
    let separation = w.s.units[a].path_radius + w.s.units[hero].path_radius;
    for _ in 0..20 {
        let m = &mut w.s.units[a];
        m.previous = m.pos;
        w.separate();
        let m = &w.s.units[a];
        assert!(m.pos.distance(m.previous) <= m.moving_speed(w.tick()) * DT + 1e-6);
        assert!(rift().walkable(m.pos, m.path_radius, m.team));
        w.rebuild_index();
    }
    assert_eq!(w.s.units[hero].pos, Point::ZERO);
    assert!(w.s.units[a].pos.len() >= separation - 1e-3);
}

#[test]
fn first_wave_stops_for_a_close_hero_on_all_lanes() {
    for team in [Team::Blue, Team::Red] {
        for lane in 0..3 {
            let mut w = game();
            w.s.tick = at(w.rules.lane.first_wave);
            w.map_upkeep();
            let id =
                w.s.units
                    .iter()
                    .find(|(_, u)| u.team == team && u.lane == Some(lane) && u.kind == Kind::Melee)
                    .unwrap()
                    .0;
            let hero = w.actor(if team == Team::Blue { 5 } else { 0 });
            w.s.units[id].pos = Point::ZERO;
            w.s.units[hero].pos = Point::new(150., 0.);
            w.rebuild_index();
            w.step_ticks(1).unwrap();
            assert!(w.s.units[id].ghost > w.tick());
            assert_eq!(
                w.s.units[id].swing.map(|s| s.target),
                Some(hero),
                "{team:?} {lane}"
            );
            let hp = w.s.units[hero].hp;
            w.step_ticks(30).unwrap();
            assert!(w.s.units[hero].hp < hp);
        }
    }
}

fn opening_lane() -> (World, EntityId, EntityId, EntityId) {
    let mut w = game();
    w.s.tick = at(w.rules.lane.first_wave);
    w.map_upkeep();
    let [a, b] = [Team::Blue, Team::Red].map(|team| {
        w.s.units
            .iter()
            .find(|(_, u)| u.team == team && u.lane == Some(1) && u.kind == Kind::Melee)
            .unwrap()
            .0
    });
    let hero = w.actor(5);
    w.s.units[a].pos = Point::ZERO;
    w.s.units[hero].pos = Point::new(350., 0.);
    w.rebuild_index();
    (w, a, b, hero)
}

#[test]
fn opening_help_survives_the_next_march() {
    let (mut w, a, _, hero) = opening_lane();
    let ally = w.actor(0);
    w.s.units[ally].pos = Point::new(-120., 0.);
    w.rebuild_index();
    w.march();
    assert!(matches!(w.s.units[a].order, Order::Move(_)));
    w.settle(vec![Impact::basic(hero, ally, 50.)]).unwrap();
    assert_eq!(w.s.units[a].order, Order::Attack(hero));
    w.march();
    assert_eq!(w.s.units[a].order, Order::Attack(hero));
}

#[test]
fn opening_contact_ends_reduced_hero_acquisition_even_while_ghosted() {
    let (mut w, a, b, hero) = opening_lane();
    w.s.units[b].pos = Point::new(300., 0.);
    w.rebuild_index();
    w.march();
    assert_eq!(w.s.units[a].order, Order::Attack(b));
    w.s.units[b].hp = 0.;
    w.step_ticks(7).unwrap();
    assert!(w.s.units[a].ghost > w.tick());
    assert_eq!(w.s.units[a].order, Order::Attack(hero));
}

#[test]
fn minion_acquisition_respects_priority_and_sticky_equal_ranks() {
    let (mut w, a, b, hero) = lane_target_fixture();
    w.march();
    assert_eq!(
        w.s.units[a].order,
        Order::Attack(b),
        "an idle nearby hero must not outrank a minion"
    );
    let extra =
        w.s.units
            .iter()
            .find(|(_, u)| u.team == Team::Red && u.kind == Kind::Melee && u.lane == Some(0))
            .unwrap()
            .0;
    w.s.units[extra].pos = Point::new(140., 0.);
    w.s.units[extra].previous = w.s.units[extra].pos;
    w.s.units[b].order = Order::Idle;
    w.s.units[extra].order = Order::Idle;
    w.s.units[a].swing = None;
    w.rebuild_index();
    w.march();
    assert_eq!(
        w.s.units[a].order,
        Order::Attack(b),
        "don't switch equal priorities"
    );
    w.s.units[a].attacks_at = w.tick();
    w.s.units[a].swing = None;
    w.s.units[hero].order = Order::Attack(w.actor(0));
    w.s.units[hero].attacks_at = w.tick() + 30;
    w.march();
    assert_eq!(w.s.units[a].order, Order::Attack(hero));
}
#[test]
fn call_for_help_does_not_break_active_turret_attack_or_leak_across_map() {
    let (mut w, id, _, hero) = lane_target_fixture();
    let tower = fort(&w, "outer-turret", Some(1));
    let ally = w.actor(0);
    w.s.units[tower].pos = Point::new(125., 0.);
    w.s.units[tower].previous = w.s.units[tower].pos;
    w.s.units[id].order = Order::Attack(tower);
    w.rebuild_index();
    w.settle(vec![Impact::basic(hero, ally, 50.)]).unwrap();
    assert_eq!(w.s.units[id].order, Order::Attack(tower));
    w.s.units[id].order = Order::Idle;
    w.s.units[ally].pos = Point::new(-1250., 0.);
    w.rebuild_index();
    w.settle(vec![Impact::basic(hero, ally, 50.)]).unwrap();
    assert_eq!(w.s.units[id].order, Order::Idle);
    w.s.units[ally].pos = Point::new(-90., 0.);
    w.rebuild_index();
    w.settle(vec![Impact::spell(hero, ally, 50., DamageType::Magic)])
        .unwrap();
    assert_eq!(w.s.units[id].order, Order::Idle);
    w.settle(vec![Impact::basic(hero, ally, 50.)]).unwrap();
    assert_eq!(w.s.units[id].order, Order::Attack(hero));
}

#[test]
fn mirrored_minions_take_range_before_movement_and_scan_by_wave_age() {
    for acquire in [true, false] {
        let mut w = game();
        w.s.tick = sec(60);
        let b = w.s.battle.as_mut().unwrap();
        b.waves = 1;
        b.next_wave_ms = elapsed_ms(w.s.tick);
        w.map_upkeep();
        let [a, b] = [Team::Blue, Team::Red].map(|side| {
            w.s.units
                .iter()
                .find(|(_, u)| u.kind == Kind::Melee && u.lane == Some(1) && u.team == side)
                .unwrap()
                .0
        });
        let reach = w.s.units[a].radius * 2. + w.s.units[a].range;
        let d = (reach + if acquire { -1. } else { 2. }) * 0.5;
        for (id, other, x) in [(a, b, -d), (b, a, d)] {
            let u = &mut w.s.units[id];
            u.pos = Point::new(x, 0.);
            u.previous = u.pos;
            if !acquire {
                u.order = Order::Attack(other);
            }
        }
        w.rebuild_index();
        w.step_ticks(1).unwrap();
        assert_eq!(w.s.units[a].swing.is_some(), acquire, "blue start");
        assert_eq!(w.s.units[b].swing.is_some(), acquire, "red start");
        w.step_ticks(1).unwrap();
        let aa = w.s.units[a].swing.unwrap();
        let bb = w.s.units[b].swing.unwrap();
        assert_eq!(aa.finish, bb.finish);
    }
}

#[test]
fn lane_waves_start_on_the_six_map_pads_and_reach_the_lane() {
    let layout: serde_json::Value =
        serde_json::from_str(include_str!("../../client/assets/maps/rift-layout.json")).unwrap();
    let mut w = game();
    w.s.tick = at(w.rules.lane.first_wave);
    w.map_upkeep();
    let mut leaders = Vec::new();
    for (lane, name) in ["top", "mid", "bot"].into_iter().enumerate() {
        let source = layout["lanes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["name"] == name)
            .unwrap();
        for (team, color) in [(Team::Blue, "blue"), (Team::Red, "red")] {
            let pad: Point = serde_json::from_value(source["spawns"][color].clone()).unwrap();
            let (id, unit) =
                w.s.units
                    .iter()
                    .find(|(_, u)| {
                        u.kind == Kind::Melee && u.team == team && u.lane == Some(lane as u8)
                    })
                    .unwrap();
            let path = &rift().geo.paths[lane];
            let first = if team == Team::Blue {
                path[0]
            } else {
                *path.last().unwrap()
            };
            assert_eq!(unit.pos, pad, "{team:?} {name}");
            for stats in &w.rules.lane.minions {
                assert!(
                    rift().walkable(pad, stats.path_radius, team),
                    "{team:?} {name} {}",
                    stats.path_radius
                );
            }
            leaders.push((id, pad, first));
        }
    }
    w.rebuild_index();
    let mut nearest = [f64::INFINITY; 6];
    for _ in 0..sec(8) {
        w.step_ticks(1).unwrap();
        for (i, &(id, _, first)) in leaders.iter().enumerate() {
            let u = &w.s.units[id];
            assert!(rift().walkable(u.pos, u.path_radius, u.team));
            nearest[i] = nearest[i].min(u.pos.distance(first));
        }
    }
    for (i, &(id, pad, first)) in leaders.iter().enumerate() {
        let u = &w.s.units[id];
        assert!(
            nearest[i] < 200. && u.pos.distance(pad) > pad.distance(first),
            "{:?} {:?} {:?} nearest {}",
            u.team,
            u.lane,
            u.pos,
            nearest[i]
        );
    }
}
