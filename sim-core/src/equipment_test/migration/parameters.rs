//! Mutations are scoped to a fixture and are never written to the real pack.
use super::*;

fn binding<'a>(row: &'a mut Value, event: &str, target: &str) -> &'a mut Value {
    row["effects"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|e| e["triggers"][0] == event && e["target"] == target)
        .unwrap()
}

fn bind_gear(
    w: &mut World,
    id: u16,
    seat: usize,
    event: &str,
    target: &str,
    edit: impl FnOnce(&mut Value),
) {
    patch(w, id, |row| edit(binding(row, event, target)));
    equip(w, seat, &[id]);
}

#[test]
fn edited_ward_can_be_placed_beyond_original_range_and_regenerates_on_deadline() {
    let mut w = World::new(Route::new(1, 1), Config::combat_rift(24)).unwrap();
    bind_gear(&mut w, 2055, 1, "OnUse", "Ground", |e| {
        let ward = &mut e["basic_effects"][0]["PlaceWard"];
        ward["range"] = 800.into();
        ward["health"] = 8.into();
        ward["regen_delay_ms"] = 330.into();
        ward["regen_interval_ms"] = 660.into();
        e["basic_effects"][1]["Vision"]["radius"] = 456.into();
    });
    let holder = w.actor(1);
    w.s.units[holder].pos = Point::ZERO;
    w.use_item(1, 0, Point::new(630., 0.)).unwrap();
    let ward = w.s.battle.as_ref().unwrap().jungle.wards[0].id;
    assert_eq!((w.s.units[ward].hp, w.s.units[ward].sight), (8., 456.));
    let enemy = w.actor(5);
    w.settle(vec![Impact::basic(enemy, ward, 40.)]).unwrap();
    w.s.tick = 9;
    w.jungle_upkeep();
    close(w.s.units[ward].hp, 7.);
    w.s.tick = 10;
    w.jungle_upkeep();
    close(w.s.units[ward].hp, 8.);
    assert_eq!(w.s.units[ward].regen_at_ms, 990);
}

#[test]
fn armor_reflection_and_healing_reduction_are_separate_operations() {
    for item in [3075, 3076] {
        let mut w = fixture();
        bind_gear(&mut w, item, 5, "OnHitReceived", "Attacker", |e| {
            e["duration_ms"] = 1650.into();
            e["basic_effects"][0]["Damage"]["amount"]["by_rank"][0] = 57.into();
            e["basic_effects"][0]["Damage"]["amount"]["bonus_armor"] = 0.into();
            e["basic_effects"][1]["ModifyStat"]["values"][0] = 0.17.into();
        });
        let a = w.actor(1);
        let hp = w.s.units[a].hp;
        strike(&mut w, 100.);
        close(hp - w.s.units[a].hp, 57.);
        close(w.s.units[a].healing(49), 0.83);
        close(w.s.units[a].healing(50), 1.);
    }
}

#[test]
fn equipped_stats_are_rebuilt_from_changed_effects_and_cleared_on_sale() {
    for (item, key, target, n) in [
        (1043, "OnHit", "HitTarget", 49.),
        (3047, "OnHitReceived", "Owner", 0.43),
    ] {
        let mut w = fixture();
        let seat = if item == 1043 { 1 } else { 5 };
        bind_gear(&mut w, item, seat, key, target, |e| {
            let op = &mut e["basic_effects"][0];
            if item == 1043 {
                op["Damage"]["amount"]["by_rank"][0] = n.into()
            } else {
                op["ModifyStat"]["values"][0] = n.into()
            }
        });
        let b = w.actor(5);
        w.s.units[b].armor = 0.;
        close(strike(&mut w, 100.), if item == 1043 { 149. } else { 57. });
        equip(&mut w, seat, &[]);
        w.s.units[b].armor = 0.;
        close(strike(&mut w, 100.), 100.);
    }
}

#[test]
fn consecutive_counter_resets_on_target_change_while_kraken_tracks_the_holder() {
    for (id, trigger, target) in [
        (3153, "OnHit", "EnemyHero"),
        (6692, "OnDamage", "EnemyHero"),
        (6672, "OnHit", "Owner"),
    ] {
        let mut w = fixture();
        bind_gear(&mut w, id, 1, trigger, target, |e| {
            e["duration_ms"] = 330.into();
            e["stacking"]["max"] = 3.into();
        });
        let (a, b, c) = (w.actor(1), w.actor(5), w.actor(6));
        strike(&mut w, 60.);
        w.settle(vec![Impact::basic(a, c, 60.)]).unwrap();
        let third = strike(&mut w, 60.);
        if id == 6672 {
            assert!(third > 200.);
            continue;
        }
        assert_eq!(w.s.heroes[1].gear.active_until(id), 0);
        w.s.tick = 10;
        strike(&mut w, 60.);
        strike(&mut w, 60.);
        assert_eq!(w.s.heroes[1].gear.active_until(id), 0);
        let mut copy = w.clone();
        strike(&mut w, 60.);
        strike(&mut copy, 60.);
        assert_eq!(w.hash(), copy.hash());
        assert!(w.s.heroes[1].gear.active_until(id) > 10);
        if id == 3153 {
            close(w.s.units[b].slow, 0.30)
        } else {
            close(w.s.units[a].shield, 174.)
        }
    }
}

#[test]
fn changed_spellblade_is_armed_once_and_consumed_by_a_single_hit() {
    for item in [3057, 3078] {
        let mut w = fixture();
        bind_gear(&mut w, item, 1, "OnCast", "Owner", |e| {
            e["duration_ms"] = 330.into();
            e["cooldown_ms"] = 990.into();
            e["basic_effects"][0]["Damage"]["amount"]["base_ad"] = 1.7.into()
        });
        w.s.heroes[1].rank[1] = 1;
        w.cast(1, Slot::W, Point::ZERO, None).unwrap();
        assert_eq!(w.s.heroes[1].gear.charged, 10);
        let a = w.actor(1);
        let base = w.s.units[a].ad - w.s.heroes[1].bonus_ad;
        close(strike(&mut w, 100.), 100. + 1.7 * base);
        assert_eq!(w.s.heroes[1].gear.blade_ready, 30);
        close(strike(&mut w, 100.), 100.);
    }
}

#[test]
fn physical_hit_grants_rage_without_replacing_carve() {
    let mut w = fixture();
    patch(&mut w, 3071, |r| {
        r["effects"].as_array_mut().unwrap().reverse();
        let e = binding(r, "OnPhysicalDamage", "Owner");
        e["duration_ms"] = 198.into();
        e["basic_effects"][0]["ModifyStat"]["values"][0] = 37.into();
    });
    equip(&mut w, 1, &[3071]);
    let b = w.actor(5);
    strike(&mut w, 100.);
    close(w.s.units[b].carve_reduction, 0.06);
    close(w.s.heroes[1].gear.amount, 37.);
    assert_eq!(w.s.heroes[1].gear.movement, 6);
}

#[test]
fn edited_active_radius_amount_and_cooldown_control_only_manual_use() {
    for id in [3077, 6631] {
        let mut w = fixture();
        bind_gear(&mut w, id, 1, "OnUse", "AreaEnemies", |e| {
            e["radius"] = 200.into();
            e["cooldown_ms"] = 3300.into();
            e["basic_effects"][0]["Damage"]["amount"]["ad"] = 0.67.into();
        });
        let (a, b, c) = (w.actor(1), w.actor(5), w.actor(6));
        w.s.units[a].ad = 100.;
        w.s.units[c].pos = Point::new(370., 0.);
        w.use_item(1, 0, Point::ZERO).unwrap();
        let hits = std::mem::take(&mut w.s.magic.immediate);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].target, b);
        close(hits[0].damage, 67.);
        assert_eq!(w.s.heroes[1].gear.active_until(id), 100);
        strike(&mut w, 10.);
        close(w.s.units[c].hp, 9960.);
    }
}

#[test]
fn rebalanced_low_health_shield_uses_both_threshold_and_normalized_duration() {
    let mut w = fixture();
    bind_gear(&mut w, 3053, 5, "OnLowHealth", "Owner", |e| {
        e["basic_effects"][0]["Shield"]["amount"]["bonus_hp"] = 0.70.into();
        e["adjustment"]["CrossesHealth"]["fraction"] = 0.5.into();
        e["duration_ms"] = 660.into();
        e["cooldown_ms"] = 3300.into();
    });
    let b = w.actor(5);
    w.s.units[b].armor = 0.;
    w.s.units[b].hp = w.s.units[b].max_hp * 0.5 + 10.;
    close(strike(&mut w, 60.), 0.);
    close(w.s.units[b].shield, 220.);
    assert_eq!(w.s.units[b].shield_until, 20);
    assert_eq!(w.s.heroes[5].gear.active_until(3053), 100);
}

#[test]
fn mana_regen_and_immolate_keep_the_absolute_match_clock() {
    let mut w = fixture();
    bind_gear(&mut w, 1056, 3, "OnRegenPulse", "Owner", |e| {
        e["basic_effects"][0]["ResourceRegen"]["Mana"]["mana"] = 7.into();
        e["basic_effects"][0]["ResourceRegen"]["Mana"]["interval_ms"] = 198.into();
    });
    w.s.heroes[3].mana = 5.;
    for tick in 1..=13 {
        w.s.tick = tick;
        w.gear_timers(&mut vec![])
    }
    close(w.s.heroes[3].mana, 19.);

    for item in [3068, 6660] {
        let mut w = fixture();
        bind_gear(&mut w, item, 1, "OnCombat", "AreaEnemies", |e| {
            e["duration_ms"] = 990.into();
            e["interval_ms"] = 330.into();
            e["first_pulse_ms"] = 330.into();
            e["basic_effects"][0]["Damage"]["amount"] = serde_json::json!({"by_rank":[77.]});
        });
        let mut hits = vec![];
        for tick in 1..=39 {
            w.s.tick = tick;
            if matches!(tick, 7..=9) {
                strike(&mut w, 1.);
            }
            w.gear_timers(&mut hits);
        }
        assert_eq!(hits.len(), 3);
        for hit in hits {
            close(hit.damage, 77.);
        }
    }
}

#[test]
fn changed_echo_has_only_one_secondary_target_and_a_configured_delay() {
    let mut w = fixture();
    bind_gear(&mut w, 6655, 1, "OnAbilityDamage", "AreaEnemies", |e| {
        e["target_cap"] = 1.into();
        e["basic_effects"][1]["Bounce"]["delay_ms"] = 330.into();
        e["basic_effects"][0]["Damage"]["amount"] = serde_json::json!({"by_rank":[62.]});
    });
    let (a, b, c, d) = (w.actor(1), w.actor(5), w.actor(6), w.actor(7));
    w.s.units[d].pos = Point::new(400., 0.);
    w.s.units[c].pos = Point::new(250., 0.);
    w.settle(vec![Impact::spell(a, b, 10., DamageType::Magic)])
        .unwrap();
    close(w.s.units[b].hp, 9928.);
    assert!(w.s.effects.periodic.is_empty());
    assert_eq!(w.s.scheduled.len(), 1);
    assert_eq!(w.s.scheduled[0].due, 10);
    let mut hits = vec![];
    w.s.tick = 10;
    w.scheduled_hits(&mut hits);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].target, c);
    close(hits[0].damage, 62.);
}

#[test]
fn spirit_stack_threshold_and_max_stat_are_independent() {
    let mut w = fixture();
    patch(&mut w, 4401, |r| {
        let s = binding(r, "OnDamageReceived", "Owner");
        s["stacking"]["max"] = 4.into();
        s["basic_effects"][0]["UpdateCounter"]["contact"]["magic"] = 2.into();
        s["basic_effects"][0]["UpdateCounter"]["contact"]["magic_lockout_ms"] = 99.into();
        binding(r, "OnMaxStacks", "Owner")["basic_effects"][0]["ModifyStat"]["values"][0] =
            45.into();
    });
    equip(&mut w, 5, &[4401]);
    let (a, b) = (w.actor(1), w.actor(5));
    let old = w.s.units[b].mr;
    let hit = Impact::spell(a, b, 10., DamageType::Magic);
    for tick in [0, 1, 2] {
        w.s.tick = tick;
        w.settle(vec![hit]).unwrap();
    }
    close(w.s.units[b].mr, old);
    w.s.tick = 3;
    w.settle(vec![hit]).unwrap();
    close(w.s.units[b].mr, old + 45.);
}

#[test]
fn evolved_smite_camp_reward_and_pet_threshold_follow_shared_bindings() {
    let mut w = World::new(Route::new(1, 1), Config::combat_rift(789)).unwrap();
    let mut c = read_catalog(PACK).unwrap();
    for e in &mut c.jungle.companion_effects {
        match &mut e.basic_effects[0] {
            BasicEffect::CompanionProgress(p) => {
                p.upgrade = 1;
                p.evolve = 2;
                p.first_ms = 3300;
            }
            BasicEffect::SmiteUpgrade(p) => {
                p.upgraded_damage = 950.;
                p.evolved_damage = 1250.;
            }
            BasicEffect::CampReward(p) => p.delay_ms = 198,
            _ => {}
        }
    }
    install_test_catalog(&mut w, c);
    w.trade(1, Some(1103), 0).unwrap();
    assert_eq!(w.s.heroes[1].gear.next_treat_ms, 3300);
    w.step_ticks(sec(56)).unwrap();
    let id = w.actor(1);
    let monster = |w: &World, kind| {
        w.s.units
            .iter()
            .find(|(_, u)| u.monster == Some(kind))
            .unwrap()
            .0
    };
    let blue = monster(&w, MonsterKind::Blue);
    w.settle(vec![Impact::basic(id, blue, 10000.)]).unwrap();
    assert_eq!(w.s.heroes[1].gear.treats, 1);
    assert_eq!(w.s.heroes[1].gear.meal, w.tick() + 6);
    let red = monster(&w, MonsterKind::Red);
    w.s.units[id].pos = w.s.units[red].pos + Point::new(20., 0.);
    w.rebuild_index();
    w.summoner(1, CommandKind::Smite(red)).unwrap();
    let mut hits = vec![];
    w.release_smites(&mut hits);
    close(hits[0].damage, 950.);
    w.settle(vec![Impact::basic(id, red, 10000.)]).unwrap();
    assert_eq!(w.s.heroes[1].gear.treats, 2);
    assert_eq!(w.s.heroes[1].items[0], 0);
    assert_eq!(w.s.heroes[1].gear.jungle, 1103);
}

#[test]
fn no_legacy_effect_values_wrong_targets_or_unusable_clocks() {
    for case in 0..9 {
        let mut c = read_catalog(PACK).unwrap();
        let item = |id| c.items.iter().position(|x| x.id == id).unwrap();
        let kraken = item(6672);
        let locket = item(3190);
        let potion = item(2003);
        let burn = item(3068);
        match case {
            0 => {
                c.items[kraken].stats.insert("kraken_low".into(), 100.);
            }
            1 => c.items[kraken].effects[0].stacking.as_mut().unwrap().max = 0,
            2 => c.items[locket].effects[0].target = definitions::Recipient::EnemyHero,
            3 => c.items[locket].effects[0].cooldown_ms = 0,
            4 => c.items[potion].effects[0].radius = 200.,
            5 => c.items[burn].effects[0].interval_ms = 10,
            6 => c.jungle.companion_effects.clear(),
            7 => {
                if let BasicEffect::Damage { amount, .. } =
                    &mut c.items[kraken].effects[1].basic_effects[0]
                    && let Some(crate::policies::Curve::Level { from_level, .. }) =
                        &mut amount.curve
                {
                    *from_level = 18;
                }
            }
            _ => c.items[locket].effects[0].radius = f64::NAN,
        }
        assert!(!c.valid(), "unexpectedly accepted item case {case}");
    }
}

#[test]
fn eclipse_scales_the_ranged_ratio_before_target_health() {
    // 1602 * 0.08 * 0.625 differs by one ULP from 1602 * 0.05.
    // The latter is the published ranged rule and must be bit-stable in a replay.
    let mut w = fixture();
    let (a, b) = (w.actor(3), w.actor(5));
    equip(&mut w, 3, &[6692]);
    w.s.units[b].hp = 1602.;
    w.s.units[b].max_hp = 1602.;
    for _ in 0..2 {
        w.settle(vec![Impact::basic(a, b, 10.)]).unwrap();
    }
    let last = w.trace().last().unwrap();
    assert_eq!(last.target, b);
    assert_eq!(last.loss.to_bits(), (1602_f64 * 0.05).to_bits());
}
