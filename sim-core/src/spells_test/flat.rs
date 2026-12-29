//! Flat authoring and per-cast isolation contracts. Each case uses one World.
use super::*;
use std::collections::BTreeSet;

#[test]
fn authored_rules_are_flat_and_keys_are_local() {
    let source: serde_json::Value =
        serde_json::from_str(include_str!("../../../content/abilities.json")).unwrap();
    let mut keys = BTreeSet::new();
    let mut repeated = false;
    for kit in source.as_array().unwrap() {
        for spell in kit["spells"].as_array().unwrap() {
            for key in ["program", "area", "delivery"] {
                assert!(
                    spell.get(key).is_none(),
                    "{} still uses {key}",
                    spell["name"]
                );
            }
            let mut local = BTreeSet::new();
            for effect in spell["effects"].as_array().unwrap() {
                let key = effect["key"].as_str().unwrap();
                assert!(local.insert(key));
                repeated |= !keys.insert(key);
            }
        }
    }
    assert!(repeated);
    let spells = |key: &str| {
        &source
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["key"] == key)
            .unwrap()["spells"]
    };
    for (champ, slot, event) in [
        ("ashe", 3, "OnProjectileArrival"),
        ("vi", 4, "OnArrival"),
        ("lux", 3, "OnProjectileArrival"),
        ("ezreal", 3, "OnArrival"),
        ("ahri", 4, "OnArrival"),
    ] {
        assert!(
            spells(champ)[slot]["effects"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["triggers"].as_array().unwrap().iter().any(|t| t == event)),
            "{champ}.{slot} missing {event}"
        );
    }
}

fn five(champ: Champion) -> World {
    let mut cfg = Config::fixture(27);
    cfg.roster[..5].fill(champ);
    let mut w = game_with_config(cfg);
    for i in 0..5 {
        at_pos(&mut w, i, 0., (i as f64 - 2.) * 425.);
    }
    w
}

#[test]
fn five_leonas_last_hit_belongs_only_to_its_cast_even_after_restore() {
    for winner in 0..5 {
        let mut w = five(Champion::Leona);
        let y = (winner as f64 - 2.) * 425.;
        let victim = at_pos(&mut w, 5, 620., y);
        for j in 0..5 {
            let i = (winner + 2 + j) % 5;
            aim(&mut w, i, Slot::E, 900., (i as f64 - 2.) * 425.);
        }
        go(&mut w, 10);
        let flights: BTreeSet<_> =
            w.s.magic
                .flights
                .iter()
                .map(|(_, f)| f.spell.cast)
                .collect();
        assert_eq!(flights.len(), 5);
        let mut copy = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
        for x in [&mut w, &mut copy] {
            go(x, 16);
            assert!(x.s.units[victim].root > x.tick());
            for (i, h) in x.s.heroes[..5].iter().enumerate() {
                assert_eq!(h.runtime.dash.is_some(), i == winner as usize);
            }
        }
        assert_eq!(w.hash(), copy.hash());
    }
}

#[test]
fn two_lux_fields_same_point_recast_only_ends_its_own_cast() {
    let mut w = five(Champion::Lux);
    let victim = at_pos(&mut w, 5, 500., 0.);
    for i in [1, 3] {
        aim(&mut w, i, Slot::E, 500., 0.);
    }
    go(&mut w, 28);
    assert_eq!(w.s.magic.areas.len(), 2);
    aim(&mut w, 3, Slot::E, 500., 0.);
    go(&mut w, 1);
    assert_eq!(w.s.magic.areas.len(), 1);
    assert_eq!(w.s.magic.areas[0].spell.owner, w.actor(1));
    assert_eq!(
        w.trace()
            .iter()
            .filter(|e| e.target == victim)
            .map(|e| e.source)
            .collect::<Vec<_>>(),
        vec![w.actor(3)]
    );
}

fn authored(champ: &str, slot: usize) -> serde_json::Value {
    let catalog: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../../content/abilities.json")).unwrap();
    catalog.into_iter().find(|k| k["key"] == champ).unwrap()["spells"][slot].take()
}

#[test]
fn flat_invalid_selectors_and_ambiguous_actions_fail_closed() {
    use serde_json::json;
    for case in 0..8 {
        let mut s = authored("lux", 1);
        match case {
            0 => s["effects"][0]["key"] = s["effects"][1]["key"].clone(),
            1 => s["effects"][1]["triggers"] = json!(["OnAreaEnd", "OnSpellHit"]),
            2 => s["effects"][1]["conditions"] = json!(["Unknown"]),
            3 => {
                s["effects"][1].as_object_mut().unwrap().remove("triggers");
                s["effects"][1]["triggers"] = json!([]);
            }
            4 => {
                let mut x = s["effects"].as_array().unwrap().last().unwrap().clone();
                x["key"] = json!("again");
                s["effects"].as_array_mut().unwrap().push(x);
            }
            5 => s["effects"][1]["trigger"] = json!("OnProjectileArrival"),
            6 => s["effects"][0]["conditions"] = json!(["HealthLost"]),
            _ => s["effects"][1]["conditions"] = json!(["Hero", "Hero"]),
        }
        if let Ok(value) = serde_json::from_value::<catalog::SpellDefinition>(s) {
            assert!(!value.valid("lux", 1), "invalid variant {case}");
        }
    }
}

#[test]
fn compound_event_checks_every_condition_once_per_rule() {
    use serde_json::json;
    let mut table = read_catalog(PACK).unwrap();
    let mut s = authored("lux", 1);
    let root = &mut s["effects"][1];
    root["triggers"] = json!(["OnSpellHit", "OnProjectileHit"]);
    root["conditions"] = json!(["Hero", "HealthLost"]);
    table
        .kits
        .iter_mut()
        .find(|k| k.key == "lux")
        .unwrap()
        .spells[1] = serde_json::from_value(s).unwrap();
    for absorbed in [false, true] {
        let mut w = game();
        let c: Catalog = bincode::deserialize(&bincode::serialize(&table).unwrap()).unwrap();
        crate::duels::install_test_catalog(&mut w, c);
        at_pos(&mut w, 8, 0., 0.);
        let victim = at_pos(&mut w, 0, 400., 0.);
        if absorbed {
            w.s.units[victim].overheal = 300.;
        }
        aim(&mut w, 8, Slot::Q, 1000., 0.);
        go(&mut w, 23);
        assert_eq!(w.s.units[victim].root > w.tick(), !absorbed);
        assert_eq!(
            w.rules
                .spell(Champion::Lux, Slot::Q)
                .unwrap()
                .matching(&[Trigger::OnProjectileHit, Trigger::OnSpellHit])
                .count(),
            2
        );
    }
}

// Single-skill integration fixture. The stat row and Q are real inputs, with
// no invented P/W/E/R, no playable registration and no dependency on reports/.
fn bandages() -> World {
    let mut rules = Rules::from_validated(read_catalog(PACK).unwrap(), [37; 32]);
    let mut q = super::v3_scenarios::submitted(Champion::Amumu).spells[1].clone();
    // The original permission list is now supported. Kit validation resolves
    // its names separately, while this fixture only installs the projectile.
    q.validate("amumu", 1).unwrap();
    q.index = Some(Box::new(crate::actions::EventIndex::build(&q)));
    rules.isolated[1] = Some(q);
    let index = rules
        .champions
        .iter()
        .position(|c| c.key == "amumu")
        .unwrap();
    rules.champions.swap(Champion::Amumu as usize, index);
    let mut cfg = Config::fixture(27);
    cfg.roster[..5].fill(Champion::Amumu);
    let state = state::State::fixture(cfg, &rules);
    let mut w = World::from_state(Route::new(1, 1), state, std::sync::Arc::new(rules));
    for i in 0..5 {
        w.s.heroes[i].rank[0] = 1;
        // Isolate the spell trace, but still assert the attack order on landing.
        let caster = w.actor(i as u8);
        w.s.units[caster].attacks_at = 1000;
        at_pos(&mut w, i as u8, 0., (i as f64 - 2.) * 425.);
    }
    at_pos(&mut w, 5, 600., 0.);
    w
}

fn fire_five(w: &mut World, mask: u8, reverse: bool) {
    for j in 0..5 {
        let i = if reverse { 4 - j } else { j };
        let y = (i as f64 - 2.) * 425.;
        if mask & (1 << i) != 0 {
            aim(w, i, Slot::Q, 600., 0.)
        } else {
            aim(w, i, Slot::Q, 1100., if i == 2 { 850. } else { y })
        }
    }
    go(w, 10);
    assert_eq!(w.s.magic.flights.len(), 5);
    assert_eq!(
        w.s.magic
            .flights
            .iter()
            .map(|(_, f)| f.spell.cast)
            .collect::<BTreeSet<_>>()
            .len(),
        5
    );
}

#[test]
fn amumu_q_five_casts_only_the_contact_owner_moves() {
    for winner in 0..5 {
        for reverse in [false, true] {
            let mut w = bandages();
            let hero = w.actor(winner);
            let victim = w.actor(5);
            fire_five(&mut w, 1 << winner, reverse);
            let mut restored =
                World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()).unwrap();
            let mut sources = Vec::new();
            for _ in 0..38 {
                go(&mut w, 1);
                go(&mut restored, 1);
                assert_eq!(w.trace(), restored.trace());
                for e in w.trace().iter().filter(|e| e.target == victim) {
                    sources.push(e.source);
                    assert_eq!(e.source, hero);
                    assert!(e.loss > 0.);
                    assert!(w.s.units[victim].stunned >= w.tick());
                    assert!(
                        w.dash_reveals(Team::Blue, &w.s.units[victim]),
                        "winner {winner} tick {} hit {e:?}",
                        w.tick()
                    );
                    assert!(w.s.heroes[winner as usize].runtime.dash.is_some());
                    assert_eq!(w.s.magic.flights.len(), 4);
                }
                for i in 0..5u8 {
                    if i == winner {
                        continue;
                    }
                    assert!(w.s.heroes[i as usize].runtime.dash.is_none());
                    assert_eq!(w.s.units[w.actor(i)].pos.x, 0.);
                }
            }
            assert_eq!(sources, vec![hero]);
            assert!(w.s.units[hero].pos.x > 300.);
            assert!(matches!(w.s.units[hero].order,Order::Attack(target) if target==victim));
            assert!(!w.dash_reveals(Team::Blue, &w.s.units[victim]));
            assert!(w.s.magic.flights.is_empty());
            assert_eq!(w.hash(), restored.hash());
        }
    }
}
#[test]
fn amumu_q_two_contacts_same_target_same_tick_or_all_miss() {
    for mask in [0, 0b01010] {
        let mut w = bandages();
        let victim = w.actor(5);
        fire_five(&mut w, mask, false);
        let mut contacts = vec![];
        for _ in 0..13 {
            go(&mut w, 1);
            for entry in w.trace().iter().filter(|e| e.target == victim) {
                contacts.push((w.tick(), entry.source));
            }
        }
        if mask == 0 {
            assert!(contacts.is_empty());
        } else {
            assert_eq!(contacts.len(), 2);
            assert_eq!(contacts[0].0, contacts[1].0);
            assert_eq!(
                contacts.iter().map(|p| p.1).collect::<BTreeSet<_>>(),
                BTreeSet::from([w.actor(1), w.actor(3)])
            );
        }
        for (i, h) in w.s.heroes[..5].iter().enumerate() {
            assert_eq!(h.runtime.dash.is_some(), mask & (1 << i) != 0);
        }
    }
}
#[test]
fn amumu_q_spell_block_and_recycled_lives() {
    for case in 0..3 {
        let mut w = bandages();
        let owner = w.actor(2);
        let victim = w.actor(5);
        w.s.units[victim].block_until = 40;
        fire_five(&mut w, 4, false);
        if case == 1 {
            w.s.units[owner].life += 1;
        }
        go(&mut w, 9);
        assert_eq!(w.s.units[victim].stunned, 0);
        assert_eq!(w.s.units[victim].hp, w.s.units[victim].max_hp);
        assert_eq!(w.s.heroes[2].runtime.dash.is_some(), case != 1);
        if case == 2 {
            let p = w.s.units[owner].pos;
            w.s.units[victim].life += 1;
            go(&mut w, 1);
            assert_eq!(w.s.units[owner].pos, p);
            assert!(w.s.heroes[2].runtime.dash.is_none());
            assert!(!w.dash_reveals(Team::Blue, &w.s.units[victim]));
        }
    }
}

fn veigar() -> World {
    // No placeholder projectile for R or vision radius for W. These cases
    // exercise only the attested mechanics from the reviewed data.
    let input: serde_json::Value =
        serde_json::from_str(include_str!("veigar_partial.json")).unwrap();
    let mut r = Rules::from_validated(read_catalog(PACK).unwrap(), [38; 32]);
    for (i, k) in ["P", "Q", "W_without_vision", "E"].iter().enumerate() {
        let mut def: SpellDefinition = serde_json::from_value(input[k].clone()).unwrap();
        assert!(def.valid("veigar", i), "{k}");
        def.index = Some(Box::new(crate::actions::EventIndex::build(&def)));
        r.isolated[i] = Some(def);
    }
    let id = r.champions.iter().position(|c| c.key == "veigar").unwrap();
    r.champions.swap(Champion::Veigar as usize, id);
    let mut cfg = Config::fixture(39);
    cfg.roster[0] = Champion::Veigar;
    let state = state::State::fixture(cfg, &r);
    let mut w = World::from_state(Route::new(1, 1), state, std::sync::Arc::new(r));
    w.s.heroes[0].rank = [1, 1, 1, 0];
    w.s.heroes[0].mana = 350.;
    at_pos(&mut w, 0, 0., 0.);
    w
}

#[test]
fn two_kills_grant_two_sets_of_hit_kill_and_takedown_stacks() {
    let mut w = veigar();
    for i in 5..=7 {
        let v = at_pos(&mut w, i, 300. + (i - 5) as f64 * 260., 0.);
        w.s.units[v].hp = 10.;
    }
    aim(&mut w, 0, Slot::Q, 1000., 0.);
    go(&mut w, 30);
    assert_eq!(w.s.heroes[0].kills, 2);
    assert_eq!(w.s.heroes[0].permanent_stacks, 14);
    assert_eq!(w.s.heroes[0].ap, 14.);
    assert!(w.s.units[w.actor(7)].alive());
    w.refresh_stats(0);
    assert_eq!(w.s.heroes[0].ap, 14.);
}

#[test]
fn released_at_cast_start_does_not_add_windup_twice() {
    let mut w = veigar();
    let victim = at_pos(&mut w, 5, 490., 0.);
    w.s.heroes[0].permanent_stacks = 100;
    w.refresh_stats(0);
    aim(&mut w, 0, Slot::W, 490., 0.);
    assert_eq!(w.s.heroes[0].ready[1], at(8. * 0.81));
    let a = w.actor(0);
    w.s.units[a].hp = 0.;
    w.s.heroes[0].cast = None;
    go(&mut w, 37);
    assert!(w.trace().is_empty());
    go(&mut w, 1);
    assert!(w.trace().iter().any(|e| e.target == victim && e.loss > 0.));
    go(&mut w, 1);
    assert!(w.trace().is_empty());
}

#[test]
fn ring_checks_sweep_and_consumes_contact_even_on_immunity() {
    let mut w = veigar();
    let center = at_pos(&mut w, 5, 500., 0.);
    let edge = at_pos(&mut w, 6, 850., 0.);
    let immune = at_pos(&mut w, 7, 150., 0.);
    w.s.units[immune].immune_until = 27;
    aim(&mut w, 0, Slot::E, 500., 0.);
    go(&mut w, 25);
    assert!(w.s.units[edge].stunned > w.tick());
    assert_eq!(w.s.units[center].stunned, 0);
    assert_eq!(w.s.units[immune].stunned, 0);
    assert!(w.s.heroes[5].contributors[0].is_some());
    let deadline = w.s.units[edge].stunned;
    go(&mut w, 12);
    assert_eq!(w.s.units[immune].stunned, 0);
    assert_eq!(w.s.units[edge].stunned, deadline);
    assert!(crate::spellbook::crosses_ring(
        Point::new(510., 0.),
        Point::new(-520., 0.),
        290.,
        411.
    ));
    assert!(!crate::spellbook::crosses_ring(
        Point::new(50., 0.),
        Point::new(200., 0.),
        290.,
        411.
    ));
    assert!(!crate::spellbook::crosses_ring(
        Point::new(450., 0.),
        Point::new(700., 0.),
        290.,
        411.
    ));
}

#[test]
fn capped_missing_health_and_ranked_ap_without_inventing_r_speed() {
    let input: serde_json::Value =
        serde_json::from_str(include_str!("veigar_partial.json")).unwrap();
    let amount: Formula = serde_json::from_value(input["R_damage_only"].clone()).unwrap();
    assert!(amount.valid(3));
    for (rank, base) in [(1, 240.), (2, 320.), (3, 400.)] {
        for (hp, m) in [(0., 1.), (1. / 3., 1.5), (2. / 3., 2.), (0.9, 2.)] {
            assert!(
                (amount.eval(Inputs {
                    rank,
                    ap: 100.,
                    missing_fraction: hp,
                    ..Default::default()
                }) - base * m)
                    .abs()
                    < 1e-8
            );
        }
    }
}

#[test]
fn movement_permission_does_not_advance_release_or_enable_attacks() {
    for allowed in [false, true] {
        let mut c = read_catalog(PACK).unwrap();
        let q = &mut c.kits.iter_mut().find(|k| k.key == "lux").unwrap().spells[1];
        q.can_move_during_cast = allowed;
        let mut w = game();
        crate::duels::install_test_catalog(&mut w, c);
        let owner = at_pos(&mut w, 8, 0., 0.);
        aim(&mut w, 8, Slot::Q, 900., 0.);
        let command = |kind| state::Ticket {
            seat: 8,
            tick: 0,
            seq: 2,
            kind,
            epoch: w.s.epoch[8],
        };
        let walk = command(CommandKind::Move(Point::new(0., 500.)));
        let attack = command(CommandKind::Attack(w.actor(0)));
        assert_eq!(w.observe(8).unwrap().me.actions.locomotion, allowed);
        assert_eq!(w.apply(walk).is_ok(), allowed);
        assert!(w.apply(attack).is_err());
        go(&mut w, 8);
        assert_eq!(w.s.units[owner].pos.y > 0., allowed);
        assert!(w.s.magic.flights.is_empty());
        go(&mut w, 1);
        assert_eq!(w.s.magic.flights.len(), 1);
    }
}
#[test]
fn fixed_travel_lands_on_a_deadline_and_rejects_double_timing() {
    let mut times = Vec::new();
    for distance in [240., 920.] {
        let mut c = read_catalog(PACK).unwrap();
        let e = &mut c.kits.iter_mut().find(|k| k.key == "lux").unwrap().spells[3];
        e.projectile_mut().unwrap().travel_ms = Some(500);
        assert!(!e.valid("lux", 3));
        e.projectile_mut().unwrap().speed = None;
        let mut w = game();
        crate::duels::install_test_catalog(&mut w, c);
        at_pos(&mut w, 8, 0., 0.);
        aim(&mut w, 8, Slot::E, distance, 0.);
        go(&mut w, 24);
        assert!(w.s.magic.areas.is_empty());
        go(&mut w, 1);
        let zone = &w.s.magic.areas[0];
        assert_eq!(zone.point, Point::new(distance, 0.));
        times.push(zone.start);
    }
    assert_eq!(times, [24, 24]);
}
#[test]
fn multiple_casts_same_owner_do_not_share_missiles() {
    let mut w = bandages();
    let owner = w.actor(2);
    aim(&mut w, 2, Slot::Q, 600., 0.);
    go(&mut w, 100);
    let id = w.s.cast_id;
    let mut history = Vec::new();
    // Move the first target off the new line: a valid body block would
    // otherwise consume this single-contact shot at its origin.
    at_pos(&mut w, 5, 600., 1100.);
    w.s.units[owner].order = Order::Idle;
    let v = at_pos(&mut w, 6, -300., 0.);
    aim(&mut w, 2, Slot::Q, -300., 0.);
    assert!(w.s.cast_id > id);
    for _ in 0..30 {
        go(&mut w, 1);
        if let Some(d) = &w.s.heroes[2].runtime.dash {
            assert!(d.source.cast > id);
        }
        history.extend(
            w.trace()
                .iter()
                .filter(|e| e.source == owner && e.target == v)
                .map(|e| e.event_id),
        );
    }
    assert_eq!(history.len(), 1);
}

#[test]
fn snapshot_rejects_cross_owner_flight_and_invalid_life() {
    let mut w = five(Champion::Leona);
    aim(&mut w, 0, Slot::E, 900., -850.);
    go(&mut w, 10);
    let other = w.actor(1);
    let owner = w.actor(0);
    assert!(w.valid());
    w.s.magic.flights.iter_mut().next().unwrap().1.spell.owner = other;
    assert!(!w.valid());
    let flight = w.s.magic.flights.iter_mut().next().unwrap().1;
    flight.spell.owner = owner;
    flight.spell.owner_life = 0;
    assert!(matches!(
        World::restore(w.route(), &w.snapshot().unwrap()),
        Err(Reject::InvalidSnapshot)
    ));
}
#[test]
fn same_point_same_caster_recast_keeps_older_area_and_vision() {
    let mut w = game();
    let a = at_pos(&mut w, 8, 0., 0.);
    aim(&mut w, 8, Slot::E, 380., 0.);
    go(&mut w, 24);
    let original = w.s.magic.areas[0].spell.cast;
    let mut second = w.s.magic.areas[0];
    w.s.cast_id += 1;
    second.spell.cast = w.s.cast_id;
    w.s.magic.areas.push(second);
    let mut other =
        w.s.zones
            .iter()
            .find(|z| z.area_cast == Some(original))
            .unwrap()
            .clone();
    other.area_cast = Some(w.s.cast_id);
    w.s.zones.push(other);
    aim(&mut w, 8, Slot::E, 380., 0.);
    go(&mut w, 1);
    assert_eq!(w.s.magic.areas.len(), 1);
    assert_eq!(w.s.magic.areas[0].spell.cast, original);
    assert_eq!(
        w.s.zones
            .iter()
            .filter(|z| z.owner == a)
            .map(|z| z.area_cast)
            .collect::<Vec<_>>(),
        vec![Some(original)]
    );
}
#[test]
fn ring_lock_persists_through_snapshot_and_another_cast() {
    let mut w = veigar();
    let id = at_pos(&mut w, 5, 850., 0.);
    aim(&mut w, 0, Slot::E, 500., 0.);
    go(&mut w, 25);
    let mut restored =
        World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()).unwrap();
    for x in [&mut w, &mut restored] {
        let deadline = x.s.units[id].stunned;
        x.s.heroes[0].ready[2] = 0;
        aim(x, 0, Slot::E, 500., 0.);
        go(x, 70);
        assert_eq!(x.s.heroes[0].permanent_stacks, 1);
        assert!(x.s.units[id].stunned <= deadline);
    }
    assert_eq!(w.hash(), restored.hash());
}

#[test]
fn bandage_charge_recovery_and_static_recast_use_different_clocks() {
    let mut w = bandages();
    let pos = Point::new(0., 800.);
    let cast = |w: &mut World| w.cast(2, Slot::Q, pos, None);
    cast(&mut w).unwrap();
    assert_eq!(w.s.heroes[2].ready[0], sec(3));
    go(&mut w, sec(3));
    cast(&mut w).unwrap();
    assert_eq!(w.s.heroes[2].ready[0], sec(16));
    go(&mut w, sec(3));
    let before = w.s.heroes[2].mana;
    assert_eq!(cast(&mut w), Err(Reject::Cooldown));
    assert_eq!(before, w.s.heroes[2].mana);
    let remaining = sec(16) - w.tick();
    go(&mut w, remaining);
    cast(&mut w).unwrap();
    assert_eq!(w.s.heroes[2].ready[0], sec(32));
}

#[test]
fn blocked_and_unblocked_tags_refund_once_only() {
    let mut c = read_catalog(PACK).unwrap();
    let mut input = authored("ezreal", 1);
    let effect = input["effects"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|e| e["key"] == "refund")
        .unwrap();
    effect.as_object_mut().unwrap().remove("trigger");
    effect["triggers"] = serde_json::json!(["OnSpellHit", "OnHit"]);
    effect["conditions"] = serde_json::json!(["Hero", "HealthLost"]);
    let amount = effect["basic_effects"][0]["CooldownRefund"]["flat_ms"]
        .as_u64()
        .unwrap() as u32;
    c.kits
        .iter_mut()
        .find(|k| k.key == "ezreal")
        .unwrap()
        .spells[1] = serde_json::from_value(input).unwrap();
    let mut w = game();
    crate::duels::install_test_catalog(&mut w, c);
    at_pos(&mut w, 5, 0., 0.);
    at_pos(&mut w, 0, 350., 0.);
    w.s.heroes[5].ready[1] = 300;
    aim(&mut w, 5, Slot::Q, 950., 0.);
    go(&mut w, 30);
    assert_eq!(w.s.heroes[5].ready[1], 300 - ms(amount));
}
