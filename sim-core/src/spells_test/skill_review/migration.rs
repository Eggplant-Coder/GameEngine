//! End-to-end checks for the second migration. The edited rule tables are
//! private to the fixture. Normal play and the packaged files stay untouched.
use super::{definitions_test::spell, *};
use crate::duels::install_test_catalog;

fn change(w: &mut World, seat: u8, index: usize, edit: impl FnOnce(&mut SpellDefinition)) {
    let mut c = read_catalog(PACK).unwrap();
    let champion = w.s.heroes[seat as usize].champion;
    let kit = c.kits.iter_mut().find(|k| k.key == champion.key()).unwrap();
    edit(&mut kit.spells[index]);
    install_test_catalog(w, c);
}

fn set_amount(s: &mut SpellDefinition, value: f64) {
    let f = s
        .effects
        .iter_mut()
        .find_map(|e| match &mut e.basic_effects[0] {
            BasicEffect::Damage { amount, .. }
            | BasicEffect::Heal {
                policy: None,
                amount,
            }
            | BasicEffect::Shield { amount, .. } => Some(amount),
            _ => None,
        })
        .unwrap();
    *f = Formula::fixed(value);
}

#[test]
fn nonzero_mr_mitigates_each_magic_hit_including_homing_and_delayed_hits() {
    for (seat, slot, distance, expected) in [
        (3, Slot::W, 420., vec![8., 8., 20.]),
        (3, Slot::R, 720., vec![37.5]),
        (4, Slot::W, 250., vec![27.5]),
        (9, Slot::R, 410., vec![100., 100.]),
    ] {
        let (mut w, a, b) = duel(seat, distance);
        w.s.units[b].mr = 100.;
        aim(&mut w, seat, slot, 500., 0.);
        losses(&hits(&mut w, a, b, 120), &expected);
    }
}

#[test]
fn damage_rules_drive_projectile_zone_ray_and_custom_delivery() {
    // First positive hit against a zero-resist target, no crit or items.
    for (seat, slot, dist, scale) in [
        (0, Slot::W, 300., 1.),
        (0, Slot::R, 600., 1.),
        (1, Slot::R, 200., 1.),
        (2, Slot::Q, 390., 0.25),
        (3, Slot::Q, 400., 1.),
        (3, Slot::W, 410., 1.),
        (3, Slot::R, 740., 1.),
        (4, Slot::W, 280., 1.),
        (4, Slot::R, 500., 1.),
        (5, Slot::E, 690., 1.),
        (6, Slot::Q, 415., 1.),
        (6, Slot::R, 280., 1.),
        (7, Slot::Q, 410., 2.5),
        (7, Slot::R, 600., 1.),
        (8, Slot::R, 710., 1.),
        (9, Slot::R, 380., 1.),
    ] {
        let (mut w, a, b) = duel(seat, dist);
        change(&mut w, seat, slot.index() + 1, |s| set_amount(s, 168.));
        if matches!((seat, slot), (1 | 6 | 7, Slot::R) | (2, Slot::Q)) {
            targeted(&mut w, seat, slot, b);
        } else {
            aim(&mut w, seat, slot, dist, 0.);
            if seat == 7 && slot == Slot::Q {
                go(&mut w, ms(1250));
                aim(&mut w, seat, slot, 950., 0.);
            }
        }
        let log = hits(&mut w, a, b, 120);
        if (seat, slot) == (3, Slot::W) {
            // Tracers are sorted by impact, so the two reduced bolts can land first.
            losses(&log, &[67.2, 67.2, 168.]);
            continue;
        }
        assert_eq!(
            log.first().map(|e| e.1),
            Some(168. * scale),
            "seat {seat} {slot:?} {log:?}"
        );
    }
}

#[test]
fn empowered_attacks_apply_configured_damage_once() {
    for (seat, slot, expected) in [
        (1, Slot::Q, 251.),
        (4, Slot::Q, 251.),
        (6, Slot::W, 251.),
        (7, Slot::E, 151.),
    ] {
        let (mut w, a, b) = duel(seat, 160.);
        w.s.units[a].ad = 100.;
        w.s.heroes[seat as usize].e_charges = 2;
        change(&mut w, seat, slot.index() + 1, |s| set_amount(s, 151.));
        aim(&mut w, seat, slot, 0., 0.);
        w.s.units[a].order = Order::Attack(b);
        let log = hits(&mut w, a, b, 18);
        assert_eq!(
            log.iter().map(|x| x.1).sum::<f64>(),
            expected,
            "seat {seat} {slot:?} {log:?}"
        );
    }
}

#[test]
fn marks_use_their_own_payload_at_consumption() {
    for (seat, index, cast_slot) in [(4, 0, Slot::R), (8, 0, Slot::Q), (5, 2, Slot::W)] {
        let (mut w, a, b) = duel(seat, 300.);
        change(&mut w, seat, index, |s| set_amount(s, 123.));
        aim(&mut w, seat, cast_slot, 300., 0.);
        go(&mut w, 36);
        let hp = w.s.units[b].hp;
        let consumer = if seat == 4 { w.actor(0) } else { a };
        basic(&mut w, consumer, b);
        close(hp - w.s.units[b].hp, 133.);
        let hp = w.s.units[b].hp;
        basic(&mut w, consumer, b);
        close(hp - w.s.units[b].hp, 10.);
    }
}

#[test]
fn physical_and_magic_barriers_read_amount_and_duration() {
    for (seat, index) in [(1, 2), (7, 0), (8, 2), (9, 3)] {
        let (mut w, a, b) = duel(seat, 160.);
        change(&mut w, seat, index, |s| {
            set_amount(s, 321.);
            let e = s
                .effects
                .iter_mut()
                .find(|e| matches!(&e.basic_effects[0], BasicEffect::Shield { .. }))
                .unwrap();
            e.duration_ms = 1650;
        });
        match seat {
            1 => aim(&mut w, 1, Slot::W, 0., 0.),
            7 => {
                w.s.heroes[7].e_charges = 2;
                aim(&mut w, 7, Slot::E, 0., 0.);
                w.s.units[a].order = Order::Attack(b);
                go(&mut w, 18);
                w.s.units[a].order = Order::Idle;
            }
            8 => {
                aim(&mut w, 8, Slot::W, 1175., 0.);
                go(&mut w, 13);
            }
            9 => targeted(&mut w, 9, Slot::E, a),
            _ => unreachable!(),
        }
        let u = &w.s.units[a];
        close(u.shield + u.magic_shield, 321.);
        assert_eq!(u.magic_shield > 0., seat == 9);
        go(&mut w, 95);
        close(w.s.units[a].shield + w.s.units[a].magic_shield, 0.);
    }
}

#[test]
fn ashe_slow_focus_and_destination_use_edited_effects() {
    let (mut w, a, b) = duel(0, 200.);
    change(&mut w, 0, 0, |s| {
        let BasicEffect::ModifyStat { values, .. } = &mut s.effects[0].basic_effects[0] else {
            panic!()
        };
        *values = vec![0.12, 0.46];
    });
    basic(&mut w, a, b);
    close(w.s.units[b].slow, 0.32);
    change(&mut w, 0, 1, |s| {
        s.effects[0].stacking.as_mut().unwrap().max = 2;
        s.effects[1].duration_ms = 990;
    });
    w.s.heroes[0].focus = 2;
    assert!(w.observe(0).unwrap().me.actions.cast[0]);
    aim(&mut w, 0, Slot::Q, 0., 0.);
    assert_eq!(w.s.heroes[0].q_until, 30);
    change(&mut w, 0, 3, |s| {
        s.effects
            .iter_mut()
            .find(|e| e.triggers[0] == Trigger::OnProjectileArrival)
            .unwrap()
            .duration_ms = 990;
    });
    w.s.heroes[0].e_charges = 1;
    at_pos(&mut w, 5, 1950., 0.);
    aim(&mut w, 0, Slot::E, 1950., 0.);
    go(&mut w, 57);
    assert!(w.visible(Team::Blue, &w.s.units[b]));
    go(&mut w, 44);
    assert!(!w.visible(Team::Blue, &w.s.units[b]));
}

#[test]
fn garen_regeneration_uses_level_table() {
    let (mut w, a, _) = duel(1, 300.);
    w.s.units[a].hp = 2500.;
    let mut baseline = w.clone();
    let configure = |w: &mut World, rate: f64| {
        change(w, 1, 0, |s| {
            let BasicEffect::ModifyStat { values, .. } = &mut s.effects[0].basic_effects[0] else {
                panic!()
            };
            values[10] = rate;
        })
    };
    configure(&mut w, 8.);
    configure(&mut baseline, 2.);
    go(&mut w, 17);
    go(&mut baseline, 17);
    close(w.s.units[a].hp - baseline.s.units[a].hp, 30.);
}

#[test]
fn yi_echo_channel_wuju_and_highlander_read_their_definitions() {
    let (mut w, a, b) = duel(2, 190.);
    change(&mut w, 2, 0, |s| {
        s.effects[0].stacking.as_mut().unwrap().max = 1;
        set_amount(s, 108.);
    });
    basic(&mut w, a, b);
    basic(&mut w, a, b);
    losses(&hits(&mut w, a, b, 10), &[108.]);

    let (mut w, a, b) = duel(2, 200.);
    change(&mut w, 2, 3, |s| set_amount(s, 77.));
    aim(&mut w, 2, Slot::E, 0., 0.);
    basic(&mut w, a, b);
    close(5000. - w.s.units[b].hp, 87.);

    change(&mut w, 2, 4, |s| {
        s.effects[0].duration_ms = 660;
        let BasicEffect::ModifyStat { values, .. } = &mut s.effects[0].basic_effects[0] else {
            panic!()
        };
        values[0] = 0.23;
    });
    aim(&mut w, 2, Slot::R, 0., 0.);
    assert_eq!(w.s.heroes[2].runtime.ultimate, 20);
    close(w.s.units[a].haste, 0.23);

    let (mut w, a, _) = duel(2, 300.);
    change(&mut w, 2, 2, |s| {
        set_amount(s, 80.);
        s.effects[0].interval_ms = 198;
        s.effects[0].first_pulse_ms = Some(198);
    });
    w.s.units[a].hp = 2500.;
    aim(&mut w, 2, Slot::W, 0., 0.);
    go(&mut w, 6);
    close(w.s.units[a].hp, 2500.);
    go(&mut w, 1);
    // A constant heal explicitly has no missing-health scaling.
    close(w.s.units[a].hp, 2580.);
}

#[test]
fn ahri_and_morgana_heal_from_different_inputs() {
    let (mut w, a, _) = duel(3, 350.);
    change(&mut w, 3, 0, |s| {
        set_amount(s, 79.);
        s.effects[0].threshold = Some(1);
    });
    w.s.units[a].hp = 2400.;
    let m = creep(&mut w, Team::Red, 330., -100.);
    w.settle(vec![Impact::basic(a, m, 8000.)]).unwrap();
    close(w.s.units[a].hp, 2479.);

    let (mut w, a, b) = duel(9, 300.);
    change(&mut w, 9, 0, |s| {
        let BasicEffect::Heal {
            policy: None,
            amount,
        } = &mut s.effects[0].basic_effects[0]
        else {
            panic!()
        };
        amount.damage_dealt = 0.31;
    });
    w.s.units[a].hp = 3000.;
    aim(&mut w, 9, Slot::Q, 700., 0.);
    losses(&hits(&mut w, a, b, 15), &[80.]);
    close(w.s.units[a].hp, 3024.8);
}

#[test]
fn ezreal_speed_buff_uses_the_new_cap_and_duration() {
    let (mut w, _, _) = duel(5, 330.);
    at_pos(&mut w, 1, 500., 0.);
    at_pos(&mut w, 2, 670., 0.);
    change(&mut w, 5, 0, |s| {
        s.effects[0].duration_ms = 660;
        s.effects[0].stacking.as_mut().unwrap().max = 2;
    });
    aim(&mut w, 5, Slot::R, 1500., 0.);
    go(&mut w, 43);
    assert_eq!(w.s.heroes[5].runtime.stacks, 2);
    go(&mut w, 23);
    assert_eq!(w.s.heroes[5].runtime.stacks, 0);
}

#[test]
fn darius_penetration_changes_physical_settlement() {
    let (mut w, a, b) = duel(6, 170.);
    change(&mut w, 6, 3, |s| {
        let BasicEffect::ModifyStat { values, .. } = &mut s.effects[0].basic_effects[0] else {
            panic!()
        };
        values[0] = 0.5;
    });
    w.s.units[b].armor = 100.;
    w.settle(vec![Impact::basic(a, b, 150.)]).unwrap();
    close(w.s.units[b].hp, 4900.);
}

#[test]
fn vi_third_hit_and_both_buffs_are_independently_configurable() {
    let (mut w, a, b) = duel(7, 170.);
    change(&mut w, 7, 2, |s| {
        s.effects[0].stacking.as_mut().unwrap().max = 2;
        s.effects[2].duration_ms = 990;
        s.effects[3].duration_ms = 1980;
        let BasicEffect::Damage { amount, .. } = &mut s.effects[1].basic_effects[0] else {
            panic!()
        };
        amount.max_hp_by_rank[0] = 0.1;
    });
    basic(&mut w, a, b);
    basic(&mut w, a, b);
    close(w.s.units[b].hp, 4480.);
    assert_eq!(w.s.units[b].shred_until, 30);
    assert_eq!(w.s.heroes[7].runtime.expires, 60);
}

#[test]
fn channel_healing_reads_missing_health_multiplier() {
    let (mut w, a, _) = duel(2, 300.);
    change(&mut w, 2, 2, |s| {
        let BasicEffect::Heal {
            policy: None,
            amount,
        } = &mut s.effects[0].basic_effects[0]
        else {
            panic!()
        };
        amount.missing_hp_multiplier = 0.4;
        s.effects[0].first_pulse_ms = Some(198);
    });
    w.s.units[a].hp = 2500.;
    aim(&mut w, 2, Slot::W, 0., 0.);
    go(&mut w, 7);
    close(w.s.units[a].hp, 2518.);
}

#[test]
fn spin_recast_has_one_boundary_for_observation_and_execution() {
    let (mut w, _, _) = duel(1, 500.);
    change(&mut w, 1, 3, |s| {
        s.stats.get_mut("recast").unwrap()[0] = 0.33
    });
    aim(&mut w, 1, Slot::E, 0., 0.);
    go(&mut w, 9);
    assert!(!w.observe(1).unwrap().me.actions.cast[2]);
    assert_eq!(point(&mut w, 1, Slot::E, 0., 0.), Err(Reject::Cooldown));
    go(&mut w, 1);
    assert!(w.observe(1).unwrap().me.actions.cast[2]);
    aim(&mut w, 1, Slot::E, 0., 0.);
    assert!(w.s.heroes[1].spin.is_none());
}

#[test]
fn definition_rejects_unavailable_inputs_and_unused_rules() {
    for case in 0..12 {
        let mut c = read_catalog(PACK).unwrap();
        match case {
            0 => {
                let e = &mut spell(&mut c, "ashe", 1).effects[2];
                let BasicEffect::Damage { amount, .. } = &mut e.basic_effects[0] else {
                    panic!()
                };
                amount.by_rank = vec![15.];
            }
            1 => {
                let e = &mut spell(&mut c, "garen", 2).effects[1];
                let BasicEffect::Shield { amount, .. } = &mut e.basic_effects[0] else {
                    panic!()
                };
                amount.owner_max_hp = 0.1;
            }
            2 => {
                let e = &mut spell(&mut c, "lux", 0).effects[0];
                let BasicEffect::Damage { amount, .. } = &mut e.basic_effects[0] else {
                    panic!()
                };
                amount.bonus_ad = 0.1;
            }
            3 => {
                let e = &mut spell(&mut c, "ashe", 3).effects[0];
                e.duration_ms = 0;
                e.duration_by_rank_ms = vec![1000; 5];
            }
            4 => {
                spell(&mut c, "masteryi", 2)
                    .stats
                    .insert("heal".into(), vec![80.]);
            }
            5 => {
                let s = spell(&mut c, "vi", 2);
                s.effects[0].stacking.as_mut().unwrap().max = 1;
            }
            6 => spell(&mut c, "lux", 1).projectile_mut().unwrap().mode = FlightMode::Ground,
            7 => spell(&mut c, "garen", 2).effects[2].target = definitions::Recipient::EnemyHero,
            8 => {
                let e = &mut spell(&mut c, "darius", 3).effects[0];
                let BasicEffect::ModifyStat { values, .. } = &mut e.basic_effects[0] else {
                    panic!()
                };
                *values = vec![1.5];
            }
            9 => {
                let defs = &mut spell(&mut c, "lux", 1).effects;
                let mut more: EffectDefinition =
                    serde_json::from_value(serde_json::to_value(&defs[1]).unwrap()).unwrap();
                more.key = "second_root".into();
                defs.push(more);
            }
            10 => {
                let s = spell(&mut c, "garen", 0);
                s.cd[0] = 0.;
            }
            _ => {
                let e = &mut spell(&mut c, "ezreal", 4).effects[1];
                let BasicEffect::Damage { amount, .. } = &mut e.basic_effects[0] else {
                    panic!()
                };
                amount.by_rank = vec![100., 200.];
            }
        }
        assert!(!c.valid(), "accepted invalid binding {case}");
    }
}

#[test]
fn spell_schema_does_not_ignore_legacy_school_or_unknown_fields() {
    let mut c = read_catalog(PACK).unwrap();
    let row = serde_json::to_value(spell(&mut c, "lux", 1)).unwrap();
    for path in [
        "/effects/2/basic_effects/0/SendProjectile",
        "/effects/0",
        "/effects/0/basic_effects/0/Damage/amount",
        "",
    ] {
        let mut changed = row.clone();
        changed.pointer_mut(path).unwrap()["school"] = serde_json::json!("True");
        assert!(
            serde_json::from_value::<SpellDefinition>(changed).is_err(),
            "accepted extra field at {path}"
        );
    }
}

#[test]
fn repeated_trigger_names_resolve_by_action_even_after_reordering() {
    for (seat, index, slot) in [
        (1, 2, Slot::W),
        (7, 1, Slot::Q),
        (7, 2, Slot::W),
        (8, 1, Slot::Q),
    ] {
        let (mut w, a, b) = duel(seat, 230.);
        let mut other = w.clone();
        change(&mut other, seat, index, |s| s.effects.reverse());
        for world in [&mut w, &mut other] {
            if seat == 7 && slot == Slot::W {
                for _ in 0..3 {
                    basic(world, a, b);
                }
            } else {
                aim(world, seat, slot, 500., 0.);
                if seat == 7 {
                    go(world, ms(1250));
                    aim(world, seat, slot, 950., 0.);
                }
            }
            go(world, 24);
        }
        // V3 RuleIds are indices local to a compiled table. Translate the
        // surviving flight's producer by key before comparing two different
        // packs. No other byte in the entire state may differ.
        let mut canonical = other.s.clone();
        for (id, f) in canonical.magic.flights.iter_mut() {
            let old = w.s.magic.flights.get(id).expect("same flight identity");
            let key = |x: &crate::spellbook::Flight, rules: &Rules| {
                x.spell
                    .producer
                    .map(|i| x.spell.read(rules).effects[i as usize].key.clone())
            };
            assert_eq!(key(old, &w.rules), key(f, &other.rules));
            f.spell.producer = old.spell.producer;
        }
        assert!(
            bincode::serialize(&w.s).unwrap() == bincode::serialize(&canonical).unwrap(),
            "seat {seat} {slot:?}"
        );
    }
}

#[test]
fn critical_frost_decays_from_configured_multiplier_and_preserves_the_deadline() {
    // Keep movement above the soft cap floor and turn off unrelated modifiers.
    let (mut w, a, b) = duel(0, 200.);
    w.s.heroes[0].level = 1;
    w.s.units[b].ms = 400.;
    let strike = |w: &mut World| {
        let mut hit = Impact::basic(a, b, 10.);
        hit.critical = true;
        w.settle(vec![hit]).unwrap();
    };
    strike(&mut w);
    close(w.s.units[b].moving_speed(0), 240.); // 20% x 2, even with 31 ticks for 1 s
    let restored = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    for tick in [0, 1, 10, 29, 30, 31, 32] {
        close(
            restored.s.units[b].moving_speed(tick),
            w.s.units[b].moving_speed(tick),
        );
    }

    let (mut w, a, b) = duel(0, 200.);
    w.s.heroes[0].level = 1;
    w.s.units[b].ms = 400.;
    change(&mut w, 0, 0, |s| {
        s.effects[1].duration_ms = 660;
        s.effects[1].basic_effects[0] = BasicEffect::ModifyStat {
            stat: StatChange::CriticalSlowMultiplier,
            values: vec![1.5],
            scaling: None,
        };
    });
    strike(&mut w);
    close(w.s.units[b].moving_speed(0), 280.);
    go(&mut w, 10);
    close(w.s.units[b].moving_speed(10), 300.);
    basic(&mut w, a, b); // refresh frost, keep the remaining boost, don't restart it
    close(w.s.units[b].moving_speed(10), 300.);
    go(&mut w, 10);
    close(w.s.units[b].moving_speed(20), 320.);
    assert_eq!(w.s.units[b].slow_until, 10 + sec(2));
}

#[test]
fn stronger_slow_takes_over_as_the_boost_fades() {
    let (mut w, a, b) = duel(0, 220.);
    let other = w.actor(1);
    let u = &mut w.s.units[b];
    u.ms = 400.;
    w.s.effects.slow(
        b,
        u,
        a,
        0,
        0.2,
        60,
        SlowCurve::Amplified {
            until: 20,
            ticks: 20,
            multiplier: 2.,
        },
    );
    w.s.effects
        .slow(b, u, other, 0, 0.3, 30, SlowCurve::Constant);
    close(u.moving_speed(0), 240.);
    go(&mut w, 14);
    close(w.s.units[b].moving_speed(14), 280.);
    go(&mut w, 17);
    close(w.s.units[b].moving_speed(31), 320.);
    go(&mut w, 30);
    close(w.s.units[b].moving_speed(61), 400.);
}

#[test]
fn authored_effects_round_trip_and_reject_wrong_events_individually() {
    let catalog = read_catalog(PACK).unwrap();
    for kit in &catalog.kits {
        for (slot, def) in kit.spells.iter().enumerate() {
            let mut spell: SpellDefinition =
                serde_json::from_value(serde_json::to_value(def).unwrap()).unwrap();
            assert!(spell.valid(&kit.key, slot));
            assert_eq!(
                bincode::serialize(&spell).unwrap(),
                bincode::serialize(def).unwrap()
            );
            for index in 0..spell.effects.len() {
                let previous =
                    std::mem::replace(&mut spell.effects[index].triggers[0], Trigger::OnUse);
                assert!(
                    !spell.valid(&kit.key, slot),
                    "unexpected item trigger accepted on {} {}",
                    def.name,
                    spell.effects[index].key
                );
                spell.effects[index].triggers[0] = previous;
            }
        }
    }
}

#[test]
fn attack_buff_ranked_haste_and_silence_have_separate_clocks() {
    let (mut w, a, b) = duel(1, 140.);
    change(&mut w, 1, 1, |s| {
        for effect in &mut s.effects {
            match effect.triggers[0] {
                Trigger::OnRelease => effect.duration_by_rank_ms = vec![165, 330, 495, 660, 825],
                Trigger::OnEmpoweredHit => effect.duration_ms = 990,
                Trigger::OnNextAttack => effect.duration_ms = 3300,
                unexpected => panic!("unrecognized trigger {unexpected:?}"),
            }
        }
    });
    w.s.heroes[1].rank[0] = 4;
    aim(&mut w, 1, Slot::Q, 0., 0.);
    assert_eq!(w.s.units[a].haste_until, 20);
    assert_eq!(w.s.heroes[1].q_until, 100);
    go(&mut w, 21);
    assert_eq!(w.s.units[a].haste_until, 0);
    w.s.units[a].order = Order::Attack(b);
    let log = hits(&mut w, a, b, 18);
    assert_eq!(log.len(), 1);
    assert_eq!(w.s.units[b].silence, log[0].0 + 30);
}

#[test]
fn snapshots_reject_prior_layout_and_invalid_slow_cache() {
    let (mut w, _, b) = duel(0, 220.);
    let mut previous = w.snapshot().unwrap();
    assert_eq!(&previous[..4], b"LS14");
    previous[..4].copy_from_slice(b"LS11");
    assert!(matches!(
        World::restore(w.route(), &previous),
        Err(Reject::InvalidSnapshot)
    ));
    w.s.units[b].slow_curve = SlowCurve::Amplified {
        until: 5,
        ticks: 0,
        multiplier: 2.,
    };
    assert!(matches!(
        World::restore(w.route(), &w.snapshot().unwrap()),
        Err(Reject::InvalidSnapshot)
    ));
}
