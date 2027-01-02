use crate::{combat::Impact, *};
fn game() -> World {
    World::new(Route::new(5, 1), Config::rift(738)).unwrap()
}
#[test]
fn jungle_purchase_is_bound_to_seats_one_and_six() {
    let mut w = game();
    for seat in 0..SEATS {
        let jungler = [1, 6].contains(&seat);
        assert_eq!(w.trade(seat, Some(1101), 0).is_ok(), jungler);
        let ally = w.actor(seat as u8);
        assert_eq!(
            w.summoner(seat, CommandKind::Smite(ally)) == Err(Reject::Unavailable),
            !jungler
        );
    }
}
fn target(w: &World, k: MonsterKind) -> EntityId {
    w.s.units
        .iter()
        .find(|(_, u)| u.alive() && u.monster == Some(k))
        .unwrap()
        .0
}
fn place(w: &mut World, i: u8, p: Point) {
    let id = w.actor(i);
    let u = &mut w.s.units[id];
    u.pos = rift().reachable(p, u.path_radius, u.team);
    u.previous = u.pos;
    u.path = Default::default();
    w.rebuild_index();
    w.record_sight()
}
fn act(w: &mut World, seat: u8, seq: u64, kind: CommandKind) {
    let c = Command {
        route: w.route(),
        seat,
        tick: w.tick(),
        seq,
        kind,
    };
    w.submit(w.seat(seat).unwrap(), c).unwrap();
}
#[test]
fn blue_reset_and_crest_transfer() {
    let mut w = game();
    w.step_ticks(sec(55)).unwrap();
    assert_eq!(w.summary().monsters, 0);
    w.step_ticks(1).unwrap();
    assert_eq!(w.summary().monsters, 22);
    let blue = target(&w, MonsterKind::Blue);
    let home = w.s.units[blue].pos;
    let id = w.actor(2);
    place(&mut w, 2, home + Point::new(95., 25.));
    w.settle(vec![Impact::basic(id, blue, 600.)]).unwrap();
    let hp = w.s.units[id].hp;
    w.step_ticks(90).unwrap();
    assert!(w.s.units[id].hp < hp);
    place(&mut w, 2, rift().geo.spawns[0]);
    w.step_ticks(sec(18)).unwrap();
    assert_eq!(w.s.units[blue].hp, w.s.units[blue].max_hp);
    assert!(w.s.units[blue].pos.distance(home) < 2.);
    assert_eq!(w.s.units[blue].order, Order::Idle);
    let before = w.s.heroes[2].gold;
    w.settle(vec![Impact::basic(id, blue, 9900.)]).unwrap();
    assert_eq!(w.s.heroes[2].gold, before + 90.);
    assert_eq!(w.s.heroes[2].buffs.blue, w.tick() + sec(120));
    let enemy = w.actor(7);
    w.settle(vec![Impact::basic(enemy, id, 9990.)]).unwrap();
    assert_eq!(w.s.heroes[2].buffs.blue, 0);
    assert!(w.s.heroes[7].buffs.blue > w.tick());
    w.step_ticks(sec(301)).unwrap();
    assert!(w.s.units.get(blue).is_none());
    assert_eq!(
        w.s.units
            .iter()
            .filter(|(_, u)| u.monster == Some(MonsterKind::Blue) && u.alive())
            .count(),
        2
    )
}
#[test]
fn contemporaneous_smites_and_respawn() {
    let mut w = game();
    w.step_ticks(sec(300) + 1).unwrap();
    let dragon =
        w.s.units
            .iter()
            .find(|(_, u)| u.monster.is_some_and(|m| m.element().is_some()))
            .unwrap()
            .0;
    let p = w.s.units[dragon].pos;
    w.s.units[dragon].hp = 800.;
    for i in [1, 6] {
        place(&mut w, i, p + Point::new(90., 0.))
    }
    let mut copy = w.clone();
    for (a, order) in [(&mut w, [1, 6]), (&mut copy, [6, 1])] {
        for i in order {
            act(a, i, 1, CommandKind::Smite(dragon))
        }
        a.step_ticks(1).unwrap();
        let b = a.s.battle.as_ref().unwrap();
        assert_eq!(b.jungle.drakes.iter().flatten().sum::<u8>(), 1);
        assert!(
            a.s.heroes[1].buffs.smite_ready > a.tick()
                && a.s.heroes[6].buffs.smite_ready > a.tick()
        );
        assert!(!a.s.units[dragon].alive());
    }
    assert_eq!(copy.hash(), w.hash());
    let mut restored = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    for g in [&mut w, &mut restored] {
        g.step_ticks(sec(301)).unwrap();
        assert!(g.s.units.get(dragon).is_none());
        assert_eq!(
            g.s.units
                .iter()
                .filter(|(_, u)| u.monster.is_some_and(|m| m.element().is_some()))
                .count(),
            1
        )
    }
    assert_eq!(w.hash(), restored.hash())
}
#[test]
fn replace_krugs_and_no_double_credit() {
    let mut w = game();
    w.step_ticks(sec(68)).unwrap();
    let id = target(&w, MonsterKind::AncientKrug);
    let i = w.actor(7);
    w.settle(vec![
        Impact::basic(i, id, 5000.),
        Impact::basic(i, id, 5000.),
    ])
    .unwrap();
    w.step_ticks(sec(2)).unwrap();
    assert_eq!(
        w.s.units
            .iter()
            .filter(|(_, u)| u.monster == Some(MonsterKind::MiniKrug))
            .count(),
        4
    );
    assert_eq!(w.s.heroes[7].cs, 2);
}
#[test]
fn ward_adds_sight_then_dies_and_ids_revoked() {
    let mut w = game();
    // In mid, friendly waves would still be granting sight after the ward expires.
    let camp = rift()
        .geo
        .camps
        .iter()
        .find(|c| c.id == "chaos-blue")
        .unwrap()
        .members[0]
        .pos;
    place(&mut w, 0, camp + Point::new(55., -55.));
    place(&mut w, 5, camp);
    let p = w.s.units[w.actor(5)].pos;
    act(&mut w, 0, 1, CommandKind::Ward(p));
    w.step_ticks(1).unwrap();
    assert_eq!(w.summary().wards, 1);
    let ward =
        w.s.units
            .iter()
            .find(|(_, u)| u.kind == Kind::Ward)
            .unwrap()
            .0;
    let enemy = w.actor(5);
    let seen = |w: &World, seat, id| w.observe(seat).unwrap().units.iter().any(|u| u.id == id);
    assert!(seen(&w, 5, ward));
    place(&mut w, 0, rift().geo.spawns[0]);
    w.step_ticks(sec(2)).unwrap();
    assert!(seen(&w, 0, enemy));
    assert!(!seen(&w, 5, ward));
    assert_eq!(w.validate_target(5, ward, true), Err(Reject::InvalidTarget));
    w.step_ticks(sec(120)).unwrap();
    assert!(!seen(&w, 0, enemy));
    assert!(w.s.units.get(ward).is_none());
}
#[test]
fn flash_range_and_heal_lockout() {
    let mut w = game();
    place(&mut w, 0, Point::ZERO);
    let id = w.actor(0);
    let p = w.s.units[id].pos;
    act(&mut w, 0, 1, CommandKind::Flash(Point::new(2000., -2000.)));
    w.step_ticks(1).unwrap();
    let after = w.s.units[id].pos;
    assert!((p.distance(after) - 400.).abs() < 1e-6);
    act(&mut w, 0, 2, CommandKind::Flash(Point::ZERO));
    w.step_ticks(1).unwrap();
    assert_eq!(w.s.units[id].pos, after);
    w.s.units[id].hp -= 200.;
    let start = w.s.units[id].hp;
    act(&mut w, 0, 3, CommandKind::Heal(after));
    w.step_ticks(1).unwrap();
    assert_eq!(w.s.units[id].hp, start + 80.);
}

#[test]
fn burns_expire_and_disappear_between_lives() {
    let mut w = game();
    place(&mut w, 0, Point::ZERO);
    place(&mut w, 5, Point::new(140., -140.));
    let id = w.actor(0);
    let foe = w.actor(5);
    w.s.heroes[0].buffs.red = sec(120);
    w.settle(vec![Impact::basic(id, foe, 10.)]).unwrap();
    assert_eq!(w.s.effects.periodic.len(), 1);
    let hp = w.s.units[foe].hp;
    w.step_ticks(1).unwrap();
    assert_eq!(w.s.units[foe].hp, hp - 5.);
    let mut copy = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    w.step_ticks(sec(1)).unwrap();
    copy.step_ticks(sec(1)).unwrap();
    assert_eq!(w.hash(), copy.hash());
    assert!(w.s.units[foe].hp < hp - 5.);
    w.s.units[foe].life += 1;
    w.step_ticks(sec(1)).unwrap();
    assert!(w.s.effects.periodic.is_empty());
}
#[test]
fn grubs_give_one_mite_with_owner_credit() {
    let mut w = game();
    let id = w.actor(0);
    w.s.battle.as_mut().unwrap().jungle.grubs[0] = 3;
    let tower =
        w.s.units
            .iter()
            .find(|(_, u)| u.kind == Kind::Turret && u.team == Team::Red && w.exposed(u))
            .unwrap()
            .0;
    let p = w.s.units[tower].pos;
    place(&mut w, 0, p + Point::new(-420., 380.));
    w.settle(vec![
        Impact::basic(id, tower, 70.),
        Impact::basic(id, tower, 50.),
    ])
    .unwrap();
    w.step_ticks(sec(1) + 2).unwrap();
    let summons: Vec<_> =
        w.s.units
            .iter()
            .filter(|(_, p)| p.kind == Kind::Summon)
            .collect();
    assert_eq!(summons.len(), 1);
    let pet = summons[0].0;
    assert_eq!(summons[0].1.owner, Some(id));
    let foe = w.actor(5);
    w.settle(vec![Impact::basic(pet, foe, 9000.)]).unwrap();
    assert_eq!(w.s.heroes[0].kills, 1);
}
#[test]
fn herald_channeled_from_trinket() {
    let mut w = game();
    place(&mut w, 0, Point::ZERO);
    w.s.heroes[0].buffs.eye = sec(240);
    act(&mut w, 0, 1, CommandKind::Ward(Point::new(450., -450.)));
    w.step_ticks(sec(6)).unwrap();
    assert_eq!(w.summary().summons, 0);
    assert_eq!(w.summary().wards, 0);
    w.step_ticks(2).unwrap();
    assert_eq!(w.summary().summons, 1);
    let h =
        w.s.units
            .iter()
            .find(|(_, v)| v.kind == Kind::Summon)
            .unwrap()
            .1;
    assert_eq!(h.owner, Some(w.actor(0)));
    assert!(h.hp > 4300.);
}
#[test]
fn baron_minion_range_returns_to_base() {
    let mut w = game();
    w.step_ticks(sec(31)).unwrap();
    let id =
        w.s.units
            .iter()
            .find(|(_, v)| v.team == Team::Blue && v.kind == Kind::Melee)
            .unwrap()
            .0;
    let range = w.s.units[id].range;
    let p = w.s.units[id].pos;
    place(&mut w, 1, p);
    w.s.heroes[1].buffs.baron = w.tick() + 30;
    w.step_ticks(10).unwrap();
    assert!(w.s.units[id].empowered);
    assert_eq!(w.s.units[id].range, range + 75.);
    w.step_ticks(30).unwrap();
    assert_eq!(w.s.units[id].range, range);
    assert!(!w.s.units[id].empowered)
}

fn give_soul(w: &mut World, element: MonsterKind) {
    let j = &mut w.s.battle.as_mut().unwrap().jungle;
    j.elements[2] = element;
    j.drakes[0][element.element().unwrap()] = 4;
    for i in 0..5 {
        w.refresh_stats(i)
    }
}
#[test]
fn dragon_soul_strikes_once_per_cooldown_and_only_enemies() {
    for k in [MonsterKind::Infernal, MonsterKind::Hextech] {
        let mut w = game();
        give_soul(&mut w, k);
        for seat in [0, 2, 5, 6] {
            place(&mut w, seat, Point::new(seat as f64 * 30., 0.))
        }
        let actor = w.actor(0);
        let target = w.actor(5);
        let other = w.actor(6);
        let friend = w.actor(2);
        let before = w.s.units[other].hp;
        let safe = w.s.units[friend].hp;
        let hit = Impact::basic(actor, target, 10.);
        w.settle(vec![hit, hit]).unwrap();
        let now = w.s.units[other].hp;
        assert!(before - now >= 24.);
        assert_eq!(safe, w.s.units[friend].hp);
        w.settle(vec![hit]).unwrap();
        assert_eq!(now, w.s.units[other].hp)
    }
}
#[test]
fn mountain_ocean_chemtech_and_cloud() {
    let mut w = game();
    give_soul(&mut w, MonsterKind::Mountain);
    let a = w.actor(0);
    let b = w.actor(5);
    place(&mut w, 0, Point::ZERO);
    w.step_ticks(301).unwrap();
    let shield = w
        .observe(0)
        .unwrap()
        .units
        .iter()
        .find(|v| v.seat == Some(0))
        .unwrap()
        .effects
        .shield;
    assert!(shield >= 220.);
    let hp = w.s.units[a].hp;
    w.settle(vec![Impact::basic(b, a, 50.)]).unwrap();
    assert_eq!(w.s.units[a].hp, hp);
    let mut w = game();
    give_soul(&mut w, MonsterKind::Ocean);
    place(&mut w, 0, Point::ZERO);
    w.s.units[a].hp = 200.;
    w.settle(vec![Impact::basic(a, b, 10.)]).unwrap();
    w.step_ticks(242).unwrap();
    assert!(w.s.units[a].hp > 345.);
    let mut w = game();
    give_soul(&mut w, MonsterKind::Chemtech);
    w.s.units[a].hp = 120.;
    assert!(w.s.units[a].control(0, 100) <= 77);
    let mut w = game();
    give_soul(&mut w, MonsterKind::Cloud);
    w.step_ticks(1).unwrap();
    assert!(w.s.units[a].moving_speed(1) > 420.);
}

// The tick and the contact time are identical. Neither blue's earlier seat
// nor red's later seat is a legitimate tiebreak for securing a neutral camp.
#[test]
fn exact_smite_tie_is_not_fixed_to_a_team_or_player_slot() {
    let mut base = game();
    base.step_ticks(sec(300) + 1).unwrap();
    let dragon = base
        .s
        .units
        .iter()
        .find(|(_, u)| u.monster.is_some_and(|k| k.element().is_some()))
        .unwrap()
        .0;
    let p = base.s.units[dragon].pos;
    for i in [1, 6] {
        place(&mut base, i, p + Point::new(110., 0.));
    }
    for hp in [300., 800.] {
        let mut wins = [0u32; 2];
        for seed in 1..=64 {
            let mut a = base.clone();
            a.s.cfg.seed = seed;
            a.s.units[dragon].hp = hp;
            let mut b = World::restore(Route::new(7, 2), &a.snapshot().unwrap()).unwrap();
            b.s.units.reverse_rows();
            b.rebuild_index();
            for (w, order) in [(&mut a, [1, 6]), (&mut b, [6, 1])] {
                for i in order {
                    act(w, i, 1, CommandKind::Smite(dragon))
                }
                w.step_ticks(1).unwrap();
                assert_eq!(
                    w.trace()
                        .iter()
                        .filter(|p| p.target == dragon && p.lethal)
                        .count(),
                    1
                );
                assert!(!w.s.units[dragon].alive());
                assert!(
                    w.s.heroes[1].buffs.smite_ready > w.tick()
                        && w.s.heroes[6].buffs.smite_ready > w.tick()
                );
            }
            assert_eq!(a.hash(), b.hash());
            assert_eq!(a.trace(), b.trace());
            let side =
                a.s.battle
                    .as_ref()
                    .unwrap()
                    .jungle
                    .drakes
                    .iter()
                    .position(|t| t.iter().sum::<u8>() == 1)
                    .unwrap();
            wins[side] += 1;
        }
        println!("simultaneous smites, hp {hp}: {wins:?}");
        assert!(
            wins.iter().all(|&n| n > 0),
            "all exact ties went to the same team {wins:?} hp={hp}"
        );
    }
}

#[test]
fn burn_refresh_on_last_pulse_never_double_hits() {
    let mut w = game();
    place(&mut w, 0, Point::ZERO);
    place(&mut w, 5, Point::new(140., -140.));
    let a = w.actor(0);
    let b = w.actor(5);
    w.s.heroes[0].buffs.red = sec(120);
    let mut times = vec![];
    for t in 0..=sec(5) {
        if t == 0 || t == sec(2) {
            w.s.magic.immediate.push(Impact::basic(a, b, 10.));
        }
        w.step_ticks(1).unwrap();
        for _ in w
            .trace()
            .iter()
            .filter(|e| e.source == a && e.target == b && e.loss == 5.)
        {
            times.push(t);
        }
    }
    assert_eq!(times, [0, 31, 61, 91, 122]);
    assert!(w.s.effects.periodic.is_empty());
}
