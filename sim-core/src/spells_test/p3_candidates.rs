//! Full-input reserve cases must retain all five definitions, even when a
//! particular cast cannot be executed due to a missing source parameter.
use super::*;
use crate::candidate::full_world;

pub(super) fn full(seats: &[(u8, Champion)]) -> World {
    let mut cfg = Config::combat_fixture(41);
    for &(seat, c) in seats {
        cfg.roster[seat as usize] = c;
    }
    scenario(cfg)
}

/// Identical fixtures can run before and after promotion. A registered
/// roster must always pass the ordinary pack loader, without injected kits.
pub(super) fn scenario(cfg: Config) -> World {
    if cfg.roster.iter().all(|&c| Champion::ALL.contains(&c)) {
        // Mutations in validation tests need an unshared Arc. Start with
        // the same registered pack and fingerprint used by World::new.
        let rules = Rules::from_validated(read_catalog(PACK).unwrap(), shared_rules().hash);
        let world = World::new_using(Route::new(1, 1), cfg, std::sync::Arc::new(rules)).unwrap();
        assert!(world.rules.candidates.is_empty());
        world
    } else {
        full_world(cfg).unwrap()
    }
}

pub(super) fn order(w: &mut World, seat: u8, kind: CommandKind) {
    let cmd = Command {
        route: w.route(),
        tick: w.tick(),
        seq: w.last_sequence(seat).unwrap() + 1,
        seat,
        kind,
    };
    w.submit(w.seat(seat).unwrap(), cmd).unwrap();
}

pub(super) fn cast(w: &mut World, seat: u8, slot: Slot, target: Option<EntityId>) {
    let point = target.map_or(Point::ZERO, |id| w.s.units[id].pos);
    order(
        w,
        seat,
        CommandKind::Cast {
            slot,
            point,
            target,
        },
    );
}

pub(super) fn reload(w: &World) -> World {
    World::restore_using(Route::new(3, 1), &w.snapshot().unwrap(), w.rules.clone()).unwrap()
}

#[test]
fn event_horizon_on_formation_only_stuns_the_stationary_edge_target() {
    let mut w = full(&[(0, Champion::Veigar)]);
    at_pos(&mut w, 0, -550., 0.);
    let center = at_pos(&mut w, 5, 0., 0.);
    let edge = at_pos(&mut w, 6, 350., 0.);
    let outside = at_pos(&mut w, 7, 600., 0.);
    order(&mut w, 0, CommandKind::Learn(Slot::E));
    cast(&mut w, 0, Slot::E, None);
    let start = ms(250) + ms(500);
    go(&mut w, start);
    assert_eq!(w.s.units[edge].stunned, 0);
    go(&mut w, 1);
    assert_eq!(w.s.units[edge].stunned, start + ms(1500));
    assert_eq!(w.s.units[center].stunned, 0);
    assert_eq!(w.s.units[outside].stunned, 0);
}

#[test]
fn reject_maps_that_silently_replace_the_requested_roster() {
    for map in [MapKind::Teamfight, MapKind::Barrage] {
        let mut cfg = Config::combat_rift(41);
        cfg.roster[1] = Champion::Nasus;
        cfg.map = map;
        assert!(matches!(full_world(cfg), Err(Reject::InvalidConfig)));
    }
}

// Characterize the current unpromoted slots. These observations do not
// approve either the source timing or the live E/R contracts.
#[test]
fn full_kit_field_and_form_baseline_uses_the_unmodified_program() {
    let mut w = full(&[(0, Champion::Nasus), (5, Champion::Amumu)]);
    let a = at_pos(&mut w, 0, 0., 0.);
    let b = at_pos(&mut w, 5, 400., 0.);
    let rules = &w.rules.general;
    w.grant(0, 0., 5. * rules.xp_start + 10. * rules.xp_step);
    assert_eq!(w.s.heroes[0].level, 6);
    for slot in Slot::ALL {
        order(&mut w, 0, CommandKind::Learn(slot));
    }
    let ground = w.s.units[b].pos;
    order(
        &mut w,
        0,
        CommandKind::Cast {
            slot: Slot::E,
            point: ground,
            target: None,
        },
    );
    go(&mut w, 1);
    assert_eq!(w.s.heroes[0].rank, [1; 4]);
    // Isolate the field's vision without shifting its cast origin or aim.
    let sight = w.s.units[a].sight;
    w.s.units[a].sight = 0.;
    w.rebuild_index();
    let sees = |g: &World| g.visible(Team::Blue, &g.s.units[b]);
    go(&mut w, 7);
    assert!(!sees(&w));
    go(&mut w, 1);
    assert!(sees(&w));
    // Before P3.2 this was 92: the 8-tick area delay leaked into sight.
    assert_eq!(w.s.zones[0].until, 84);
    assert_eq!(w.s.magic.areas[0].start, 16);
    let mut copy = reload(&w);
    for g in [&mut w, &mut copy] {
        let mut ticks = Vec::new();
        while g.tick() <= 168 {
            let t = g.tick();
            assert_eq!(sees(g), t < 84, "observed visibility at {t}");
            go(g, 1);
            for hit in g.trace().iter().filter(|h| h.source == a && h.target == b) {
                assert!(hit.loss > 0.);
                ticks.push(t);
            }
        }
        assert_eq!(ticks, [16, 47, 77, 107, 138, 168]);
        assert!(g.s.magic.areas.is_empty());
        g.s.units[a].sight = sight;
        g.rebuild_index();
        let hp = g.s.units[a].max_hp;
        let release = g.tick() + ms(200);
        cast(g, 0, Slot::R, None);
        go(g, ms(200) + 1);
        assert_eq!(g.s.units[a].max_hp, hp + 300.);
        assert_eq!(g.observe(0).unwrap().areas[0].until, release + ms(15000));
        assert_eq!(g.s.heroes[0].lifesteal, 0.10);
        go(g, ms(15000));
        assert_eq!(g.s.units[a].max_hp, hp);
        assert!(g.s.magic.areas.is_empty());
    }
    assert_eq!(w.hash(), copy.hash());
}

#[test]
fn rift_from_spawn_to_contact_uses_normal_seat_commands() {
    let mut cfg = Config::combat_rift(41);
    cfg.roster[3] = Champion::Nasus;
    cfg.roster[8] = Champion::Amumu;
    let mut w = scenario(cfg);
    let (a, b) = (w.actor(3), w.actor(8));
    assert_eq!(w.s.heroes[3].lifesteal, 0.10);
    for seat in [3, 8] {
        order(&mut w, seat, CommandKind::Learn(Slot::W));
        order(&mut w, seat, CommandKind::Move(Point::ZERO));
    }
    for _ in 0..sec(45) {
        go(&mut w, 1);
        if w.s.units[a].pos.distance(w.s.units[b].pos) < 250. {
            break;
        }
    }
    assert!(w.s.units[a].pos.distance(w.s.units[b].pos) < 250.);
    assert_eq!(w.config().roster, cfg.roster);
    cast(&mut w, 3, Slot::W, Some(b));
    cast(&mut w, 8, Slot::W, None);
    go(&mut w, 1);
    let mut copy = reload(&w);
    for g in [&mut w, &mut copy] {
        go(g, 8);
        assert_eq!(g.s.units[b].slow, 0.35);
        assert_eq!(g.s.units[b].cripple, 0.2625);
        assert!(g.s.heroes[8].runtime.toggle.is_some());
        assert!(g.s.heroes[3].runtime.toggle.is_none());
        for seat in 0..SEATS {
            g.observe(seat as u8).unwrap();
        }
    }
    assert_eq!(copy.hash(), w.hash());
}

#[test]
fn a_second_candidate_must_not_borrow_the_first_candidates_slots() {
    let w = full(&[(0, Champion::Malphite)]);
    assert!(w.rules.spell(Champion::Soraka, Slot::W).is_none());
    assert!(w.rules.try_passive(Champion::Soraka).is_none());
    assert_eq!(w.rules.champion_by_key("malphite").unwrap().key, "malphite");
}

#[test]
fn test_rosters_are_never_live_configurations_or_snapshots() {
    let mut w = full(&[(0, Champion::Malphite)]);
    assert!(World::new(w.route(), w.config()).is_err());
    let bytes = w.snapshot().unwrap();
    assert!(World::restore(w.route(), &bytes).is_err());
    let other = full(&[(0, Champion::Soraka)]);
    assert!(World::restore_using(w.route(), &bytes, other.rules).is_err());
    assert!(w.begin_recording().is_err());
    let fresh = full(&[(0, Champion::Malphite)]);
    let again = World::restore_using(fresh.route(), &bytes, fresh.rules).unwrap();
    assert_eq!(again.hash(), w.hash());
    let mut original = w.rules.clone();
    drop(again);
    drop(w);
    std::sync::Arc::get_mut(&mut original)
        .unwrap()
        .test_spell_mut(Champion::Malphite, Slot::W)
        .cd[0] += 1.;
    assert!(matches!(
        World::restore_using(Route::new(1, 1), &bytes, original),
        Err(Reject::WrongVersion)
    ));
}

#[test]
fn original_missing_vision_is_not_a_successful_ground_cast() {
    let mut w = full(&[(0, Champion::Veigar)]);
    let original = super::v3_scenarios::submitted(Champion::Veigar);
    // Recreate the incomplete draft without weakening the current authored kit.
    let def = std::sync::Arc::get_mut(&mut w.rules)
        .unwrap()
        .test_spell_mut(Champion::Veigar, Slot::W);
    let rule = def
        .effects
        .iter_mut()
        .find(|r| r.key == "telegraph_vision")
        .unwrap();
    let BasicEffect::Vision { radius, .. } = &mut rule.basic_effects[0] else {
        panic!()
    };
    *radius = None;
    def.index = Some(Box::new(graph::EventIndex::build(def)));
    assert_eq!(def.effects.len(), original.spells[2].effects.len());
    assert!(def.index.as_ref().unwrap().incomplete);
    order(&mut w, 0, CommandKind::Learn(Slot::W));
    go(&mut w, 1);
    let before = w.hash();
    assert_eq!(
        point(&mut w, 0, Slot::W, 230., 0.),
        Err(Reject::InvalidConfig)
    );
    assert_eq!(w.hash(), before);
    let mana = w.s.heroes[0].mana;
    cast(&mut w, 0, Slot::W, None);
    go(&mut w, 1);
    assert_eq!(w.s.heroes[0].mana, mana);
    assert!(w.s.magic.areas.is_empty() && w.s.shots.len() == 0);
    assert_eq!(w.s.heroes[0].ready[1], 0);
    assert!(
        w.observe(0)
            .unwrap()
            .events
            .iter()
            .any(|e| e.kind == EventKind::Rejected(Reject::InvalidConfig))
    );
    let old = super::v3_scenarios::scene(Champion::Veigar);
    assert!(World::restore_using(old.route(), &w.snapshot().unwrap(), old.rules).is_err());
}

#[test]
fn whole_kit_preserves_every_authored_slot_and_does_not_register_it() {
    let data: Vec<Kit> =
        serde_json::from_slice(include_bytes!("../../../content/reserve/abilities.json")).unwrap();
    for &c in &Champion::CANDIDATES {
        let w = full(&[(1, c)]);
        let authored = data.iter().find(|k| k.key == c.key()).unwrap();
        let proof = w.rules.candidate_proof(c).unwrap();
        assert_eq!(proof, crate::candidate::proof(&authored.spells));
        assert!(Champion::from_key(c.key()).is_none());
        assert!(Champion::from_id(c as u8).is_none());
        assert_eq!(w.rules.kits.len(), Champion::COUNT);
        for (index, s) in authored.spells.iter().enumerate() {
            let got = if index == 0 {
                w.rules.passive(c)
            } else {
                w.rules.spell(c, Slot::ALL[index - 1]).unwrap()
            };
            assert_eq!(
                bincode::serialize(got).unwrap(),
                bincode::serialize(s).unwrap()
            );
            assert_eq!(
                got.index.as_ref().unwrap().incomplete,
                graph::EventIndex::build(s).incomplete
            );
        }
    }
    assert_eq!(data.len(), Champion::CANDIDATES.len());
}

#[test]
fn two_kits_keep_original_stats_slots_and_cooldowns_on_either_team() {
    for (n, m) in [(1, 7), (7, 1), (4, 5), (5, 4)] {
        let mut w = full(&[(n, Champion::Nasus), (m, Champion::Amumu)]);
        let a = at_pos(&mut w, n, 0., 0.);
        let b = at_pos(&mut w, m, 270., 0.);
        assert_eq!(w.s.units[a].ms, 350.);
        assert_eq!(w.s.units[b].ms, 335.);
        for (c, counts) in [
            (Champion::Nasus, [1, 3, 2, 5, 7]),
            (Champion::Amumu, [4, 5, 2, 4, 4]),
        ] {
            let actual = if Champion::ALL.contains(&c) {
                crate::candidate::proof(&w.rules.kits[c as usize].spells)
            } else {
                w.rules.candidate_proof(c).unwrap()
            };
            assert_eq!(actual.operations, counts);
        }
        for s in [n, m] {
            order(&mut w, s, CommandKind::Learn(Slot::W));
        }
        cast(&mut w, n, Slot::W, Some(b));
        cast(&mut w, m, Slot::W, None);
        go(&mut w, 1);
        assert_eq!(w.s.heroes[n as usize].ready[1], sec(15));
        assert_eq!(w.s.heroes[m as usize].ready[1], sec(1));
        assert_eq!(w.s.heroes[n as usize].mana, 326. - 80.);
        assert!(w.s.heroes[n as usize].runtime.toggle.is_none());
        assert!(w.s.heroes[m as usize].runtime.toggle.is_some());
        let mut copy = reload(&w);
        for g in [&mut w, &mut copy] {
            go(g, 8);
            assert_eq!(g.s.units[b].slow, 0.35);
            assert!(g.s.units[b].cripple > 0.);
            go(g, 8);
            assert!(
                g.trace()
                    .iter()
                    .any(|h| h.source == b && h.target == a && h.loss > 0.)
            );
        }
        assert_eq!(w.hash(), copy.hash());
    }
}

#[test]
fn two_nasus_share_only_the_definition_not_attacks_stacks_or_lives() {
    let mut w = full(&[(0, Champion::Nasus), (1, Champion::Nasus)]);
    let a = at_pos(&mut w, 0, 0., 0.);
    let b = at_pos(&mut w, 1, 0., 600.);
    let target = at_pos(&mut w, 5, 150., 0.);
    let other = at_pos(&mut w, 6, 150., 600.);
    w.s.units[target].hp = 1.;
    for seat in [0, 1] {
        order(&mut w, seat, CommandKind::Learn(Slot::Q));
        cast(&mut w, seat, Slot::Q, None);
    }
    go(&mut w, 1);
    let cast_id = |w: &World, i: usize| w.s.heroes[i].runtime.empowered.unwrap().0.cast;
    let second = cast_id(&w, 1);
    assert_ne!(cast_id(&w, 0), second);
    order(&mut w, 0, CommandKind::Attack(target));
    order(&mut w, 1, CommandKind::Move(Point::new(-300., 600.)));
    go(&mut w, 1);
    let mut copy = reload(&w);
    for g in [&mut w, &mut copy] {
        go(g, 25);
        assert!(!g.s.units[target].alive());
        assert!(g.s.units[b].pos.x < 0.);
        assert_eq!(g.s.heroes[0].permanent_stacks, 10);
        assert_eq!(g.s.heroes[1].permanent_stacks, 0);
        assert_eq!(cast_id(g, 1), second);
        assert!(g.s.heroes[0].runtime.empowered.is_none());
        let old_life = g.s.units[a].life;
        g.settle(vec![Impact::spell(other, a, 20000., DamageType::True)])
            .unwrap();
        assert!(!g.s.units[a].alive());
        g.s.heroes[0].respawn_tick = g.tick() + 1;
        go(g, 2);
        assert_eq!(g.s.units[a].life, old_life + 1);
        assert_eq!(g.s.heroes[0].permanent_stacks, 10);
        assert_eq!(cast_id(g, 1), second);
        assert_eq!(g.s.heroes[1].permanent_stacks, 0);
    }
    assert_eq!(w.hash(), copy.hash());
}
