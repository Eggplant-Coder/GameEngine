//! R006 settlement invariants and V7 public projections.
use crate::{combat::Impact, *};

fn start() -> World {
    World::new(Route::new(1, 1), Config::combat_rift(42)).unwrap()
}
fn hit(w: &mut World, from: EntityId, victim: u8, damage: f64) {
    w.settle(vec![Impact::spell(
        from,
        w.actor(victim),
        damage,
        DamageType::True,
    )])
    .unwrap();
}
fn move_to(w: &mut World, seat: u8, p: Point) {
    let id = w.actor(seat);
    w.s.units[id].pos = p;
    w.s.units[id].previous = p;
    w.rebuild_index();
}
fn tower(w: &World) -> EntityId {
    w.s.units
        .iter()
        .find(|(_, u)| u.kind == Kind::Turret && u.team == Team::Blue)
        .unwrap()
        .0
}

#[test]
fn tower_credit_is_distinct_from_source_and_hidden_assists_update_only_score() {
    let mut w = start();
    let turret = tower(&w);
    let (carry, jungle, support) = (w.actor(0), w.actor(2), w.actor(4));
    for seat in [4, 2, 4, 0] {
        let from = w.actor(seat);
        hit(&mut w, from, 5, 12.);
    }
    let before = w.observe(7).unwrap();
    assert_eq!(before.tab[4].champion, Some(Champion::Leona));
    hit(&mut w, turret, 5, 5000.);
    w.step_ticks(4).unwrap();
    let (blue, red) = (w.observe(0).unwrap(), w.observe(7).unwrap());
    for f in [&blue, &red] {
        assert_eq!(f.kills, [1, 0]);
        assert_eq!(f.kill_feed.len(), 1);
        let k = f.kill_feed[0];
        assert_eq!((k.killer_seat, k.victim_seat, k.assist_mask), (0, 5, 20));
        assert!((k.age_seconds - 0.132).abs() < 1e-6);
        assert_eq!(f.scoreboard[0].kills, 1);
        assert_eq!(f.scoreboard[5].deaths, 1);
        assert!(f.scoreboard[5].dead);
        assert_eq!(f.scoreboard[5].respawn_seconds, 10);
        assert_eq!(f.scoreboard[2].assists, 1);
        assert_eq!(f.scoreboard[4].assists, 1);
        assert_eq!(f.scoreboard[0].assists, 0);
    }
    assert_eq!(red.tab[4], before.tab[4]);
    assert_eq!(red.scoreboard[4].level, 0);
    assert!(
        red.units
            .iter()
            .all(|u| ![carry, jungle, support].contains(&u.id))
    );
    let death = red
        .events
        .iter()
        .find(|e| e.kind == EventKind::Death)
        .unwrap();
    assert_eq!(death.source, None); // the enemy tower is out of red sight
    let credit = death.death.unwrap();
    assert_eq!((credit.killer, credit.assists), (Some(carry), 20));
    assert!(credit.death_id > 0);
    assert!(!serde_json::to_string(&red).unwrap().contains("death_id"));
    assert_eq!(w.s.heroes[4].assists, 1);
    assert_eq!(w.s.heroes[0].kills, 1);
    assert_eq!(w.s.heroes[5].deaths, 1);
    let restored = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    assert_eq!(restored.observe(7).unwrap(), red);
    w.step_ticks(147).unwrap();
    assert_eq!(w.observe(0).unwrap().kill_feed.len(), 1);
    w.step_ticks(1).unwrap();
    let expired = w.observe(0).unwrap();
    assert!(expired.kill_feed.is_empty());
    assert!(expired.scoreboard[5].dead);
    assert_eq!(expired.scoreboard[5].respawn_seconds, 6);
    w.step_ticks(154).unwrap();
    let renewed = w.observe(0).unwrap();
    assert!(!renewed.scoreboard[5].dead);
    assert_eq!(renewed.scoreboard[5].respawn_seconds, 0);
    assert_eq!(renewed.scoreboard[5].deaths, 1);
    assert!(renewed.units.iter().all(|u| u.seat != Some(5)));
}

#[test]
fn coalesced_hits_credit_lethal_source_and_distinct_deaths_only_once() {
    let mut w = start();
    let (a, b, c, d, s) = (w.actor(0), w.actor(1), w.actor(5), w.actor(6), w.actor(4));
    move_to(&mut w, 0, Point::new(-230., 210.));
    move_to(&mut w, 5, Point::new(210., -230.));
    hit(&mut w, s, 5, 1.);
    hit(&mut w, s, 6, 1.);
    hit(&mut w, b, 5, 1.);
    w.settle(vec![
        Impact::spell(a, c, 9000., DamageType::True),
        Impact::spell(b, d, 9000., DamageType::True),
    ])
    .unwrap();
    let red = w.observe(5).unwrap();
    assert_eq!(red.kills, [2, 0]);
    assert_eq!(red.scoreboard[4].assists, 2);
    assert_eq!(red.scoreboard[1].kills, 1);
    assert_eq!(red.scoreboard[1].assists, 1);
    let feed = &red.kill_feed;
    assert_eq!(feed.len(), 2);
    let deaths: Vec<_> = red
        .events
        .iter()
        .filter_map(|e| e.death.map(|d| (e, d)))
        .collect();
    assert_eq!(deaths.len(), 2);
    assert_ne!(deaths[0].1.death_id, deaths[1].1.death_id);
    for (e, k) in &deaths {
        if e.target == Some(c) {
            assert_eq!(k.killer, Some(a));
            assert_eq!(k.assists, 18);
        } else {
            assert_eq!(e.target, Some(d));
            assert_eq!(k.killer, Some(b));
            assert_eq!(k.assists, 16);
        }
    }
    let blue = w.observe(0).unwrap();
    assert_eq!(blue.kill_feed, red.kill_feed);
    let visible = blue
        .events
        .iter()
        .find(|e| e.kind == EventKind::Death && e.target == Some(c))
        .unwrap();
    assert_eq!(visible.source, Some(a));
    assert_eq!(
        visible.death,
        deaths
            .iter()
            .find(|(e, _)| e.target == Some(c))
            .unwrap()
            .0
            .death
    );
    assert_eq!(blue.scoreboard[5].deaths, 1);
    assert_eq!(w.s.heroes[4].assists, 2);
}

#[test]
fn last_seen_freezes_visible_values_and_kda_reconciles_without_incrementing_twice() {
    let mut w = start();
    let id = w.actor(5);
    move_to(&mut w, 0, Point::new(-150., 120.));
    move_to(&mut w, 5, Point::new(150., -120.));
    w.s.heroes[5].cs = 40;
    w.s.heroes[5].kills = 2;
    w.s.heroes[5].assists = 1;
    w.s.units[id].shield = 55.;
    w.s.units[id].shield_until = 100;
    w.record_sight();
    let seen = w.observe(0).unwrap();
    let old = seen.units.iter().find(|u| u.seat == Some(5)).unwrap();
    let home = w.s.heroes[5].home;
    move_to(&mut w, 5, home);
    w.s.heroes[5].cs = 48;
    w.s.heroes[5].mana = 7.;
    w.s.heroes[5].deaths = 1;
    w.s.units[id].shield = 0.;
    w.s.heroes[5].items[1] = 1055;
    w.record_sight();
    let other = w.actor(6);
    hit(&mut w, id, 1, 5000.);
    hit(&mut w, id, 2, 2.);
    hit(&mut w, other, 2, 5000.);
    w.record_sight();
    let hidden = w.observe(0).unwrap();
    let k = hidden.scoreboard[5];
    assert_eq!((k.kills, k.deaths, k.assists, k.cs), (3, 0, 2, 40));
    let history = hidden.history.iter().find(|h| h.seat == 5).unwrap();
    assert_eq!(history.pos, old.pos);
    assert_eq!(history.max_hp, old.max_hp);
    assert_eq!(history.mana, old.mana);
    assert_eq!(history.max_mana, old.max_mana);
    assert_eq!(history.shield, 55.);
    assert_eq!(hidden.tab[5].items, seen.tab[5].items);
    assert_eq!(history.tick, 0);
    let snapshot = w.snapshot().unwrap();
    assert_eq!(
        World::restore(w.route(), &snapshot)
            .unwrap()
            .observe(0)
            .unwrap(),
        hidden
    );
    move_to(&mut w, 5, Point::new(150., -120.));
    w.record_sight();
    let f = w.observe(0).unwrap();
    let k = f.scoreboard[5];
    assert_eq!((k.kills, k.deaths, k.assists, k.cs), (3, 1, 2, 48));
    assert_eq!(f.tab[5].items[1], 1055);
    assert!(f.history.iter().all(|h| h.seat != 5));
}

#[test]
fn kill_credit_boundary_is_the_existing_inclusive_window() {
    for age in [454, 455, 456] {
        let mut w = start();
        let (a, t) = (w.actor(0), tower(&w));
        hit(&mut w, a, 5, 1.);
        w.step_ticks(age).unwrap();
        hit(&mut w, t, 5, 5000.);
        let f = w.observe(0).unwrap();
        let credited = age <= 455;
        assert_eq!(f.kill_feed.len(), usize::from(credited));
        assert_eq!(f.scoreboard[5].dead, credited);
        assert_eq!(f.kills[0], u32::from(credited));
    }
}

#[test]
fn monster_execution_visibility_matrix_does_not_fabricate_a_kill() {
    let mut origin = start();
    origin.step_ticks(sec(370)).unwrap();
    for (epic, seen) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut w = origin.clone();
        let source =
            w.s.units
                .iter()
                .find(|(_, u)| u.monster.is_some_and(|m| m.epic() == epic))
                .unwrap()
                .0;
        if seen {
            move_to(&mut w, 0, Point::new(-210., 150.));
            move_to(&mut w, 5, Point::new(110., -70.));
        }
        let id = w.actor(5);
        assert_eq!(w.visible(Team::Blue, &w.s.units[id]), seen);
        hit(&mut w, source, 5, 25000.);
        w.step_ticks(1).unwrap();
        let blue = w.observe(0).unwrap();
        let red = w.observe(5).unwrap();
        for f in [&blue, &red] {
            assert_eq!(f.kills, [0, 0]);
            assert!(f.kill_feed.is_empty())
        }
        assert_eq!(blue.scoreboard[5].dead, seen || epic);
        assert_eq!(blue.scoreboard[5].deaths, u32::from(seen || epic));
        assert_eq!(blue.scoreboard[5].respawn_seconds > 0, seen || epic);
        assert!(red.scoreboard[5].dead);
        assert_eq!(red.scoreboard[5].deaths, 1);
        assert_eq!(
            blue.events
                .iter()
                .any(|e| e.target == Some(id) && e.kind == EventKind::Death),
            seen
        );
        if !seen {
            assert!(blue.history.iter().all(|h| h.seat != 5));
        }
    }
}

#[test]
fn same_killer_can_occupy_multiple_slots_and_newest_ten_survive() {
    let mut w = start();
    let a = w.actor(0);
    for i in 0..11 {
        let seat = 5 + i % 5;
        let v = w.actor(seat);
        // Exercise the buffer independently of normal respawn duration.
        w.s.heroes[seat as usize].respawn_tick = 0;
        w.s.units[v].hp = w.s.units[v].max_hp;
        hit(&mut w, a, seat, 15000.);
    }
    let f = w.observe(0).unwrap();
    assert_eq!(f.kills, [11, 0]);
    assert_eq!(f.kill_feed.len(), 10);
    assert_eq!(f.kill_feed.first().unwrap().victim_seat, 6);
    assert_eq!(f.kill_feed.last().unwrap().victim_seat, 5);
    assert!(
        f.kill_feed
            .iter()
            .all(|k| k.killer_seat == 0 && k.assist_mask == 0)
    );
}

#[test]
fn invalid_credit_is_rejected_by_ls14_and_hidden_handles_stay_private() {
    let mut w = start();
    let a = w.actor(0);
    hit(&mut w, a, 5, 9000.);
    let f = w.observe(5).unwrap();
    let public = serde_json::to_value(&f).unwrap();
    let delivered = public["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "Death")
        .unwrap();
    assert!(delivered["source"].is_null());
    assert_eq!(delivered["death"]["killer_seat"], 0);
    assert_eq!(delivered["death"]["assist_mask"], 0);
    assert!(delivered["death"].get("death_id").is_none());
    assert!(delivered["death"].get("killer").is_none());
    assert!(World::restore(w.route(), &w.snapshot().unwrap()).is_ok());
    for i in 0..5 {
        let mut broken = w.clone();
        let d = broken.s.events[1]
            .log
            .iter_mut()
            .find_map(|e| e.death.as_mut())
            .unwrap();
        match i {
            0 => d.death_id = 0,
            1 => d.killer_seat = Some(7),
            2 => d.assists = 1,
            3 => d.victim_seat = 4,
            _ => d.assists = 1 << 12,
        }
        let bytes = broken.snapshot().unwrap();
        assert!(matches!(
            World::restore(w.route(), &bytes),
            Err(Reject::InvalidSnapshot)
        ));
    }
}
