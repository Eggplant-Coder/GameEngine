use crate::{
    combat::{DamageType, Impact},
    *,
};
fn arena() -> World {
    let mut w = World::new(Route::new(1, 1), Config::combat_fixture(7)).unwrap();
    for h in &mut w.s.heroes {
        h.gold = 10000.
    }
    w
}
#[test]
fn shop_and_regeneration_share_both_staircases() {
    let mut w = World::new(Route::new(1, 1), Config::combat_rift(42)).unwrap();
    let radius = w.rules.lane.assumptions.shop_radius;
    for i in 0..SEATS {
        let id = w.actor(i as u8);
        let side = w.s.units[id].team.side();
        let center = rift().geo.spawns[side];
        let direction = if side == 0 { 1. } else { -1. };
        let inward = Point::new(direction, 0.);
        for point in [
            center + inward * radius,
            center + Point::new(0., -direction * 1100.),
            center + Point::new(760., -760.) * direction,
        ] {
            w.s.units[id].pos = point;
            assert!(w.actions(i).shop);
        }
        w.trade(i, Some(2003), 0).unwrap();
        for point in [center + inward * (radius + 1.), rift().geo.spawns[1 - side]] {
            w.s.units[id].pos = point;
            assert!(!w.actions(i).shop);
            assert_eq!(w.trade(i, Some(2003), 0), Err(Reject::OutOfRange));
            assert_eq!(w.trade(i, None, 0), Err(Reject::OutOfRange));
        }
        w.s.units[id].pos = center + inward * radius;
        w.trade(i, None, 0).unwrap();
    }

    // All ten seats are on the boundary. Skip regular 30-tick regeneration.
    for i in 0..SEATS {
        let id = w.actor(i as u8);
        w.s.units[id].hp = 100.;
        w.s.heroes[i].mana = 0.;
    }
    w.s.tick = ms(250);
    w.upkeep();
    for i in 0..SEATS {
        let id = w.actor(i as u8);
        let u = &mut w.s.units[id];
        assert_eq!(u.hp, 100. + u.max_hp * 0.02);
        let h = &mut w.s.heroes[i];
        assert_eq!(h.mana, h.max_mana * 0.025);
        u.pos = Point::ZERO;
        u.hp = 100.;
        h.mana = 0.;
    }
    w.s.tick = ms(750);
    w.upkeep();
    let id = w.actor(0);
    assert_eq!(w.s.units[id].hp, 100.);
    assert_eq!(w.s.heroes[0].mana, 0.);
    // Active Homeguard restores missing resources on the same steps.
    w.s.tick = sec(1);
    w.s.heroes[0].travel.buff = true;
    w.s.units[id].pos = rift().geo.spawns[0] + Point::new(760., -760.);
    w.travel_upkeep();
    assert!(w.s.units[id].hp > 100.);
    assert!(w.s.heroes[0].mana > 0.);
    w.s.units[id].pos = Point::ZERO;
    w.s.units[id].hp = 0.;
    assert!(w.actions(0).shop);
    w.trade(0, Some(2003), 0).unwrap();
}

#[test]
fn component_tree_and_atomic_purchase() {
    let mut w = arena();
    let start = w.s.heroes[0].gold;
    w.trade(0, Some(1037), 0).unwrap();
    w.trade(0, None, 0).unwrap();
    assert_eq!(w.s.heroes[0].gold, start - 262.5);
    w.trade(0, Some(1036), 0).unwrap();
    w.trade(0, Some(2022), 0).unwrap();
    let snapshot = w.s.heroes[0].items;
    let gold = w.s.heroes[0].gold;
    w.s.heroes[0].gold = 500.;
    assert_eq!(w.trade(0, Some(3078), 0), Err(Reject::InsufficientGold));
    assert_eq!(snapshot, w.s.heroes[0].items);
    w.s.heroes[0].gold = gold;
    w.trade(0, Some(3078), 0).unwrap();
    assert_eq!(w.s.heroes[0].gold, start - 262.5 - 3333.);
    assert_eq!(w.s.heroes[0].items.iter().filter(|v| **v != 0).count(), 1);
    assert_eq!(w.trade(0, Some(3057), 0), Err(Reject::Unavailable));
}
#[test]
fn stasis_immune_and_item_cooldown() {
    let mut w = arena();
    let id = w.actor(3);
    let foe = w.actor(6);
    w.trade(3, Some(3157), 0).unwrap();
    w.use_item(3, 0, Point::ZERO).unwrap();
    let hp = w.s.units[id].hp;
    w.settle(vec![Impact::spell(foe, id, 4300., DamageType::True)])
        .unwrap();
    assert_eq!(hp, w.s.units[id].hp);
    assert!(!w.observe(3).unwrap().me.actions.locomotion);
    w.step_ticks(151).unwrap();
    assert!(w.observe(3).unwrap().me.actions.locomotion);
    assert_eq!(w.use_item(3, 0, Point::ZERO), Err(Reject::Cooldown));
    w.settle(vec![Impact::spell(foe, id, 100., DamageType::True)])
        .unwrap();
    assert_eq!(hp - 100., w.s.units[id].hp)
}
#[test]
fn thorns_only_once_and_critical_ashe_scaling() {
    let mut w = arena();
    let a = w.actor(0);
    let d = w.actor(7);
    w.trade(0, Some(3031), 0).unwrap();
    w.trade(7, Some(3075), 0).unwrap();
    let hp = w.s.units[a].hp;
    let before = w.s.units[d].hp;
    w.settle(vec![Impact::basic(a, d, 100.)]).unwrap();
    assert!((before - w.s.units[d].hp - resisted(132.5, w.s.units[d].armor)).abs() < 0.0001);
    assert!((hp - w.s.units[a].hp - resisted(27.5, w.s.units[a].mr)).abs() < 0.0001);
    assert!(w.trace().len() <= 2);
}
#[test]
fn trinity_arms_only_once() {
    let mut w = arena();
    let id = w.actor(5);
    let v = w.actor(1);
    w.s.heroes[5].rank[0] = 1;
    w.trade(5, Some(3078), 0).unwrap();
    let ad = w.rules.champions[Champion::Ezreal as usize].ad;
    w.cast(5, Slot::Q, w.s.units[id].pos + Point::new(-800., 0.), None)
        .unwrap();
    let hp = w.s.units[v].hp;
    for _ in 0..2 {
        w.settle(vec![Impact::basic(id, v, 50.)]).unwrap();
    }
    assert!((hp - w.s.units[v].hp - resisted(100. + ad * 2., w.s.units[v].armor)).abs() < 0.00001);
}
#[test]
fn control_ward_disables_and_reveals_totem() {
    let mut w = World::new(Route::new(3, 1), Config::combat_rift(842)).unwrap();
    let a = w.actor(1);
    let e = w.actor(6);
    let p = Point::ZERO;
    w.trade(1, Some(2055), 0).unwrap();
    w.s.units[a].pos = p;
    w.s.units[e].pos = p + Point::new(200., -50.);
    w.rebuild_index();
    w.summoner(6, CommandKind::Ward(p)).unwrap();
    w.s.units[e].pos = w.s.heroes[6].home;
    w.rebuild_index();
    w.step_ticks(120).unwrap();
    let seen = |w: &World| w.observe(6).unwrap().units.iter().any(|u| u.id == a);
    assert!(seen(&w));
    w.use_item(1, 0, Point::new(15., 0.)).unwrap();
    w.step_ticks(1).unwrap();
    assert!(!seen(&w));
    let wards: Vec<_> = w
        .observe(1)
        .unwrap()
        .units
        .into_iter()
        .filter(|u| u.kind == Kind::Ward)
        .collect();
    assert_eq!(wards.len(), 2);
    let c =
        w.s.units
            .iter()
            .find(|(_, u)| u.kind == Kind::Ward && u.team == Team::Blue)
            .unwrap()
            .0;
    w.settle((0..4).map(|_| Impact::basic(e, c, 100.)).collect())
        .unwrap();
    w.step_ticks(1).unwrap();
    assert!(seen(&w));
}
#[test]
fn only_junglers_buy_and_upgrade_smite() {
    let mut w = World::new(Route::new(1, 1), Config::combat_rift(3)).unwrap();
    assert_eq!(w.trade(0, Some(1102), 0), Err(Reject::Unavailable));
    w.trade(1, Some(1102), 0).unwrap();
    assert_eq!(w.trade(1, None, 0), Err(Reject::Unavailable));
    w.step_ticks(sec(56)).unwrap();
    let id = w.actor(1);
    let target =
        w.s.units
            .iter()
            .find(|(_, u)| u.monster == Some(MonsterKind::Blue))
            .unwrap()
            .0;
    let xp = w.s.heroes[1].level;
    w.settle(vec![Impact::basic(id, target, 10000.)]).unwrap();
    assert!(w.s.heroes[1].level > xp);
    assert_eq!(w.s.heroes[1].cs, 4);
}

#[test]
fn jungle_treats_change_smite_and_are_not_shared() {
    let mut w = World::new(Route::new(1, 1), Config::combat_rift(789)).unwrap();
    w.trade(1, Some(1102), 0).unwrap();
    w.step_ticks(sec(56)).unwrap();
    let id = w.actor(1);
    let foe =
        w.s.units
            .iter()
            .find(|(_, u)| u.monster == Some(MonsterKind::Blue))
            .unwrap()
            .0;
    let p = w.s.units[foe].pos;
    w.s.units[id].pos = p + Point::new(90., 0.);
    w.rebuild_index();
    w.settle(vec![Impact::basic(id, foe, 40.)]).unwrap();
    let hp = w.s.units[foe].hp;
    w.step_ticks(sec(1) + 1).unwrap();
    assert!(w.s.units[foe].hp < hp);
    assert_eq!(w.s.heroes[6].gear.treats, 0);
    w.s.heroes[1].gear.treats = 14;
    w.settle(vec![Impact::basic(id, foe, 10000.)]).unwrap();
    w.step_ticks(1).unwrap();
    let next =
        w.s.units
            .iter()
            .find(|(_, u)| u.monster == Some(MonsterKind::Red))
            .unwrap()
            .0;
    let p = w.s.units[next].pos;
    w.s.units[id].pos = p + Point::new(10., 0.);
    w.rebuild_index();
    w.summoner(1, CommandKind::Smite(next)).unwrap();
    let before = w.s.units[next].hp;
    w.step_ticks(1).unwrap();
    assert!((before - w.s.units[next].hp - 1000.).abs() < 1e-7);
}
#[test]
fn three_distinct_item_procs_and_replay() {
    let mut w = arena();
    let owner = w.actor(0);
    let enemy = w.actor(6);
    w.trade(0, Some(6672), 0).unwrap();
    w.trade(0, Some(3153), 0).unwrap();
    let mut copy = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    for g in [&mut w, &mut copy] {
        g.s.units[enemy].max_hp = 5000.;
        g.s.units[enemy].hp = 5000.;
        for _ in 0..3 {
            g.settle(vec![Impact::basic(owner, enemy, 50.)]).unwrap()
        }
        assert!((g.s.units[enemy].slow - 0.30).abs() < 1e-7);
        assert_eq!(g.s.heroes[0].gear.kraken, 0);
        assert_eq!(g.trace().len(), 4);
    }
    assert_eq!(w.hash(), copy.hash());
}
#[test]
fn luden_spends_one_charge_on_a_multi_hit_cast() {
    let mut w = arena();
    let owner = w.actor(8);
    let a = w.actor(0);
    let b = w.actor(1);
    w.trade(8, Some(6655), 0).unwrap();
    w.s.heroes[8].rank[0] = 1;
    for (v, x) in [(owner, 0.), (a, 350.), (b, 590.)] {
        w.s.units[v].pos = Point::new(x, 0.);
        w.s.units[v].mr = 0.;
    }
    w.rebuild_index();
    w.cast(8, Slot::Q, Point::new(1300., 0.), None).unwrap();
    let (a0, b0) = (w.s.units[a].hp, w.s.units[b].hp);
    w.step_ticks(95).unwrap();
    assert!(a0 - w.s.units[a].hp > 280.);
    assert!(b0 - w.s.units[b].hp > 225.);
    assert!(b0 - w.s.units[b].hp < 242.);
    assert!(w.s.heroes[8].gear.active_until(6655) > w.tick());
}

#[test]
fn companion_may_not_secure_last_health_of_an_epic() {
    let mut w = arena();
    let owner = w.actor(7);
    let mut target = crate::state::Unit::blank(Kind::Monster, Team::Neutral, Point::ZERO, 111);
    target.monster = Some(MonsterKind::Baron);
    target.max_hp = 10000.;
    target.hp = 10.;
    let id = w.s.units.insert(target);
    let mut strike = Impact::spell(owner, id, 9., DamageType::True);
    strike.tag = crate::combat::AttackTag::Companion;
    w.settle(vec![strike, strike]).unwrap();
    assert_eq!(w.s.units[id].hp, 1.);
    w.settle(vec![strike]).unwrap();
    assert_eq!(w.s.units[id].hp, 1.);
    w.settle(vec![Impact::basic(owner, id, 5.)]).unwrap();
    assert!(!w.s.units[id].alive());
}

#[test]
fn finish_reference_builds_and_sterak_threshold() {
    let mut w = arena();
    let id = w.actor(6);
    let other = w.actor(1);
    let ad = w.s.units[id].ad;
    w.trade(6, Some(3053), 0).unwrap();
    assert!((w.s.units[id].ad - 1.5 * ad).abs() < 0.01);
    let max = w.s.units[id].max_hp;
    w.settle(vec![Impact::spell(other, id, max * 0.8, DamageType::True)])
        .unwrap();
    assert!((w.s.units[id].hp - (max * 0.2 + 240.)).abs() < 0.01);
    assert!(w.s.heroes[6].gear.active_until(3053) > w.tick());
    w.settle(vec![Impact::spell(other, id, 25., DamageType::True)])
        .unwrap();
    assert!((w.s.units[id].hp - (max * 0.2 + 215.)).abs() < 0.01);
    let a = w.actor(0);
    w.trade(0, Some(3036), 0).unwrap();
    let hp = w.s.units[id].hp;
    let armor = w.s.units[id].armor;
    w.settle(vec![Impact::basic(a, id, 100.)]).unwrap();
    let expected = resisted(125. * 1.04, armor * 0.65);
    assert!((hp - w.s.units[id].hp - expected).abs() < 0.001);
}
#[test]
fn seeded_crit_and_replay() {
    let mut w = arena();
    let ez = w.actor(5);
    w.trade(5, Some(3031), 0).unwrap();
    for _ in 0..3 {
        w.trade(5, Some(1018), 0).unwrap();
    }
    let mut b = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    let r: Vec<_> = (0..100).map(|_| w.roll_critical(ez)).collect();
    assert_eq!(r, (0..100).map(|_| b.roll_critical(ez)).collect::<Vec<_>>());
    let count = r.into_iter().filter(|v| *v).count();
    assert_eq!(count, 70);
    assert_eq!(w.hash(), b.hash());
}
#[test]
fn armor_shred_and_magic_burn_have_boundary() {
    let mut w = arena();
    let user = w.actor(9);
    let enemy = w.actor(1);
    w.trade(9, Some(6653), 0).unwrap();
    w.trade(9, Some(3135), 0).unwrap();
    w.s.units[enemy].pos = Point::new(1500., 440.);
    w.s.units[enemy].mr = 100.;
    let before = w.s.units[enemy].hp;
    w.settle(vec![Impact::spell(user, enemy, 160., DamageType::Magic)])
        .unwrap();
    assert!((before - w.s.units[enemy].hp - 100.).abs() < 1e-6);
    w.step_ticks(181).unwrap();
    assert!(w.s.units[enemy].hp < before - 108.);
    assert!(w.s.effects.periodic.is_empty());
}

#[test]
fn temporary_and_overheal_shields_have_independent_expiry() {
    let mut w = arena();
    let a = w.actor(0);
    let b = w.actor(7);
    w.trade(0, Some(3072), 0).unwrap();
    w.s.units[b].armor = 0.;
    w.settle(vec![Impact::basic(a, b, 200.)]).unwrap();
    assert!((w.s.units[a].overheal - 30.).abs() < 0.001);
    w.s.units[a].shield = 10.;
    w.s.units[a].shield_until = 20;
    w.settle(vec![Impact::spell(b, a, 16., DamageType::True)])
        .unwrap();
    assert_eq!(w.s.units[a].shield, 0.);
    w.step_ticks(30).unwrap();
    assert!((w.s.units[a].overheal - 24.).abs() < 0.001);
    w.trade(0, None, 0).unwrap();
    assert_eq!(w.s.units[a].overheal, 0.)
}
#[test]
fn grievous_wounds_and_summoner_haste() {
    let mut w = arena();
    let a = w.actor(0);
    let b = w.actor(5);
    w.trade(5, Some(3075), 0).unwrap();
    w.trade(0, Some(3158), 0).unwrap();
    w.settle(vec![Impact::basic(a, b, 50.)]).unwrap();
    w.s.units[a].hp = 100.;
    w.summoner(0, CommandKind::Heal(w.s.units[a].pos)).unwrap();
    assert!((w.s.units[a].hp - 148.).abs() < 1e-7);
    assert_eq!(w.s.heroes[0].buffs.heal_ready, at(240. / 1.1));
    w.step_ticks(181).unwrap();
    assert_eq!(w.s.units[a].healing(w.tick()), 1.);
}
#[test]
fn force_of_nature_consumes_magic_contacts() {
    let mut w = arena();
    let a = w.actor(0);
    let b = w.actor(5);
    w.trade(0, Some(4401), 0).unwrap();
    let mr = w.s.units[a].mr;
    for _ in 0..8 {
        w.settle(vec![Impact::spell(b, a, 20., DamageType::Magic)])
            .unwrap();
        w.step_ticks(sec(1) + 1).unwrap();
    }
    assert_eq!(w.s.units[a].mr, mr + 70.);
    w.step_ticks(sec(7)).unwrap();
    assert_eq!(w.s.units[a].mr, mr)
}

// Cover every row, including duplicate component IDs and direct recipes that
// consume an item in the final product's exclusion group.
#[test]
fn every_published_item_is_atomic_at_the_price_boundary_and_replays() {
    let rules = shared_rules();
    assert!(rules.items.len() >= 76);
    for (&num, def) in &rules.items {
        let seat = if def.number("jungle") > 0. { 1 } else { 0 };
        let mut direct = arena();
        let actor = direct.actor(seat as u8);
        let price = def.cost;
        direct.s.heroes[seat].gold = price - 0.01;
        let initial = direct.hash();
        assert_eq!(
            direct.trade(seat, Some(num), 0),
            Err(Reject::InsufficientGold),
            "{num}"
        );
        assert_eq!(
            initial,
            direct.hash(),
            "mutated inventory at failed purchase {num}"
        );
        direct.s.heroes[seat].gold = price;
        let home = direct.s.heroes[seat].home;
        let border = rules.lane.assumptions.shop_radius;
        direct.s.units[actor].pos = home + Point::new(border + 1., 0.);
        assert_eq!(
            direct.trade(seat, Some(num), 0),
            Err(Reject::OutOfRange),
            "{num}"
        );
        direct.s.units[actor].pos = home + Point::new(border, 0.);
        direct.trade(seat, Some(num), 0).unwrap();
        assert!(direct.s.heroes[seat].gold.abs() < 1e-7, "{num}");
        assert_eq!(direct.s.heroes[seat].items[0], num);
        let mut snap = World::restore(Route::new(3, 1), &direct.snapshot().unwrap()).unwrap();
        for w in [&mut direct, &mut snap] {
            let purchased = w.hash();
            if def.sell > 0. {
                w.trade(seat, None, 0).unwrap();
                assert_eq!(w.s.heroes[seat].items[0], 0);
                assert!((w.s.heroes[seat].gold - def.sell).abs() < 1e-7, "{num}");
                let sold = w.hash();
                assert_eq!(w.trade(seat, None, 0), Err(Reject::UnknownItem), "{num}");
                assert_eq!(w.hash(), sold, "duplicate sale {num}");
            } else {
                assert_eq!(w.trade(seat, None, 0), Err(Reject::Unavailable), "{num}");
                assert_eq!(w.hash(), purchased);
            }
            w.step_ticks(4).unwrap();
        }
        assert_eq!(direct.hash(), snap.hash(), "{num}");
        for components in [
            def.recipe.to_vec(),
            def.recipe.iter().copied().rev().collect::<Vec<_>>(),
        ] {
            let mut w = arena();
            w.s.heroes[seat].gold = price;
            // Populate slots independently. Purchasing a subset of these in
            // another order can consume one as a subcomponent before the test.
            let n = components.len();
            w.s.heroes[seat].items[..n].copy_from_slice(&components);
            for part in &components {
                w.s.heroes[seat].gold -= rules.items[part].cost;
            }
            w.refresh_stats(seat);
            w.trade(seat, Some(num), 0).unwrap();
            assert!(w.s.heroes[seat].gold.abs() < 1e-6, "{num}");
            assert_eq!(w.s.heroes[seat].items, [num, 0, 0, 0, 0, 0], "{num}");
        }
    }
}

mod migration;
