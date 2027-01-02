//! Exercise the submitted definition from the current live or reserve pack.
use super::*;

pub(super) fn submitted(champ: Champion) -> Kit {
    if Champion::ALL.contains(&champ) {
        return read_catalog(PACK)
            .unwrap()
            .kits
            .into_iter()
            .find(|k| k.key == champ.key())
            .unwrap();
    }
    let kits: Vec<Kit> =
        bincode::deserialize(include_bytes!(concat!(env!("OUT_DIR"), "/reserve.ldb"))).unwrap();
    kits.into_iter().find(|k| k.key == champ.key()).unwrap()
}

// Legacy per-mechanic fixtures only. Use candidate::full_world for unfiltered
// admission, interaction and completeness tests.
pub(super) fn scene(champ: Champion) -> World {
    let mut rules = Rules::from_validated(read_catalog(PACK).unwrap(), [45; 32]);
    if !Champion::ALL.contains(&champ) {
        let mut k = submitted(champ);
        for def in &mut k.spells {
            // Run only the sourced portion in these isolated cases. In particular a
            // missing vision radius or displacement parameter is not filled by guessing.
            for rule in &mut def.effects {
                rule.basic_effects.retain(|op| match op {
                    BasicEffect::Vision { radius: None, .. } => {
                        rule.target != definitions::Recipient::Ground
                    }
                    BasicEffect::Displace(d) => d.speed.is_some(),
                    _ => true,
                });
            }
            def.effects.retain(|d| !d.basic_effects.is_empty());
        }
        k.index_spells().unwrap();
        rules.install_partial(champ, k.spells.map(Some));
    }
    let mut cfg = Config::combat_fixture(41);
    cfg.roster[0] = champ;
    let state = state::State::fixture(cfg, &rules);
    let mut w = World::from_state(Route::new(1, 1), state, std::sync::Arc::new(rules));
    w.s.heroes[0].rank = [1; 4];
    w.s.heroes[0].level = 6;
    w.s.heroes[0].skill_points = 0;
    w.refresh_stats(0);
    let h = &mut w.s.heroes[0];
    h.mana = h.max_mana;
    let u = &mut w.s.units[h.id];
    u.hp = u.max_hp;
    at_pos(&mut w, 0, 0., 0.);
    w
}

#[test]
fn ring_catches_an_entire_step_through_both_edges() {
    let mut w = scene(Champion::Veigar);
    let v = at_pos(&mut w, 5, -850., 0.);
    aim(&mut w, 0, Slot::E, 0., 0.);
    go(&mut w, 33);
    let u = &mut w.s.units[v];
    u.previous = u.pos;
    u.pos = Point::new(850., 0.);
    w.rebuild_index();
    let mut hits = Vec::new();
    w.spell_areas(&mut hits);
    assert_eq!(hits.len(), 1);
    w.settle(hits).unwrap();
    assert!(w.s.units[v].stunned > w.tick());
}

#[test]
fn silence_is_scoped_to_area_while_root_uses_only_final_members() {
    let mut w = scene(Champion::Soraka);
    let remain = at_pos(&mut w, 5, 500., 0.);
    let leave = at_pos(&mut w, 6, 560., 100.);
    aim(&mut w, 0, Slot::E, 500., 0.);
    go(&mut w, 13);
    let expiry = w.s.magic.areas[0].until;
    for id in [remain, leave] {
        assert!(w.s.units[id].silence >= w.tick());
        assert_eq!(w.s.units[id].root, 0);
    }
    at_pos(&mut w, 6, 1200., 0.);
    go(&mut w, 1);
    assert!(w.s.units[leave].silence <= w.tick());
    let wait = expiry - w.tick();
    go(&mut w, wait + 1);
    assert_eq!(w.s.units[leave].root, 0);
    assert!(w.s.units[remain].root > w.tick());
    assert!(w.s.units[remain].silence <= w.tick());
    assert!(w.s.magic.areas.is_empty());
    assert_eq!(w.trace().iter().filter(|e| e.target == remain).count(), 1);
}

#[test]
fn zone_first_hit_then_five_pulses_final_once_and_lingering_shred() {
    let mut w = scene(Champion::Nasus);
    let id = at_pos(&mut w, 5, 400., 0.);
    w.s.units[id].mr = 0.;
    aim(&mut w, 0, Slot::E, 400., 0.);
    let mut hits = Vec::new();
    for _ in 0..180 {
        let tick = w.tick();
        go(&mut w, 1);
        for hit in w.trace().iter().filter(|h| h.target == id) {
            let expected = if hits.is_empty() {
                Trigger::OnAreaStart
            } else {
                Trigger::OnAreaPulse
            };
            assert_eq!(
                w.dispatch
                    .delivered
                    .iter()
                    .filter(|m| m.trigger == expected)
                    .count(),
                1,
                "wrong damage event on tick {tick}"
            );
            hits.push((tick, hit.loss));
        }
    }
    assert_eq!(hits.len(), 6);
    assert_eq!(hits[0].1, 50.);
    let def = w.rules.spell(Champion::Nasus, Slot::E).unwrap();
    assert!(def.effects.iter().all(|d| !d.listens(Trigger::OnAreaEnd)));
    for j in 1..=5 {
        assert_eq!(hits[j as usize], (hits[0].0 + ms(j * 1000), 10.));
    }
    assert!(w.s.magic.areas.is_empty());
    assert_eq!(w.s.units[id].shred, 0.3);
    go(&mut w, ms(1000));
    assert!(w.s.units[id].shred_until <= w.tick());
}

#[test]
fn barrier_break_is_before_its_own_hit_and_independent_of_silence() {
    let mut w = scene(Champion::Blitzcrank);
    let id = at_pos(&mut w, 5, 280., 0.);
    let outside = at_pos(&mut w, 6, 1100., 0.);
    for victim in [id, outside] {
        w.s.units[victim].mr = 0.;
        w.s.effects.apply(
            victim,
            &mut w.s.units[victim],
            victim,
            0,
            Status::Shield,
            80,
            350.,
        );
    }
    aim(&mut w, 0, Slot::R, 0., 0.);
    go(&mut w, ms(250) + 1);
    let hit = w.trace().iter().find(|h| h.target == id).unwrap();
    assert_eq!((hit.absorbed, hit.loss), (0., 275.));
    assert_eq!(w.s.units[id].shield, 0.);
    assert_eq!(w.s.units[outside].shield, 350.);
    assert!(w.s.units[id].silence > w.tick());
}

#[test]
fn passive_incoming_magic_uses_raw_and_does_not_recurse() {
    let mut w = scene(Champion::Amumu);
    let owner = w.actor(0);
    let ally = w.actor(1);
    let id = at_pos(&mut w, 5, 120., 0.);
    w.s.units[id].mr = 100.;
    basic(&mut w, owner, id);
    let start = w.trace().len();
    w.settle(vec![Impact::spell(ally, id, 100., DamageType::Magic)])
        .unwrap();
    let hits = &w.trace()[start..];
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].loss, 50.);
    assert_eq!(hits[1].loss, 10.);
    assert_eq!(hits[1].credited, Some(owner));
    assert_eq!(hits[1].context.unwrap().damage_type, DamageType::True);
    assert_eq!(hits[1].parent_event_id, Some(hits[0].event_id));
    go(&mut w, sec(3) + 1);
    w.settle(vec![Impact::spell(ally, id, 100., DamageType::Magic)])
        .unwrap();
    assert_eq!(w.trace().len(), 1);
}

#[test]
fn mana_cost_reads_precast_stack_and_failed_payment_does_not_advance_it() {
    let mut w = scene(Champion::Kassadin);
    let h = &mut w.s.heroes[0];
    let cost = h.mana;
    aim(&mut w, 0, Slot::R, 280., 0.);
    assert_eq!(w.s.heroes[0].mana, cost - 40.);
    go(&mut w, sec(5) + 1);
    let before = w.s.units[w.actor(0)].pos;
    w.s.heroes[0].mana = 79.;
    assert_eq!(point(&mut w, 0, Slot::R, 390., 0.), Err(Reject::NoResource));
    assert_eq!(before, w.s.units[w.actor(0)].pos);
    w.s.heroes[0].mana = 100.;
    aim(&mut w, 0, Slot::R, 390., 0.);
    assert_eq!(w.s.heroes[0].mana, 20.);
    go(&mut w, sec(16));
    w.s.heroes[0].mana = 100.;
    aim(&mut w, 0, Slot::R, 100., 0.);
    assert_eq!(w.s.heroes[0].mana, 60.);
}

#[test]
fn gragas_waits_for_impact_and_fermentation_then_only_detonates_once() {
    let mut w = scene(Champion::Gragas);
    let id = at_pos(&mut w, 5, 550., 0.);
    w.s.units[id].mr = 0.;
    aim(&mut w, 0, Slot::Q, 550., 0.);
    go(&mut w, 10);
    assert_eq!(point(&mut w, 0, Slot::Q, 550., 0.), Err(Reject::Cooldown));
    go(&mut w, 20);
    let start = w.s.magic.areas[0].start;
    let wait = start + ms(2000) - w.tick();
    go(&mut w, wait);
    aim(&mut w, 0, Slot::Q, 550., 0.);
    assert_eq!(point(&mut w, 0, Slot::Q, 550., 0.), Err(Reject::Cooldown));
    go(&mut w, 1);
    assert_eq!(w.trace().iter().filter(|e| e.target == id).count(), 1);
    assert_eq!(
        w.trace().iter().find(|e| e.target == id).unwrap().loss,
        120.
    );
    assert!((w.s.units[id].slow - 0.6).abs() < 1e-8);
    assert!(w.s.magic.areas.is_empty());
}

#[test]
fn attack_speed_buff_expires_and_uses_cast_rank() {
    let mut w = scene(Champion::Tristana);
    let owner = w.actor(0);
    let before = w.s.units[owner].attack_speed;
    aim(&mut w, 0, Slot::Q, 0., 0.);
    go(&mut w, 1);
    let buffed = w.s.units[owner].attack_speed;
    assert!(buffed > before);
    w.s.heroes[0].rank[0] = 2;
    w.refresh_stats(0);
    assert_eq!(w.s.units[owner].attack_speed, buffed);
    go(&mut w, sec(7));
    assert_eq!(w.s.units[owner].attack_speed, before);
}

#[test]
fn armor_counts_for_area_damage_with_magic_resist_applied_only_once() {
    let mut w = scene(Champion::Malphite);
    let id = at_pos(&mut w, 5, 230., 0.);
    w.s.units[id].mr = 100.;
    let owner = w.actor(0);
    // The ready shield is applied at tick 0. This cast takes its offensive
    // snapshot on release, after the owner's armor bonus has changed.
    let start = w.s.units[owner].armor;
    aim(&mut w, 0, Slot::E, 0., 0.);
    let release = w.s.heroes[0].cast.unwrap().finish;
    go(&mut w, release);
    let armor = w.s.units[owner].armor;
    assert!((armor / start - 1.30 / 1.10).abs() < 1e-8);
    let expected = (60. + 0.4 * armor) / 2.;
    go(&mut w, 1);
    let hit = w.trace().iter().find(|h| h.target == id).unwrap();
    assert_eq!(w.s.units[id].mr, 100.);
    assert_eq!(w.s.units[id].cripple, 0.3);
    assert!(
        (hit.loss - expected).abs() < 1e-8,
        "{hit:?} expected {expected}"
    );
}

#[test]
fn health_cost_is_checked_before_payment_and_heals_are_capped() {
    let mut w = scene(Champion::Soraka);
    let id = w.actor(0);
    let ally = at_pos(&mut w, 1, 260., 0.);
    let far = at_pos(&mut w, 2, 1800., 0.);
    w.s.units[ally].hp = 150.;
    w.s.units[far].hp = 40.;
    let cap = w.s.units[id].max_hp;
    w.s.units[id].hp = cap * 0.04;
    let cast = |w: &mut World| w.cast(0, Slot::W, w.s.units[ally].pos, Some(ally));
    let mana = w.s.heroes[0].mana;
    assert_eq!(cast(&mut w), Err(Reject::NoResource));
    assert_eq!(w.s.heroes[0].mana, mana);
    assert_eq!(w.s.heroes[0].ready[1], 0);
    w.s.units[id].hp = cap * 0.06;
    cast(&mut w).unwrap();
    assert_eq!(w.s.units[id].hp, 1.);
    assert_eq!(w.s.units[ally].hp, 240.);
    assert_eq!(w.s.heroes[0].mana, mana - 40.);
    go(&mut w, 10);
    w.s.units[far].untargetable = w.tick() + 100;
    aim(&mut w, 0, Slot::R, 0., 0.);
    assert!((w.s.units[far].hp - 265.).abs() < 1e-8);
    assert!(w.s.units[id].hp > 1.);
}

#[test]
fn on_cast_self_heal_and_cooldown_cannot_double_fire() {
    let mut w = scene(Champion::Gragas);
    let id = w.actor(0);
    let max = w.s.units[id].max_hp;
    w.s.units[id].hp = 200.;
    aim(&mut w, 0, Slot::Q, 740., 0.);
    let restored = w.s.units[id].hp;
    assert!((restored - (200. + max * 0.055)).abs() < 1e-8);
    go(&mut w, 34);
    let before = w.s.units[id].hp;
    aim(&mut w, 0, Slot::Q, 740., 0.);
    assert_eq!(w.s.units[id].hp, before);
}

#[test]
fn threshold_barrier_absorbs_only_damage_below_threshold() {
    let mut w = scene(Champion::Blitzcrank);
    let v = w.actor(0);
    let a = w.actor(7);
    let cap = w.s.units[v].max_hp;
    let shield = w.s.heroes[0].max_mana * 0.35;
    w.s.units[v].hp = cap * 0.3 + 70.;
    w.settle(vec![Impact::spell(a, v, 110., DamageType::True)])
        .unwrap();
    let first = w.trace()[0];
    assert!((first.loss - 70.).abs() < 1e-8);
    assert!((first.absorbed - 40.).abs() < 1e-8);
    assert!((w.s.units[v].shield - (shield - 40.)).abs() < 1e-8);
    let start = w.s.heroes[0].passive_until;
    assert_eq!(start, sec(90));
    w.settle(vec![Impact::spell(a, v, shield, DamageType::True)])
        .unwrap();
    assert_eq!(w.s.units[v].shield, 0.);
    assert_eq!(w.s.heroes[0].passive_until, start);
}

#[test]
fn physical_reduction_and_incoming_basic_refund_have_independent_eligibility() {
    let mut w = scene(Champion::Amumu);
    let (owner, attacker) = (w.actor(0), w.actor(5));
    w.s.units[owner].armor = 0.;
    w.s.heroes[0].ready[2] = 100;
    w.settle(vec![Impact::spell(
        attacker,
        owner,
        4.,
        DamageType::Physical,
    )])
    .unwrap();
    assert_eq!(w.trace()[0].loss, 2.);
    assert_eq!(w.s.heroes[0].ready[2], 100);
    w.settle(vec![Impact::basic(attacker, owner, 30.)]).unwrap();
    assert_eq!(w.trace()[1].loss, 25.);
    assert_eq!(w.s.heroes[0].ready[2], 100 - ms(750));
    w.s.units[owner].mr = 0.;
    w.settle(vec![Impact::spell(attacker, owner, 4., DamageType::Magic)])
        .unwrap();
    assert_eq!(w.trace()[2].loss, 4.);
}

#[test]
fn c05_shield_only_damage_does_not_restart_passive_or_replace_a_partial_shield() {
    let mut w = scene(Champion::Malphite);
    let id = w.actor(0);
    let enemy = w.actor(5);
    go(&mut w, 1);
    let shield = w.s.units[id].shield;
    let deadline = w.s.heroes[0].passive_until;
    assert!(shield > 10.);
    w.settle(vec![Impact::spell(enemy, id, 10., DamageType::True)])
        .unwrap();
    go(&mut w, 2);
    assert_eq!(w.s.heroes[0].passive_until, deadline);
    assert_eq!(w.s.units[id].shield, shield - 10.);
    w.settle(vec![Impact::spell(enemy, id, shield, DamageType::True)])
        .unwrap();
    assert!(w.s.heroes[0].passive_until > w.tick());
    w.s.units[id].hp = 0.;
    w.s.heroes[0].passive_until = w.tick();
    w.ready_shields();
    assert_eq!(w.s.units[id].shield, 0.);
}

#[test]
fn personal_shield_not_ally_shield_controls_armor() {
    let mut w = scene(Champion::Malphite);
    let id = w.actor(0);
    let base = w.rules.champions[Champion::Malphite as usize].armor
        + w.rules.champions[Champion::Malphite as usize].armor_up * w.rules.general.growth(6);
    let cap = w.s.units[id].max_hp;
    go(&mut w, 1);
    assert!((w.s.units[id].armor - base * 1.30).abs() < 1e-8);
    assert!((w.s.units[id].shield - cap * 0.1).abs() < 1e-8);
    let enemy = w.actor(5);
    let friend = w.actor(1);
    w.settle(vec![Impact::spell(
        enemy,
        id,
        cap * 0.1 + 5.,
        DamageType::True,
    )])
    .unwrap();
    let t = w.tick();
    w.s.effects.apply(
        id,
        &mut w.s.units[id],
        friend,
        t,
        Status::Shield,
        t + sec(20),
        25.,
    );
    w.refresh_stats(0);
    assert!((w.s.units[id].armor - base * 1.10).abs() < 1e-8);
    let wait = w.s.heroes[0].passive_until - w.tick();
    go(&mut w, wait + 1);
    assert!((w.s.units[id].armor - base * 1.30).abs() < 1e-8);
    assert!((w.s.units[id].shield - cap * 0.1 - 25.).abs() < 1e-8);
}

#[test]
fn level_scaled_passives_use_hero_level_not_skill_rank() {
    for champion in [Champion::Nasus, Champion::Tristana] {
        let mut w = scene(champion);
        let owner = w.actor(0);
        let base = w.rules.champions[champion as usize].range;
        for (level, life, range) in [
            (1, 0.10, 0.),
            (7, 0.15, 52.94),
            (13, 0.20, 105.88),
            (18, 0.20, 150.),
        ] {
            w.s.heroes[0].level = level;
            w.refresh_stats(0);
            if champion == Champion::Nasus {
                assert_eq!(w.s.heroes[0].lifesteal, life)
            } else {
                assert_eq!(w.s.units[owner].range, base + range)
            }
        }
    }
}

#[test]
fn missing_flight_speed_fails_before_spending() {
    let mut w = scene(Champion::Veigar);
    let def = std::sync::Arc::get_mut(&mut w.rules)
        .unwrap()
        .test_spell_mut(Champion::Veigar, Slot::R);
    def.projectile_mut().unwrap().speed = None;
    def.index = Some(Box::new(graph::EventIndex::build(def)));
    let target = at_pos(&mut w, 5, 280., 0.);
    let before = w.hash();
    assert_eq!(
        w.cast(0, Slot::R, w.s.units[target].pos, Some(target)),
        Err(Reject::InvalidConfig)
    );
    assert_eq!(w.hash(), before);
}

#[test]
fn move_towards_low_ally_only_and_cancel_when_direction_reverses() {
    let mut w = scene(Champion::Soraka);
    let ally = at_pos(&mut w, 1, 800., 0.);
    w.s.units[ally].hp = 40.;
    let id = w.actor(0);
    w.s.units[id].order = Order::Move(Point::new(1000., 0.));
    go(&mut w, 1);
    let toward = w.s.units[id].pos.x;
    w.s.units[id].order = Order::Move(Point::new(-1000., 0.));
    go(&mut w, 1);
    let away = toward - w.s.units[id].pos.x;
    assert!(toward > away);
    w.s.units[ally].hp = w.s.units[ally].max_hp;
    let pos = w.s.units[id].pos.x;
    w.s.units[id].order = Order::Move(Point::new(1000., 0.));
    go(&mut w, 1);
    assert!((w.s.units[id].pos.x - pos - away).abs() < 1e-8);
}

#[test]
fn authored_follow_areas_use_their_own_first_pulse_and_ranked_damage() {
    for (champ, index) in [(Champion::Amumu, 2), (Champion::Nasus, 4)] {
        let mut w = scene(champ);
        let slot = Slot::ALL[index - 1];
        let target = at_pos(&mut w, 5, 100., 0.);
        w.s.heroes[0].ap = 100.;
        w.s.units[target].mr = 0.;
        w.s.units[target].max_hp = 2000.;
        w.s.units[target].hp = 2000.;
        let first = if index == 2 { 0 } else { ms(200) + ms(500) };
        aim(&mut w, 0, slot, 0., 0.);
        for t in 0..=first {
            go(&mut w, 1);
            let log: Vec<_> = w
                .trace()
                .iter()
                .filter(|e| e.target == target)
                .map(|e| e.loss)
                .collect();
            if t < first {
                assert!(log.is_empty(), "early hit at {t}");
            } else {
                assert_eq!(log, if index == 2 { vec![20.] } else { vec![40.] });
            }
        }
        let a = w.rules.spell(champ, slot).unwrap();
        let d = a
            .effects
            .iter()
            .find(|e| e.key == "despair_damage" || e.key == "aura_damage")
            .unwrap();
        let per_pulse = d.damage(Inputs {
            rank: 1,
            max_hp: 2000.,
            ap: 100.,
            ..Default::default()
        });
        assert!((per_pulse - if index == 2 { 20. } else { 40. }).abs() < 1e-8);
    }
}

#[test]
fn inconsistent_initialization_cannot_advance_half_a_tick() {
    let mut w = scene(Champion::Gragas);
    aim(&mut w, 0, Slot::W, 0., 0.);
    let mut r = w.clone();
    r.s.heroes[0].runtime.phase.as_mut().unwrap().inv.producer = Some(127);
    assert!(matches!(
        World::restore_using(r.route(), &r.snapshot().unwrap(), r.rules.clone()),
        Err(Reject::InvalidSnapshot)
    ));
}

#[test]
fn self_buff_first_hit_uses_correct_bound_damage() {
    let mut w = scene(Champion::Malphite);
    let a = w.actor(0);
    let id = at_pos(&mut w, 5, 150., 0.);
    go(&mut w, 1);
    let armor = w.s.units[a].armor;
    aim(&mut w, 0, Slot::W, 0., 0.);
    let mut hit = Impact::basic(a, id, 10.);
    let mut additional = Vec::new();
    w.enhanced_basic(&mut hit, &mut additional);
    assert!((hit.damage - (10. + 30. + 0.15 * armor)).abs() < 1e-8);
    assert!(w.s.heroes[0].runtime.empowered.is_none());
}

#[test]
fn empowered_last_hit_awards_once_and_survives_stat_refresh() {
    let mut w = scene(Champion::Nasus);
    let owner = w.actor(0);
    let mut creep = state::Unit::blank(Kind::Melee, Team::Red, Point::new(160., 0.), 900);
    creep.hp = 20.;
    creep.max_hp = 450.;
    let a = w.s.units.insert(creep.clone());
    creep.kind = Kind::Siege;
    creep.serial = 901;
    let b = w.s.units.insert(creep);
    for (id, expected) in [(a, 4), (b, 14)] {
        w.s.heroes[0].ready[0] = w.tick();
        aim(&mut w, 0, Slot::Q, 0., 0.);
        let mut hit = Impact::basic(owner, id, 10.);
        let mut more = vec![];
        w.enhanced_basic(&mut hit, &mut more);
        assert_eq!(hit.damage, 40. + f64::from(w.s.heroes[0].permanent_stacks));
        more.push(hit);
        w.settle(more).unwrap();
        w.refresh_stats(0);
        assert_eq!(w.s.heroes[0].permanent_stacks, expected);
    }
}

#[test]
fn magic_only_shield_does_not_grant_control_immunity() {
    let mut w = scene(Champion::Kassadin);
    let owner = w.actor(0);
    let foe = at_pos(&mut w, 6, 400., 0.);
    w.s.units[owner].mr = 0.;
    targeted(&mut w, 0, Slot::Q, foe);
    let mut hit = Impact::spell(foe, owner, 100., DamageType::Magic);
    hit.stun = 20;
    w.settle(vec![hit]).unwrap();
    let e = w.trace()[0];
    assert_eq!(e.absorbed, 80.);
    assert_eq!(e.loss, 10.);
    assert!(!e.cc_blocked);
    assert_eq!(w.s.units[owner].stunned, 20);
}

#[test]
fn targeted_projectile_uses_target_life_and_raw_speed_before_caps() {
    for stale in [false, true] {
        let mut w = scene(Champion::Malphite);
        let owner = w.actor(0);
        let v = at_pos(&mut w, 5, 500., 0.);
        w.s.units[v].ms = 500.;
        w.s.units[v].mr = 0.;
        let base = w.s.units[owner].moving_speed(0);
        let hp = w.s.units[v].hp;
        targeted(&mut w, 0, Slot::Q, v);
        go(&mut w, 10);
        if stale {
            w.s.units[v].life += 1
        }
        go(&mut w, 17);
        if stale {
            assert_eq!(w.s.units[v].hp, hp);
            assert_eq!(w.s.units[owner].moving_speed(w.tick()), base);
        } else {
            assert_eq!(w.s.units[v].hp, hp - 70.);
            assert_eq!(w.s.units[v].slow, 0.2);
            // Target raw speed goes 500 -> 400, despite the soft cap.
            let raw = base + 100.;
            assert_eq!(w.s.units[owner].moving_speed(w.tick()), raw * 0.8 + 83.);
        }
    }
}

#[test]
fn targeted_flight_must_not_lock_recycled_target_during_windup() {
    let mut w = scene(Champion::Kassadin);
    let v = at_pos(&mut w, 5, 400., 0.);
    let hp = w.s.units[v].hp;
    targeted(&mut w, 0, Slot::Q, v);
    w.s.units[v].life += 1;
    go(&mut w, 30);
    assert_eq!(w.s.units[v].hp, hp);
    assert!(w.s.magic.flights.is_empty());
}

#[test]
fn aura_mark_from_ultimate_does_not_boost_the_applying_hit() {
    let mut w = scene(Champion::Amumu);
    let v = at_pos(&mut w, 5, 260., 0.);
    w.s.units[v].mr = 0.;
    aim(&mut w, 0, Slot::R, 0., 0.);
    go(&mut w, ms(250) + 1);
    assert_eq!(w.trace().len(), 1);
    assert_eq!(w.trace()[0].loss, 200.);
    assert!(w.s.units[v].stunned > w.tick());
    w.settle(vec![Impact::spell(w.actor(1), v, 100., DamageType::Magic)])
        .unwrap();
    assert_eq!(w.trace().len(), 3);
    assert_eq!(w.trace()[2].loss, 10.);
}

#[test]
fn leap_emits_one_area_only_on_successful_arrival() {
    for champ in [Champion::Malphite, Champion::Tristana] {
        let mut w = scene(champ);
        let (slot, damage) = if champ == Champion::Malphite {
            (Slot::R, 200.)
        } else {
            (Slot::W, 70.)
        };
        let v = at_pos(&mut w, 5, 720., 0.);
        let owner = w.actor(0);
        w.s.units[v].mr = 0.;
        aim(&mut w, 0, slot, 620., 0.);
        let mut count = 0;
        for _ in 0..40 {
            go(&mut w, 1);
            for h in w.trace().iter().filter(|e| e.target == v) {
                assert!(w.s.heroes[0].runtime.dash.is_none());
                assert!(w.s.units[owner].pos.x > 500.);
                assert_eq!(h.loss, damage);
                count += 1;
            }
        }
        assert_eq!(count, 1);
        if champ == Champion::Tristana {
            assert_eq!(w.s.units[v].slow, 0.4)
        } else {
            assert!(w.s.units[v].stunned > w.tick())
        }
    }
}

#[test]
fn cone_filters_rear_and_refunds_only_nearby_casts() {
    let mut w = scene(Champion::Kassadin);
    let front = at_pos(&mut w, 5, 340., 0.);
    let back = at_pos(&mut w, 8, -350., 0.);
    w.s.units[front].mr = 0.;
    aim(&mut w, 0, Slot::E, 600., 0.);
    let ready = w.s.heroes[0].ready[2];
    w.s.heroes[8].rank[0] = 1;
    aim(&mut w, 8, Slot::Q, 1100., 0.);
    assert_eq!(w.s.heroes[0].ready[2], ready - ms(750));
    go(&mut w, ms(250) + 1);
    let targets: Vec<_> = w
        .trace()
        .iter()
        .filter(|h| h.source == w.actor(0))
        .map(|h| h.target)
        .collect();
    assert_eq!(targets, [front]);
    assert!(w.s.units[front].slow_until > w.tick());
    assert_eq!(w.s.units[back].slow_until, 0);
}

#[test]
fn pulling_projectile_locks_until_end_and_pulls_only_first_body() {
    let mut w = scene(Champion::Blitzcrank);
    let v = at_pos(&mut w, 5, 530., 0.);
    let other = at_pos(&mut w, 6, 870., 0.);
    let saved = w.s.units[other].hp;
    aim(&mut w, 0, Slot::Q, 1100., 0.);
    go(&mut w, 10);
    assert!(
        w.s.heroes[0]
            .runtime
            .locked(parameters::Action::Move, w.tick())
    );
    go(&mut w, 31);
    assert!(w.s.units[v].pos.x <= 120.);
    assert_eq!(w.s.units[other].hp, saved);
    assert!(
        !w.s.heroes[0]
            .runtime
            .locked(parameters::Action::Move, w.tick())
    );
    assert!(w.s.magic.flights.is_empty());
}

#[test]
fn collision_dash_stops_at_first_enemy_and_refunds_once() {
    let mut w = scene(Champion::Gragas);
    let v = at_pos(&mut w, 5, 420., 0.);
    let far = at_pos(&mut w, 6, 970., 0.);
    let before = w.s.units[far].hp;
    let id = w.actor(0);
    aim(&mut w, 0, Slot::E, 600., 0.);
    let ready = w.s.heroes[0].ready[2];
    let mut hit = None;
    for _ in 0..32 {
        let t = w.tick();
        go(&mut w, 1);
        if w.trace().iter().any(|h| h.target == v) {
            assert!(hit.replace(t).is_none())
        }
    }
    assert!(hit.is_some());
    assert!(w.s.units[id].pos.x < 420.);
    assert!(w.s.units[v].stunned > w.tick());
    assert_eq!(w.s.units[far].hp, before);
    assert!(w.s.heroes[0].ready[2] < ready);
}

#[test]
fn fixed_time_delays_and_distance_scaled_travel_have_distinct_anchors() {
    for (distance, delay) in [(50., 250), (425., 625), (800., 1000)] {
        let mut w = scene(Champion::Soraka);
        let target = at_pos(&mut w, 5, distance, 0.);
        aim(&mut w, 0, Slot::Q, distance, 0.);
        go(&mut w, ms(250) + ms(delay));
        assert!(w.trace().is_empty());
        go(&mut w, 1);
        assert_eq!(w.trace()[0].target, target);
        assert!(w.s.units[target].slow_until > w.tick());
        let a = w.rules.spell(Champion::Soraka, Slot::Q).unwrap();
        let policy = a.effect(Trigger::OnEffectPulse);
        let BasicEffect::Heal {
            amount,
            policy: Some(p),
        } = &policy.basic_effects[0]
        else {
            panic!("missing weight table")
        };
        let total =
            p.weights_by_tick_group.iter().sum::<f64>() * f64::from(p.ticks_per_group.unwrap());
        assert!((total - 1.).abs() < 1e-8);
        assert_eq!(
            amount.eval(Inputs {
                rank: 1,
                ..Default::default()
            }),
            60.
        );
    }
    let mut w = scene(Champion::Gragas);
    let left = at_pos(&mut w, 5, 400., 0.);
    let right = at_pos(&mut w, 6, 820., 0.);
    aim(&mut w, 0, Slot::R, 620., 0.);
    go(&mut w, ms(250) + ms(500) + 1);
    assert_eq!(
        w.trace()
            .iter()
            .filter(|h| [left, right].contains(&h.target))
            .count(),
        2
    );
}

#[test]
fn overdrive_curves_and_on_end_slow_do_not_repeat() {
    let mut w = scene(Champion::Blitzcrank);
    let owner = w.actor(0);
    let speed = w.s.units[owner].attack_speed;
    aim(&mut w, 0, Slot::W, 0., 0.);
    assert_eq!(w.s.units[owner].haste, 0.6);
    go(&mut w, ms(2900) + 1);
    assert!((w.s.units[owner].haste - 0.1).abs() < 1e-8);
    assert!(w.s.units[owner].attack_speed > speed);
    let wait = sec(5) + 1 - w.tick();
    go(&mut w, wait);
    assert_eq!(w.s.units[owner].haste, 0.);
    assert_eq!(w.s.units[owner].attack_speed, speed);
    assert_eq!(w.s.units[owner].slow, 0.3);
    assert_eq!(w.s.units[owner].slow_until, sec(5) + ms(1500));
    go(&mut w, sec(2));
    assert!(w.s.units[owner].slow_until <= w.tick());
}

#[test]
fn wither_changes_both_speeds_and_expires() {
    let mut w = scene(Champion::Nasus);
    let victim = at_pos(&mut w, 5, 420., 0.);
    let initial = w.s.units[victim].attack_speed;
    targeted(&mut w, 0, Slot::W, victim);
    go(&mut w, ms(250) + 1);
    let slow = w.s.units[victim].moving_speed(w.tick());
    let as1 = w.s.units[victim].attack_speed;
    assert!(as1 < initial && slow < w.s.units[victim].ms);
    go(&mut w, sec(3));
    assert!(w.s.units[victim].attack_speed < as1);
    assert!(w.s.units[victim].moving_speed(w.tick()) < slow);
    go(&mut w, sec(3));
    assert!((w.s.units[victim].attack_speed - initial).abs() < 1e-8);
    assert_eq!(w.s.units[victim].slow, 0.);
}

#[test]
fn charge_completion_grants_one_empowered_attack_unless_interrupted() {
    for interrupt in [false, true] {
        let mut w = scene(Champion::Gragas);
        let owner = w.actor(0);
        aim(&mut w, 0, Slot::W, 0., 0.);
        go(&mut w, 2);
        assert!(w.s.units[owner].reduction > 0.);
        if interrupt {
            let mut hit = Impact::spell(w.actor(5), owner, 20., DamageType::Magic);
            hit.stun = ms(100);
            w.settle(vec![hit]).unwrap();
        }
        go(&mut w, ms(750));
        assert_eq!(w.s.heroes[0].runtime.empowered.is_some(), !interrupt);
        go(&mut w, sec(6));
        assert!(w.s.heroes[0].runtime.empowered.is_none());
        assert_eq!(w.s.units[owner].reduction, 0.);
    }
}

#[test]
fn empowered_fist_consumes_only_on_eligible_knockup() {
    for prevented in [false, true] {
        let mut w = scene(Champion::Blitzcrank);
        let owner = w.actor(0);
        let target = at_pos(&mut w, 5, 140., 0.);
        if prevented {
            w.s.units[target].immune_until = 100
        }
        aim(&mut w, 0, Slot::E, 0., 0.);
        let mut hit = Impact::basic(owner, target, 60.);
        let mut more = vec![];
        w.enhanced_basic(&mut hit, &mut more);
        more.push(hit);
        w.settle(more).unwrap();
        assert_eq!(w.s.heroes[0].runtime.empowered.is_some(), prevented);
        assert_eq!(w.s.units[target].stunned > w.tick(), !prevented);
    }
}

#[test]
fn enhanced_magic_attack_restores_missing_mana_after_a_valid_hit() {
    let mut w = scene(Champion::Kassadin);
    let owner = w.actor(0);
    let target = at_pos(&mut w, 5, 140., 0.);
    w.s.units[target].mr = 0.;
    w.s.heroes[0].mana = 101.;
    let pool = w.s.heroes[0].max_mana;
    aim(&mut w, 0, Slot::W, 0., 0.);
    let mut hit = Impact::basic(owner, target, 60.);
    let mut more = vec![];
    w.enhanced_basic(&mut hit, &mut more);
    more.push(hit);
    w.settle(more).unwrap();
    assert!((w.s.heroes[0].mana - (100. + (pool - 100.) * 0.2)).abs() < 1e-8);
    assert_eq!(
        w.trace()
            .iter()
            .filter(|e| e.context.unwrap().damage_type == DamageType::Magic)
            .map(|e| e.loss)
            .sum::<f64>(),
        50.
    );
}

#[test]
fn knockback_keeps_primary_damage_and_secondary_control_separate() {
    let mut w = scene(Champion::Tristana);
    let a = at_pos(&mut w, 5, 450., 0.);
    let b = at_pos(&mut w, 6, 450., 120.);
    let hp = w.s.units[b].hp;
    targeted(&mut w, 0, Slot::R, a);
    go(&mut w, 40);
    assert!(w.s.units[a].pos.x > 900.);
    assert!(w.s.units[b].pos.x > 900.);
    assert_eq!(w.s.units[b].hp, hp);
}

#[test]
fn stack_deadline_is_not_refreshed_and_one_detonation_owns_reset() {
    for early in [false, true] {
        let mut w = scene(Champion::Tristana);
        let id = at_pos(&mut w, 5, 400., 0.);
        let owner = w.actor(0);
        let windup = at(w.s.units[owner].windup);
        targeted(&mut w, 0, Slot::E, id);
        assert_eq!(w.s.heroes[0].cast.unwrap().finish, windup);
        go(&mut w, windup + 10);
        let until =
            w.s.effects
                .marks_on(id)
                .iter()
                .find(|m| m.owner == owner)
                .unwrap()
                .until;
        w.s.heroes[0].ready[1] = until + 200;
        for i in 0..if early { 4 } else { 2 } {
            basic(&mut w, owner, id);
            if i < 3 {
                assert_eq!(
                    w.s.effects
                        .marks_on(id)
                        .iter()
                        .find(|m| m.owner == owner)
                        .unwrap()
                        .until,
                    until
                );
            }
            go(&mut w, 1);
        }
        if early {
            assert!(w.s.effects.marks_on(id).is_empty());
            assert!(w.s.heroes[0].ready[1] <= w.tick());
        } else {
            let wait = until - w.tick();
            go(&mut w, wait + 1);
            assert!(w.s.effects.marks_on(id).is_empty());
            assert_eq!(w.s.heroes[0].ready[1], until + 200);
            assert_eq!(
                w.trace()
                    .iter()
                    .filter(|e| e.source == owner && e.target == id && e.loss > 0.)
                    .count(),
                1
            );
        }
        go(&mut w, 1);
        assert!(
            w.trace()
                .iter()
                .all(|e| e.source != owner || e.target != id)
        );
    }
}
