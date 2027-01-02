//! Single-match checks for the published item catalog. All mutations are local to
//! a fixture. Values below are deliberately independent of the rules being tested.
use super::*;
use crate::{duels::install_test_catalog, state::Unit};
use serde_json::Value;

const SPECIAL: [u16; 35] = [
    1043, 1054, 1056, 1101, 1102, 1103, 2003, 2055, 2420, 2508, 3036, 3044, 3047, 3053, 3057, 3068,
    3071, 3072, 3075, 3076, 3077, 3078, 3142, 3145, 3147, 3153, 3157, 3190, 4401, 6631, 6653, 6655,
    6660, 6672, 6692,
];

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-7,
        "expected {expected}, got {actual}"
    );
}

fn fixture() -> World {
    let mut w = arena();
    for i in 0..SEATS {
        let id = w.actor(i as u8);
        let u = &mut w.s.units[id];
        u.pos = Point::new(2800., 250. * i as f64);
        u.previous = u.pos;
        u.hp = 10000.;
        u.max_hp = 10000.;
        u.armor = 0.;
        u.mr = 0.;
    }
    for (i, x) in [(1, 0.), (5, 160.)] {
        let id = w.actor(i);
        let u = &mut w.s.units[id];
        u.pos = Point::new(x, 0.);
        u.previous = u.pos;
    }
    w.rebuild_index();
    w
}

fn equip(w: &mut World, seat: usize, ids: &[u16]) {
    let h = &mut w.s.heroes[seat];
    h.items = [0; 6];
    h.items[..ids.len()].copy_from_slice(ids);
    w.refresh_stats(seat);
}

fn patch(w: &mut World, item: u16, edit: impl FnOnce(&mut Value)) {
    let mut c = read_catalog(PACK).unwrap();
    let row = c.items.iter_mut().find(|x| x.id == item).unwrap();
    let mut data = serde_json::to_value(&*row).unwrap();
    edit(&mut data);
    *row = serde_json::from_value(data).unwrap();
    install_test_catalog(w, c);
}

// Change a single authored JSON number, irrespective of whether it was
// originally a stats field or is now a typed effect parameter.
fn change(w: &mut World, item: u16, key: &str, number: f64) {
    fn replace(v: &mut Value, key: &str, n: f64) -> usize {
        match v {
            Value::Object(fields) => fields
                .iter_mut()
                .map(|(k, x)| {
                    if k == key && x.is_number() {
                        *x = serde_json::json!(n);
                        1
                    } else {
                        replace(x, key, n)
                    }
                })
                .sum(),
            Value::Array(xs) => xs.iter_mut().map(|x| replace(x, key, n)).sum(),
            _ => 0,
        }
    }
    patch(w, item, |row| {
        assert_eq!(replace(row, key, number), 1, "{item}.{key}")
    });
}

fn strike(w: &mut World, damage: f64) -> f64 {
    let (a, b) = (w.actor(1), w.actor(5));
    let hp = w.s.units[b].hp;
    w.settle(vec![Impact::basic(a, b, damage)]).unwrap();
    hp - w.s.units[b].hp
}

#[test]
fn catalog_declares_effects_on_all_35_special_items() {
    let c = read_catalog(PACK).unwrap();
    let mut actual = c
        .items
        .iter()
        .filter(|x| !x.effects.is_empty())
        .map(|x| x.id)
        .collect::<Vec<_>>();
    actual.sort_unstable();
    assert_eq!(actual, SPECIAL);
    assert_eq!(c.items.len(), 76);
    for i in 0..c.items.len() {
        if c.items[i].effects.is_empty() {
            continue;
        }
        let mut edited = read_catalog(PACK).unwrap();
        edited.items[i].effects.clear();
        assert!(!edited.valid(), "missing effects for {}", c.items[i].id);
    }
}

#[test]
fn doran_hp5_drives_out_of_combat_regen() {
    let mut w = fixture();
    change(&mut w, 1054, "hp5", 15.);
    equip(&mut w, 1, &[1054]);
    let a = w.actor(1);
    w.s.units[a].hp = 220.;
    w.s.tick = sec(1);
    w.gear_timers(&mut vec![]);
    close(w.s.units[a].hp, 223.);
}

fn blood_cap(level: u8, field: &str, value: f64) {
    let mut w = fixture();
    change(&mut w, 3072, field, value);
    w.s.heroes[1].level = level;
    equip(&mut w, 1, &[3072]);
    let a = w.actor(1);
    w.s.units[a].hp = w.s.units[a].max_hp;
    strike(&mut w, 3500.);
    close(w.s.units[a].overheal, value);
}
#[test]
fn bloodthirster_low_drives_absorption() {
    blood_cap(8, "low", 87.)
}
#[test]
fn bloodthirster_high_drives_absorption() {
    blood_cap(18, "high", 402.)
}

fn kraken(level: u8, field: &str, value: f64) {
    let mut w = fixture();
    change(&mut w, 6672, field, value);
    w.s.heroes[1].level = level;
    equip(&mut w, 1, &[6672]);
    close(strike(&mut w, 100.), 100.);
    close(strike(&mut w, 100.), 100.);
    close(strike(&mut w, 100.), 100. + value * (1. + 0.75 * 0.03));
    assert_eq!(w.s.heroes[1].gear.kraken, 0);
}
#[test]
fn kraken_low_drives_third_hit() {
    kraken(8, "low", 76.)
}
#[test]
fn kraken_high_drives_third_hit() {
    kraken(18, "high", 284.)
}

fn madness(item: u16, value: f64) {
    let mut w = fixture();
    patch(&mut w, item, |row| {
        let rule = row["effects"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|d| d["key"] == "suffering")
            .unwrap();
        rule["basic_effects"][0]["ModifyStat"]["values"][0] = serde_json::json!(value);
    });
    equip(&mut w, 1, &[item]);
    close(strike(&mut w, 100.), 100.);
    w.s.tick = ms(990);
    close(strike(&mut w, 100.), 100.);
    w.s.tick = sec(1);
    close(strike(&mut w, 100.), 100. * (1. + value));
    w.s.tick = sec(4);
    close(strike(&mut w, 100.), 100. * (1. + value * 3.));
    let (a, b) = (w.actor(1), w.actor(5));
    let hp = w.s.units[b].hp;
    w.settle(vec![Impact::spell(a, b, 100., DamageType::True)])
        .unwrap();
    close(hp - w.s.units[b].hp, 100.);
}
#[test]
fn guise_power_controls_combat_ramp() {
    madness(3147, 0.04)
}
#[test]
fn liandry_power_controls_combat_ramp() {
    madness(6653, 0.05)
}

#[test]
fn bow_and_minion_bonus_only_apply_on_hit() {
    for (item, bonus, creep_bonus) in [(1043, 15., 0.), (1054, 0., 5.), (1056, 0., 5.)] {
        let mut w = fixture();
        equip(&mut w, 1, &[item]);
        let a = w.actor(1);
        close(strike(&mut w, 100.), 100. + bonus);
        let mut m = Unit::blank(Kind::Melee, Team::Red, Point::new(100., 0.), 1700);
        m.hp = 1000.;
        m.max_hp = 1000.;
        m.armor = 0.;
        let v = w.s.units.insert(m);
        w.settle(vec![Impact::basic(a, v, 100.)]).unwrap();
        close(1000. - w.s.units[v].hp, 100. + bonus + creep_bonus);
        w.settle(vec![Impact::spell(a, v, 100., DamageType::True)])
            .unwrap();
        close(1000. - w.s.units[v].hp, 200. + bonus + creep_bonus);
    }
}

#[test]
fn ring_drain_uses_distinct_resource_paths() {
    for (seat, bonus) in [(1, 0.9), (3, 2.)] {
        let mut w = fixture();
        equip(&mut w, seat, &[1056]);
        let a = w.actor(seat as u8);
        w.s.heroes[seat].gear.drain = sec(5);
        w.s.heroes[seat].mana = 0.;
        w.s.units[a].hp = 150.;
        w.s.tick = sec(1);
        w.gear_timers(&mut vec![]);
        close(w.s.units[a].hp - 150. + w.s.heroes[seat].mana, bonus);
        w.s.tick = sec(5);
        w.gear_timers(&mut vec![]);
        close(w.s.units[a].hp - 150. + w.s.heroes[seat].mana, bonus * 1.5);
    }
}

#[test]
fn steelcaps_thorns_and_wounds_are_independent() {
    for (item, extra, reflect) in [(3047, 0.1, 0.), (3075, 0., 27.5), (3076, 0., 10.)] {
        let mut w = fixture();
        equip(&mut w, 5, &[item]);
        let a = w.actor(1);
        let b = w.actor(5);
        let hp = w.s.units[a].hp;
        close(
            strike(&mut w, 100.),
            resisted(100., w.s.units[b].armor) * (1. - extra),
        );
        close(hp - w.s.units[a].hp, reflect);
        assert_eq!(w.s.units[a].wounds, if reflect > 0. { sec(3) } else { 0 });
        w.settle(vec![Impact::spell(a, b, 100., DamageType::True)])
            .unwrap();
        close(hp - w.s.units[a].hp, reflect);
    }
}

#[test]
fn stasis_uses_duration_and_reusable_or_spent_policy() {
    for item in [2420, 3157] {
        let mut w = fixture();
        equip(&mut w, 1, &[item]);
        let a = w.actor(1);
        w.use_item(1, 0, Point::ZERO).unwrap();
        assert_eq!(w.s.units[a].untargetable, ms(2500));
        close(strike_from_enemy(&mut w, 130.), 0.);
        w.s.tick = ms(2500);
        close(strike_from_enemy(&mut w, 130.), 130.);
        assert_eq!(
            w.use_item(1, 0, Point::ZERO),
            Err(if item == 2420 {
                Reject::Unavailable
            } else {
                Reject::Cooldown
            })
        );
    }
}
fn strike_from_enemy(w: &mut World, n: f64) -> f64 {
    let (a, b) = (w.actor(1), w.actor(5));
    let before = w.s.units[a].hp;
    w.settle(vec![Impact::spell(b, a, n, DamageType::True)])
        .unwrap();
    before - w.s.units[a].hp
}

#[test]
fn locket_scales_with_recipient_and_leaves_enemies_out() {
    let mut w = fixture();
    equip(&mut w, 1, &[3190]);
    let (a, b, c) = (w.actor(1), w.actor(5), w.actor(2));
    w.s.heroes[2].level = 18;
    w.s.units[c].pos = Point::new(850., 0.);
    w.use_item(1, 0, Point::ZERO).unwrap();
    close(w.s.units[a].shield, 290.);
    close(w.s.units[b].shield, 0.);
    close(w.s.units[c].shield, 360.);
    assert_eq!(w.s.units[c].shield_until, ms(2500));
    assert_eq!(w.s.heroes[1].gear.active_until(3190), sec(90));
}

#[test]
fn both_hydras_distinguish_primary_hit_splash_and_manual_use() {
    for (item, active, cooldown, slow) in [(3077, 75., 10, 0.), (6631, 80., 15, 0.35)] {
        let mut w = fixture();
        equip(&mut w, 1, &[item]);
        let (a, b, c) = (w.actor(1), w.actor(5), w.actor(6));
        w.s.units[a].ad = 100.;
        w.s.units[c].pos = Point::new(270., 0.);
        close(strike(&mut w, 80.), 80.);
        close(w.s.units[c].hp, 9960.);
        w.use_item(1, 0, Point::new(100., 0.)).unwrap();
        let hits = std::mem::take(&mut w.s.magic.immediate);
        assert_eq!(hits.len(), 2);
        w.settle(hits).unwrap();
        close(w.s.units[b].hp, 9920. - active);
        close(w.s.units[c].hp, 9960. - active);
        close(w.s.units[b].slow, slow);
        close(w.s.units[a].haste, 2. * slow);
        assert_eq!(w.s.heroes[1].gear.active_until(item), sec(cooldown));
    }
}

#[test]
fn ghostblade_active_distinguishes_melee_and_ranged() {
    for (seat, boost, seconds) in [(1, 0.20, 6), (3, 0.15, 4)] {
        let mut w = fixture();
        equip(&mut w, seat, &[3142]);
        let a = w.actor(seat as u8);
        w.gear_timers(&mut vec![]);
        close(w.s.units[a].flat_speed, if seat == 1 { 20. } else { 10. });
        w.use_item(seat, 0, Point::ZERO).unwrap();
        close(w.s.units[a].haste, boost);
        assert_eq!(w.s.units[a].ghost, sec(seconds));
        assert_eq!(w.s.heroes[seat].gear.active_until(3142), sec(45));
    }
}

#[test]
fn spellblade_and_rage_have_separate_triggers() {
    for (item, factor, speed) in [
        (3044, 0., 20.),
        (3057, 1., 0.),
        (3078, 2., 20.),
        (3071, 0., 20.),
    ] {
        let mut w = fixture();
        equip(&mut w, 1, &[item]);
        w.s.heroes[1].rank[1] = 1;
        let a = w.actor(1);
        let base = w.s.units[a].ad - w.s.heroes[1].bonus_ad;
        w.cast(1, Slot::W, Point::ZERO, None).unwrap();
        close(strike(&mut w, 50.), 50. + base * factor);
        close(w.s.heroes[1].gear.amount, speed);
        assert_eq!(
            w.s.heroes[1].gear.movement,
            if speed > 0. { sec(2) } else { 0 }
        );
        assert_eq!(
            w.s.heroes[1].gear.blade_ready,
            if factor > 0. { ms(1500) } else { 0 }
        );
    }
}

#[test]
fn double_contact_shield_requires_same_target_and_expires() {
    let mut w = fixture();
    equip(&mut w, 1, &[6692]);
    let a = w.actor(1);
    close(strike(&mut w, 100.), 100.);
    w.s.tick = sec(2);
    close(strike(&mut w, 100.), 100.);
    w.s.tick += 1;
    close(strike(&mut w, 100.), 900.);
    close(w.s.units[a].shield, 174.);
    assert_eq!(w.s.units[a].shield_until, w.tick() + sec(2));
    assert_eq!(w.s.heroes[1].gear.active_until(6692), w.tick() + sec(6));
}

#[test]
fn alternator_and_echo_use_distinct_cooldown_keys() {
    let mut w = fixture();
    equip(&mut w, 1, &[3145, 6655]);
    let (a, b) = (w.actor(1), w.actor(5));
    close(strike(&mut w, 100.), 165.);
    let before = w.s.units[b].hp;
    let hit = Impact::spell(a, b, 100., DamageType::Magic);
    w.settle(vec![hit, hit]).unwrap();
    close(before - w.s.units[b].hp, 200. + (75. + 145. * 0.05) * 2.);
    assert_eq!(w.s.heroes[1].gear.active_until(3145), sec(40));
    assert_eq!(w.s.heroes[1].gear.active_until(6655), sec(12));
}

#[test]
fn sunfire_and_cinder_share_a_cadence_not_a_damage_amount() {
    for (item, n) in [(3068, 25.25), (6660, 15.)] {
        let mut w = fixture();
        equip(&mut w, 1, &[item]);
        strike(&mut w, 70.);
        let mut hits = vec![];
        w.s.tick = sec(1) - 1;
        w.gear_timers(&mut hits);
        assert!(hits.is_empty());
        w.s.tick += 1;
        w.gear_timers(&mut hits);
        assert_eq!(hits.len(), 1);
        close(hits[0].damage, n);
        w.s.tick = sec(3);
        w.gear_timers(&mut hits);
        assert_eq!(hits.len(), 1);
    }
}

#[test]
fn consecutive_hits_use_current_hp_and_same_victim() {
    let mut w = fixture();
    equip(&mut w, 1, &[3153]);
    let b = w.actor(5);
    for index in 0..3 {
        let current = w.s.units[b].hp;
        close(strike(&mut w, 10.), 10. + current * 0.09);
        assert_eq!(w.s.units[b].slow > 0., index == 2);
    }
    close(w.s.units[b].slow, 0.30);
    assert_eq!(w.s.heroes[1].gear.active_until(3153), sec(15));
}

#[test]
fn bonus_health_amplification_is_capped_and_lifeline_only_spends_once() {
    let mut w = fixture();
    equip(&mut w, 1, &[3036]);
    equip(&mut w, 5, &[3053]);
    let b = w.actor(5);
    w.s.units[b].armor = 0.;
    close(strike(&mut w, 100.), 104.);
    w.s.heroes[5].bonus_hp = 1800.;
    close(strike(&mut w, 100.), 115.);
    w.s.heroes[5].bonus_hp = 400.;
    w.s.units[b].hp = w.s.units[b].max_hp * 0.31;
    close(strike(&mut w, 150.), 0.);
    close(w.s.units[b].shield, 84.);
    assert_eq!(w.s.heroes[5].gear.active_until(3053), sec(90));
    close(strike(&mut w, 100.), 20.);
}

#[test]
fn burn_and_potion_have_independent_clocks() {
    for (item, per_tick) in [(2508, 2.5), (6653, 100.)] {
        let mut w = fixture();
        equip(&mut w, 1, &[item, 2003]);
        let (a, b) = (w.actor(1), w.actor(5));
        w.use_item(1, 1, Point::ZERO).unwrap();
        w.settle(vec![Impact::spell(a, b, 20., DamageType::Magic)])
            .unwrap();
        let potion = w.s.effects.potions[1].unwrap();
        assert_eq!((potion.next(), potion.end()), (ms(500), sec(15)));
        assert_eq!(w.s.effects.periodic.len(), 1);
        let row = w.s.effects.periodic[0];
        assert_eq!((row.schedule.next(), row.schedule.end()), (ms(500), sec(3)));
        w.s.tick = ms(500);
        let mut hits = vec![];
        w.pulses(&mut hits, crate::periodic::PulsePass::BeforeHits);
        assert_eq!(hits.len(), 1);
        close(hits[0].damage, per_tick);
    }
}

#[test]
fn force_of_nature_gains_distinct_magic_and_control_stacks() {
    let mut w = fixture();
    equip(&mut w, 5, &[4401]);
    let (a, b) = (w.actor(1), w.actor(5));
    let old = w.s.units[b].mr;
    let mut hit = Impact::spell(a, b, 10., DamageType::Magic);
    hit.stun = 3;
    w.settle(vec![hit, hit]).unwrap();
    assert_eq!(w.s.heroes[5].gear.spirits, 5);
    w.s.tick = sec(1);
    w.settle(vec![hit]).unwrap();
    close(w.s.units[b].mr - old, 70.);
    assert_eq!(w.s.heroes[5].gear.steady_until, w.tick() + sec(7));
}

#[test]
fn jungle_evolutions_keep_effects_after_leaving_inventory() {
    for item in [1101, 1102, 1103] {
        let mut w = fixture();
        let (a, b) = (w.actor(1), w.actor(5));
        w.s.units[a].pos = w.s.heroes[1].home;
        w.trade(1, Some(item), 0).unwrap();
        let g = &mut w.s.heroes[1].gear;
        assert_eq!(g.next_treat_ms, 150000);
        g.treats = 35;
        g.embers = 100;
        w.s.heroes[1].items = [0; 6];
        w.s.tick = sec(3);
        match item {
            1101 => {
                w.settle(vec![Impact::basic(a, b, 10.)]).unwrap();
                assert_eq!(w.s.heroes[1].gear.embers, 0);
                close(w.s.units[b].slow, 0.30);
                assert_eq!(w.s.effects.periodic.len(), 1);
                w.s.tick += sec(1);
                let mut hits = vec![];
                w.pulses(&mut hits, crate::periodic::PulsePass::BeforeHits);
                assert_eq!(hits.len(), 1);
                close(hits[0].damage, 125.);
            }
            1102 => {
                w.s.units[a].pos = (0..295 * 296)
                    .map(|i| rift().center(i))
                    .find(|&p| rift().brush(p))
                    .unwrap();
                w.gear_timers(&mut vec![]);
                close(w.s.units[a].haste, 0.30);
                assert_eq!(w.s.units[a].haste_until, w.tick() + ms(1500));
            }
            _ => {
                w.gear_timers(&mut vec![]);
                close(w.s.units[a].shield, 200.);
                w.gear_timers(&mut vec![]);
                close(w.s.units[a].shield, 200.);
            }
        }
    }
}

#[test]
fn ward_health_sight_regen_and_placement_use_item_values() {
    let mut w = World::new(Route::new(1, 1), Config::combat_rift(74)).unwrap();
    w.trade(1, Some(2055), 0).unwrap();
    let a = w.actor(1);
    let p = w.s.units[a].pos;
    assert_eq!(
        w.use_item(1, 0, p + Point::new(620., 0.)),
        Err(Reject::OutOfRange)
    );
    w.use_item(1, 0, p).unwrap();
    let ward = w.s.battle.as_ref().unwrap().jungle.wards[0].id;
    assert_eq!((w.s.units[ward].hp, w.s.units[ward].sight), (4., 900.));
    let b = w.actor(5);
    w.settle(vec![Impact::basic(b, ward, 100.)]).unwrap();
    assert_eq!(w.s.units[ward].regen_at_ms, 6000);
    w.s.tick = sec(6);
    w.jungle_upkeep();
    close(w.s.units[ward].hp, 4.);
    assert_eq!(w.s.units[ward].regen_at_ms, 9000);
}

#[test]
fn malformed_item_events_and_duplicates_fail_before_play() {
    let mut c = read_catalog(PACK).unwrap();
    for i in 0..c.items.len() {
        let id = c.items[i].id;
        for j in 0..c.items[i].effects.len() {
            let row = &mut c.items[i].effects[j];
            let original = std::mem::replace(&mut row.triggers[0], Trigger::OnBleedHit);
            assert!(!c.valid(), "bad trigger on item {id}");
            c.items[i].effects[j].triggers[0] = original;
            let copy =
                serde_json::from_value(serde_json::to_value(&c.items[i].effects[j]).unwrap())
                    .unwrap();
            c.items[i].effects.push(copy);
            assert!(!c.valid(), "duplicate effect on item {id}");
            c.items[i].effects.pop();
        }
    }
    let i = c.items.iter().position(|x| x.id == 3071).unwrap();
    c.items[i].effects.reverse();
    assert!(c.valid());
}

#[test]
fn stronger_grievous_wounds_expires_before_the_weaker_source() {
    let mut w = fixture();
    let (a, b, c) = (w.actor(1), w.actor(5), w.actor(6));
    w.s.effects
        .apply(a, &mut w.s.units[a], b, 0, Status::Wounds, 40, 0.25);
    w.s.effects
        .apply(a, &mut w.s.units[a], c, 0, Status::Wounds, 10, 0.5);
    close(w.s.units[a].healing(0), 0.5);
    w.s.effects.upkeep(10, &mut w.s.units);
    close(w.s.units[a].healing(10), 0.75);
    w.s.effects.upkeep(40, &mut w.s.units);
    close(w.s.units[a].healing(40), 1.);
}

mod p2_scheduled;
mod parameters;
