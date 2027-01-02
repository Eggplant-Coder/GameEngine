//! High-density fixtures exercise real world storage and collision, without controllers.
use crate::{state::*, *};
fn arrow(w: &mut World, cast: u64) -> Payload {
    let spell = w.invocation(
        0,
        CastState {
            target_life: None,
            precast_stacks: 0,
            slot: Slot::W,
            target: None,
            point: Point::ZERO,
            finish: w.tick(),
            rank: 1,
            cast,
        },
    );
    Payload::Spell(w.s.magic.flights.insert(crate::spellbook::Flight {
        spell,
        contacts: Default::default(),
        returning: false,
        homing: None,
        last: None,
        arrive_at: None,
        burst: false,
        cancelled: false,
    }))
}
fn stress_world() -> World {
    let mut w = World::new(Route::new(1, 1), Config::combat_fixture(91)).unwrap();
    for i in 0u32..646 {
        let kind = match i {
            0..64 => Kind::Summon,
            64..96 => Kind::Ward,
            96..150 => Kind::Monster,
            _ => Kind::Melee,
        };
        let p = Point::new(f64::from(i % 32) * 5., f64::from(i / 32) * 5.);
        let mut u = Unit::blank(kind, Team::Red, p, 100 + i as u64);
        u.hp = 1e5;
        u.max_hp = 1e5;
        u.radius = 15.;
        w.s.units.insert(u);
    }
    w.s.serial = 746;
    for n in 0..128 {
        w.s.zones.push(Zone {
            area_cast: None,
            center: Point::new(n as f64, 0.),
            radius: 75.,
            until: w.tick() + 2 + n,
            owner: w.actor(0),
            kind: ZoneKind::Sight,
        });
    }
    for n in 0..513 {
        let kind = arrow(&mut w, n);
        w.s.shots.push(Shot {
            owner: w.actor(0),
            team: Team::Blue,
            pos: Point::new(-35., 0.),
            dir: Point::new(1., 0.),
            speed: 600.,
            radius: 10.,
            damage: 1.,
            left: 200.,
            kind,
        });
    }
    w.rebuild_index();
    w
}
#[test]
fn dense_fight_no_capacity_loss() {
    let mut a = stress_world();
    assert_eq!(a.s.units.len(), 656);
    assert_eq!(a.s.shots.len(), 513);
    assert_eq!(a.s.zones.len(), 128);
    let start: f64 = a.s.units.iter().map(|(_, u)| u.hp).sum();
    let mut b = World::restore(Route::new(91, 3), &a.snapshot().unwrap()).unwrap();
    for _ in 0..4 {
        a.step_ticks(1).unwrap();
        b.step_ticks(1).unwrap();
        assert_eq!(a.hash(), b.hash());
    }
    assert_eq!(a.s.shots.len(), 0);
    assert_eq!(
        start - a.s.units.iter().map(|(_, u)| u.hp).sum::<f64>(),
        513.
    );
    assert!(a.s.zones.len() < 128);
    a.step_ticks(140).unwrap();
    assert!(a.s.zones.is_empty());
}

#[test]
fn stale_projectile_source_no_wrong_kill_or_crash() {
    let mut w = World::new(Route::new(1, 1), Config::combat_fixture(91)).unwrap();
    let src =
        w.s.units
            .insert(Unit::blank(Kind::Summon, Team::Blue, Point::ZERO, 555));
    let victim = w.actor(5);
    let target = &w.s.units[victim];
    w.s.shots.push(Shot {
        owner: src,
        team: Team::Blue,
        pos: target.pos,
        dir: Point::ZERO,
        speed: 2500.,
        radius: 0.,
        damage: 3000.,
        left: 0.,
        kind: Payload::Basic {
            critical: false,
            target: victim,
            life: 1,
        },
    });
    w.s.units.remove(src);
    let other =
        w.s.units
            .insert(Unit::blank(Kind::Summon, Team::Red, Point::ZERO, 556));
    assert_eq!(src.slot, other.slot);
    w.rebuild_index();
    w.step_ticks(1).unwrap();
    assert!(!w.s.units[victim].alive());
    assert_eq!(w.s.heroes.iter().map(|h| h.kills).sum::<u32>(), 0)
}
#[test]
fn shot_contact_and_vision_against_full_scan() {
    let mut w = stress_world();
    w.s.zones.clear();
    let mut ids = vec![];
    for (id, u) in w.s.units.iter() {
        for team in [Team::Blue, Team::Red] {
            assert_eq!(
                w.visible(team, u),
                team == u.team
                    || w.s.units.iter().any(|(_, v)| v.team == team
                        && v.alive()
                        && v.pos.distance(u.pos) <= v.sight)
            )
        }
        let end = u.pos + Point::new(4200., 125.);
        let select = |other: &Unit| {
            contact(u.pos - other.previous, end - other.pos, other.radius + 10.).is_some()
        };
        let expected: Vec<_> =
            w.s.units
                .iter()
                .filter(|(_, v)| select(v))
                .map(|(j, _)| j)
                .collect();
        w.grid.query(Bounds::sweep(u.pos, end, 10.), &mut ids);
        ids.retain(|&a| select(&w.s.units[a]));
        assert_eq!(ids, expected, "unit {id:?}");
    }
}

#[test]
fn active_world_hash_survives_legal_row_permutations() {
    let mut w = World::new(Route::new(70, 1), Config::combat_rift(7014)).unwrap();
    w.step_ticks(sec(62)).unwrap();
    for s in 0..10 {
        let cmd = Command {
            route: w.route(),
            tick: w.tick(),
            seat: s,
            seq: 1,
            kind: CommandKind::AttackMove(Point::ZERO),
        };
        w.submit(w.seat(s).unwrap(), cmd).unwrap();
    }
    let mut reversed = w.clone();
    reversed.s.units.reverse_rows();
    reversed.rebuild_index();
    assert!(reversed.s.units.valid());
    assert_eq!(w.hash(), reversed.hash());
    for _ in 0..16 {
        w.step_ticks(320).unwrap();
        reversed.step_ticks(320).unwrap();
        for s in [0, 6] {
            assert_eq!(w.observe(s).unwrap(), reversed.observe(s).unwrap())
        }
        assert_eq!(w.hash(), reversed.hash(), "at {}", w.tick());
    }
}

#[test]
fn checked_snapshot_rejects_valid_checksum_with_invalid_indices_or_numbers() {
    let w = World::new(Route::new(34, 2), Config::combat_rift(441)).unwrap();
    for mode in 0..5 {
        let mut other = w.clone();
        match mode {
            0 => other.s.heroes[2].mana = f64::NAN,
            1 => other.s.heroes[6].rank = [9; 4],
            2 => {
                other.s.battle.as_mut().unwrap().forts[0].id = EntityId {
                    slot: u32::MAX,
                    generation: 0,
                }
            }
            3 => other.s.heroes[9].items[0] = 65535,
            _ => other.s.battle.as_mut().unwrap().jungle.camps.clear(),
        }
        let bytes = other.snapshot().unwrap();
        assert!(
            matches!(
                World::restore(w.route(), &bytes),
                Err(Reject::InvalidSnapshot)
            ),
            "case {mode}"
        )
    }
}

// Exercise both original lane geometry and the real objective pit. Extra bodies
// are stationary collision targets. They have no controller or movement logic.
fn terrain_stress(dense: bool) -> World {
    let mut w = World::new(Route::new(8, 1), Config::combat_rift(8877)).unwrap();
    let g = &rift().geo;
    let pit = g.camps.iter().find(|c| c.id == "baron").unwrap().members[0].pos;
    let positions: Vec<_> = g
        .paths
        .iter()
        .flatten()
        .copied()
        .chain(g.camps.iter().map(|c| c.members[0].pos))
        .collect();
    if dense {
        for i in 0..10 {
            let id = w.actor(i);
            let u = &mut w.s.units[id];
            u.pos = pit + Point::new(f64::from(i) * 100. - 500., if i < 5 { -520. } else { 520. });
            u.previous = u.pos;
        }
    }
    let extras = 656 - w.s.units.len();
    let projectiles = if dense { 513 } else { 144 };
    for k in 0..extras {
        let center = if dense {
            pit
        } else {
            positions[k % positions.len()]
        };
        let p = center + Point::new((k % 19) as f64 * 4., (k / 19) as f64 * 4.);
        let kind = match k {
            0..64 => Kind::Summon,
            64..96 => Kind::Ward,
            _ => Kind::Melee,
        };
        let mut u = Unit::blank(kind, Team::Red, p, 20_000 + k as u64);
        u.hp = 1e5;
        u.max_hp = u.hp;
        u.radius = 15.;
        w.s.units.insert(u);
        if k < 128 {
            w.s.zones.push(Zone {
                area_cast: None,
                center: p,
                radius: 75.,
                until: 10 + k as u32,
                owner: w.actor(0),
                kind: ZoneKind::Sight,
            });
        }
        // Avoid aiming at non-damageable wards. The first 64 points already
        // include every lane and jungle camp from the supplied map.
        if k < projectiles {
            let start = if (64..96).contains(&k) {
                if dense { pit } else { positions[0] }
            } else {
                p
            };
            let kind = arrow(&mut w, k as u64);
            w.s.shots.push(Shot {
                owner: w.actor(0),
                team: Team::Blue,
                pos: start,
                dir: Point::new(1., 0.),
                speed: 1200.,
                radius: 10.,
                damage: 1.,
                left: 200.,
                kind,
            });
        }
    }
    w.s.serial = 30_000;
    w.rebuild_index();
    w.account();
    w
}

#[test]
fn distributed_and_pit_contacts_survive_restore_and_reverse() {
    for (dense, count) in [(false, 144), (true, 513)] {
        let mut a = terrain_stress(dense);
        assert_eq!(a.s.shots.len(), count);
        assert_eq!(a.s.units.len(), 656);
        assert_eq!(a.s.zones.len(), 128);
        assert!(a.valid());
        let mut b = World::restore(Route::new(88, 2), &a.snapshot().unwrap()).unwrap();
        b.s.units.reverse_rows();
        b.rebuild_index();
        assert_eq!(a.hash(), b.hash());
        a.step_ticks(1).unwrap();
        b.step_ticks(1).unwrap();
        assert_eq!(a.trace().len(), count);
        assert_eq!(a.trace(), b.trace());
        assert_eq!(a.s.shots.len(), 0);
        assert_eq!(a.hash(), b.hash());
        assert_eq!(a.usage().peaks[6], 656);
        assert_eq!(a.usage().peaks[7], count as u32);
        assert!(a.usage().queries > 0);
    }
}

#[test]
fn projectile_columns_keep_order_at_capacity_edges() {
    let mut w = stress_world();
    let mut row = w.s.shots.iter().next().unwrap();
    for n in [
        3, 4, 5, 31, 32, 33, 127, 128, 129, 511, 512, 513, 1023, 1024, 1025,
    ] {
        w.s.shots.retain_mut(|_| false);
        for k in 0..n {
            row.pos = Point::new(f64::from(k), -f64::from(k));
            row.damage = 2. * f64::from(k) + 1.;
            w.s.shots.push(row.clone());
        }
        assert!(w.s.shots.valid());
        w.s.shots.retain_mut(|s| (s.pos.x as u32).is_multiple_of(2));
        assert!(w.s.shots.valid());
        for (index, shot) in w.s.shots.iter().enumerate() {
            assert_eq!(shot.pos.x, (index * 2) as f64);
            assert_eq!(shot.pos.y, -shot.pos.x);
            assert_eq!(shot.damage, 2. * shot.pos.x + 1.);
        }
    }
}
#[test]
fn saturated_inbox_rejects_atomically_and_event_gaps_are_detectable() {
    let mut w = World::new(Route::new(72, 1), Config::combat_fixture(777)).unwrap();
    let seat = w.seat(0).unwrap();
    let key = w.route();
    let c = |seq| Command {
        route: key,
        seat: 0,
        tick: 0,
        seq,
        kind: CommandKind::Stop,
    };
    let mut log = TraceLog::new(&w).unwrap();
    for seq in 1..=4096 {
        w.submit(seat, c(seq)).unwrap();
    }
    assert_eq!(w.s.pending.len(), 4096);
    assert_eq!(w.usage().peaks[11], 4096);
    assert!(w.usage().capacity[5] >= 4096);
    let full = w.hash();
    assert_eq!(w.submit(seat, c(4097)).unwrap_err(), Reject::Capacity);
    assert_eq!(full, w.hash());
    w.step_ticks(1).unwrap();
    let f = w.observe(0).unwrap();
    assert_eq!(
        (f.first_event, f.next_event, f.events.len()),
        (3073, 4097, 1024)
    );
    assert_eq!(log.capture(&w), Err(Reject::Capacity));
    let mut reset = World::new(Route::new(22, 1), Config::combat_fixture(777)).unwrap();
    let mut log = TraceLog::new(&reset).unwrap();
    assert_eq!(log.capture(&w), Err(Reject::StaleWorld));
    reset.step_ticks(2).unwrap();
    assert_eq!(log.capture(&reset), Err(Reject::MissingInput));
}
