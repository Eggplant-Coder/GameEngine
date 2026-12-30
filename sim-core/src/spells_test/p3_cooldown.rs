use super::{
    p3_candidates::{cast, full, order, reload},
    p3_r::learn_form,
    v3_scenarios::submitted,
    *,
};

#[test]
fn nondefault_start_is_serialized_and_old_pack_is_rejected() {
    assert_eq!(
        u32::from_le_bytes(PACK[4..8].try_into().unwrap()),
        crate::catalog::PACK_VERSION
    );
    let mut old = PACK.to_vec();
    old[4..8].copy_from_slice(&15u32.to_le_bytes());
    assert!(matches!(read_catalog(&old), Err(Reject::WrongVersion)));
    for (slot, mode) in [(Slot::W, "OnRelease"), (Slot::Q, "OnEffectEnd")] {
        let mut a =
            serde_json::to_value(&submitted(Champion::Nasus).spells[1 + slot.index()]).unwrap();
        a["cooldown_start"] = mode.into();
        let d: Ability = serde_json::from_value(a).unwrap();
        let rebuilt: Ability = bincode::deserialize(&bincode::serialize(&d).unwrap()).unwrap();
        assert_eq!(
            serde_json::to_value(rebuilt).unwrap()["cooldown_start"],
            mode
        );
    }
}

#[test]
fn release_policy_starts_at_release_not_at_input() {
    let mut w = full(&[(0, Champion::Nasus)]);
    let def = std::sync::Arc::get_mut(&mut w.rules)
        .unwrap()
        .test_spell_mut(Champion::Nasus, Slot::W);
    let mut data = serde_json::to_value(&*def).unwrap();
    data["cooldown_start"] = "OnRelease".into();
    *def = serde_json::from_value(data).unwrap();
    def.index = Some(Box::new(graph::EventIndex::build(def)));
    let v = at_pos(&mut w, 5, -2000., -440.);
    order(&mut w, 0, CommandKind::Learn(Slot::W));
    cast(&mut w, 0, Slot::W, Some(v));
    go(&mut w, ms(250));
    assert_eq!(w.s.heroes[0].ready[1], 0);
    go(&mut w, 1);
    assert_eq!(w.s.heroes[0].ready[1], ms(250) + sec(15));
}

#[test]
fn active_q_deadlines_are_never_scaled_twice_or_extended() {
    for remaining in [0, 1, 2, 3, 119, 200] {
        let mut w = full(&[(0, Champion::Nasus)]);
        learn_form(&mut w, 0);
        let release = ms(200);
        w.s.heroes[0].ready[0] = release + remaining;
        cast(&mut w, 0, Slot::R, None);
        go(&mut w, release);
        let mut copy = reload(&w);
        for g in [&mut w, &mut copy] {
            go(g, 1);
            assert_eq!(g.s.heroes[0].ready[0], release + remaining.div_ceil(2));
        }
        assert_eq!(w.hash(), copy.hash());
    }
}

const HELD: [(Champion, Slot); 7] = [
    (Champion::Kassadin, Slot::W),
    (Champion::Nasus, Slot::Q),
    (Champion::Blitzcrank, Slot::E),
    (Champion::Gragas, Slot::W),
    (Champion::ChoGath, Slot::E),
    (Champion::XinZhao, Slot::Q),
    (Champion::Jax, Slot::W),
];

#[test]
fn strike_and_form_released_on_the_same_tick_get_one_reduction() {
    let mut w = full(&[(0, Champion::Nasus)]);
    learn_form(&mut w, 0);
    let b = at_pos(&mut w, 5, -2200., -440.);
    cast(&mut w, 0, Slot::Q, None);
    order(&mut w, 0, CommandKind::Attack(b));
    go(&mut w, 1);
    let contact = w.s.units[w.actor(0)].swing.unwrap().finish;
    let wait = contact - ms(200) - w.tick();
    go(&mut w, wait);
    cast(&mut w, 0, Slot::R, None);
    go(&mut w, ms(200));
    let mut copy = reload(&w);
    for g in [&mut w, &mut copy] {
        go(g, 1);
        assert!(g.s.heroes[0].runtime.form.is_some());
        assert!(g.s.heroes[0].runtime.empowered.is_none());
        assert_eq!(g.s.heroes[0].ready[0], contact + 114);
    }
    assert_eq!(w.hash(), copy.hash());
}

#[test]
fn inactive_running_policy_preserves_old_deadline_but_scales_new_cooldowns() {
    let mut w = full(&[(0, Champion::Nasus)]);
    let d = std::sync::Arc::get_mut(&mut w.rules)
        .unwrap()
        .test_spell_mut(Champion::Nasus, Slot::R);
    d.cooldown_modifier.as_mut().unwrap().apply_to_running = false;
    learn_form(&mut w, 0);
    w.s.heroes[0].ready[0] = 61;
    cast(&mut w, 0, Slot::R, None);
    go(&mut w, 61);
    assert_eq!(w.s.heroes[0].ready[0], 61);
    cast(&mut w, 0, Slot::Q, None);
    go(&mut w, ms(10000) + 1);
    assert_eq!(w.s.heroes[0].ready[0], 61 + ms(10000) + 114);
}

#[test]
fn excluded_or_immune_target_keeps_the_charge_and_its_clock_pending() {
    for (c, s) in [
        (Champion::Blitzcrank, Slot::E),
        (Champion::ChoGath, Slot::E),
    ] {
        let mut w = armed(c, s);
        let a = w.actor(0);
        let b = w.actor(5);
        let id = if c == Champion::ChoGath {
            let mut tower = state::Unit::blank(Kind::Turret, Team::Red, Point::new(120., 0.), 88);
            tower.hp = 3000.;
            tower.max_hp = 3000.;
            w.s.units.insert(tower)
        } else {
            w.s.units[b].immune_until = 10;
            b
        };
        let mut h = Impact::basic(a, id, 20.);
        let mut hits = vec![];
        w.enhanced_basic(&mut h, &mut hits);
        hits.push(h);
        w.settle(hits).unwrap();
        let hero = &w.s.heroes[0];
        assert!(hero.runtime.empowered.is_some());
        assert_eq!(hero.runtime.empowered_used, 0);
        assert_eq!(hero.ready[s.index()], 0);
        assert_eq!(point(&mut w, 0, s, 0., 0.), Err(Reject::Cooldown));
    }
}

#[test]
fn death_terminates_both_pending_clocks_and_an_interrupted_channel() {
    for c in [Champion::Gragas, Champion::Jax] {
        let mut w = full(&[(0, c)]);
        order(&mut w, 0, CommandKind::Learn(Slot::W));
        cast(&mut w, 0, Slot::W, None);
        if c == Champion::Jax {
            w.grant(0, 0., w.rules.general.xp_start);
            order(&mut w, 0, CommandKind::Learn(Slot::E));
            cast(&mut w, 0, Slot::E, None);
        }
        go(&mut w, 5);
        let old = w.actor(0);
        w.settle(vec![Impact::spell(
            w.actor(5),
            old,
            50000.,
            DamageType::True,
        )])
        .unwrap();
        let h = &w.s.heroes[0];
        assert_eq!(
            h.ready[1],
            5 + w.rules.spell(c, Slot::W).unwrap().cooldown(1)
        );
        if c == Champion::Jax {
            assert_eq!(h.ready[2], 5 + sec(17));
        }
        assert!(
            h.runtime.empowered.is_none()
                && h.runtime.phase.is_none()
                && h.runtime.defense.is_none()
        );
        assert_eq!(w.hash(), reload(&w).hash());
    }
}

#[test]
fn nasus_q_requires_a_bound_effect_and_no_fixed_legacy_timer() {
    let mut q = submitted(Champion::Nasus).spells[1].clone();
    assert!(q.stats.is_empty());
    q.cooldown_start = CooldownStartPolicy::Cast;
    assert!(!q.valid("nasus", 1));
    q.cooldown_start = CooldownStartPolicy::EffectEnd;
    q.effects.push(q.effects[0].clone());
    assert!(q.validate_phases().is_err());
}

fn armed(c: Champion, s: Slot) -> World {
    let mut w = full(&[(0, c)]);
    at_pos(&mut w, 0, 0., 0.);
    at_pos(&mut w, 5, 175., 0.);
    order(&mut w, 0, CommandKind::Learn(s));
    cast(&mut w, 0, s, None);
    go(&mut w, 1);
    if c == Champion::Gragas {
        go(&mut w, ms(750));
    }
    assert!(w.s.heroes[0].runtime.empowered.is_some(), "{c:?}");
    w
}

#[test]
fn all_deferred_definitions_round_trip_and_reject_conflicting_owners() {
    let mut data: Vec<Kit> =
        bincode::deserialize(include_bytes!(concat!(env!("OUT_DIR"), "/reserve.ldb"))).unwrap();
    data.extend(read_catalog(PACK).unwrap().kits);
    let mut n = 0;
    for kit in &data {
        for (i, d) in kit.spells.iter().enumerate() {
            let doc = serde_json::to_value(d).unwrap();
            assert!(!d.stats.contains_key("cd_starts_post_effect"));
            if doc["cooldown_start"] == "OnEffectEnd" {
                n += 1;
                assert!(i > 0);
                assert!(
                    HELD.iter()
                        .any(|(c, s)| c.key() == kit.key && s.index() + 1 == i)
                        || (kit.key == "jax" && i == 3)
                );
            }
        }
    }
    assert_eq!(n, 8);
    let mut plain = serde_json::to_value(&submitted(Champion::Nasus).spells[2]).unwrap();
    for mode in ["OnEffectEnd", "OnRelease", "OnCast"] {
        plain["cooldown_start"] = mode.into();
        let d: Ability = serde_json::from_value(plain.clone()).unwrap();
        assert_eq!(d.valid("nasus", 2), mode != "OnEffectEnd");
    }
}

#[test]
fn seven_empowers_hold_until_timeout_including_after_restore() {
    for (c, s) in HELD {
        let mut w = armed(c, s);
        let h = &w.s.heroes[0];
        let end = h.runtime.empowered.unwrap().1;
        let cd = w.rules.spell(c, s).unwrap().cooldown(1);
        assert!(h.ready[s.index()] <= w.tick(), "{c:?}");
        assert!(!w.actions(0).cast[s.index()]);
        let wait = end - w.tick();
        go(&mut w, wait);
        let mut copy = reload(&w);
        for g in [&mut w, &mut copy] {
            go(g, 1);
            assert_eq!(g.s.heroes[0].ready[s.index()], end + cd, "{c:?}");
            assert!(g.s.heroes[0].runtime.empowered.is_none());
        }
        assert_eq!(w.hash(), copy.hash());
    }
}

#[test]
fn seven_empowers_commit_on_the_actual_last_attack() {
    for (c, s) in HELD {
        let mut w = armed(c, s);
        let victim = w.actor(5);
        let swings = if matches!(c, Champion::ChoGath | Champion::XinZhao) {
            3
        } else {
            1
        };
        let cd = w.rules.spell(c, s).unwrap().cooldown(1);
        order(&mut w, 0, CommandKind::Attack(victim));
        let mut count = 0;
        for _ in 0..180 {
            let t = w.tick();
            go(&mut w, 1);
            if w.trace().iter().any(|e| {
                e.target == victim
                    && e.context
                        .is_some_and(|ctx| ctx.tag == combat::AttackTag::Basic)
            }) {
                count += 1;
                let ready = w.s.heroes[0].ready[s.index()];
                if count == swings {
                    assert_eq!(ready, t + cd, "{c:?}");
                    assert!(w.s.heroes[0].runtime.empowered.is_none());
                    break;
                }
                assert!(ready <= t, "{c:?}");
            }
        }
        assert_eq!(count, swings, "{c:?}");
    }
}

#[test]
fn nasus_q_inherits_current_attack_speed_instead_of_a_fixed_timer() {
    let mut ticks = vec![];
    for item in [false, true] {
        let mut w = armed(Champion::Nasus, Slot::Q);
        let a = w.actor(0);
        if item {
            w.s.heroes[0].items[0] = 1042;
            w.s.heroes[0].items[1] = 1042;
            w.s.heroes[0].items[2] = 1042;
            w.refresh_stats(0);
        }
        let v = w.actor(5);
        let start = w.tick();
        order(&mut w, 0, CommandKind::Attack(v));
        go(&mut w, 1);
        let u = &w.s.units[a];
        let actual = u.swing.unwrap().finish - start;
        assert_eq!(actual, at(u.windup));
        ticks.push(actual);
    }
    assert!(ticks[0] > ticks[1], "{ticks:?}");
}

#[test]
fn r_expiry_leaves_the_short_deadline_alone() {
    let mut w = full(&[(0, Champion::Nasus)]);
    learn_form(&mut w, 0);
    let v = at_pos(&mut w, 5, -2200., -440.);
    cast(&mut w, 0, Slot::R, None);
    go(&mut w, 420);
    cast(&mut w, 0, Slot::Q, None);
    order(&mut w, 0, CommandKind::Attack(v));
    go(&mut w, 1);
    let used = w.s.units[w.actor(0)].swing.unwrap().finish;
    go(&mut w, 43);
    assert!(w.s.heroes[0].runtime.form.is_none());
    assert_eq!(w.s.heroes[0].ready[0], used + 114);
}

#[test]
fn pending_attack_and_defense_have_independent_deadlines() {
    for manual in [false, true] {
        let mut w = armed(Champion::Jax, Slot::W);
        let xp = w.rules.general.xp_start;
        w.grant(0, 0., xp);
        order(&mut w, 0, CommandKind::Learn(Slot::E));
        let start = w.tick();
        cast(&mut w, 0, Slot::E, None);
        go(&mut w, ms(1000));
        assert_eq!(w.s.heroes[0].ready[2], 0);
        assert!(w.actions(0).cast[2]);
        let end = if manual {
            cast(&mut w, 0, Slot::E, None);
            w.tick()
        } else {
            start + ms(2000)
        };
        let wait = end + 1 - w.tick();
        go(&mut w, wait);
        let h = &w.s.heroes[0];
        assert_eq!(h.ready[2], end + sec(17));
        assert_eq!(h.ready[1], 0);
        assert!(h.runtime.empowered.is_some());
        let v = w.actor(5);
        order(&mut w, 0, CommandKind::Attack(v));
        go(&mut w, 1);
        let t = w.s.units[w.actor(0)].swing.unwrap().finish;
        go(&mut w, 20);
        assert_eq!(w.s.heroes[0].ready[1], t + sec(7));
        assert_eq!(w.s.heroes[0].ready[2], end + sec(17));
    }
}

#[test]
fn interrupted_drink_never_grants_an_empower_or_a_free_recast() {
    let mut w = full(&[(0, Champion::Gragas)]);
    order(&mut w, 0, CommandKind::Learn(Slot::W));
    cast(&mut w, 0, Slot::W, None);
    go(&mut w, 6);
    let a = w.actor(0);
    w.s.units[a].stunned = 11;
    go(&mut w, 1);
    assert!(w.s.heroes[0].runtime.phase.is_none() && w.s.heroes[0].runtime.empowered.is_none());
    assert_eq!(w.s.heroes[0].ready[1], 6 + sec(5));
}

#[test]
fn released_time_uses_current_haste_and_rounds_once() {
    let mut w = armed(Champion::Nasus, Slot::Q);
    w.s.heroes[0].buffs.blue = w.tick() + 200;
    let v = w.actor(5);
    let haste = w.rules.jungle.blue_haste[0];
    assert!(haste > 0.);
    order(&mut w, 0, CommandKind::Attack(v));
    go(&mut w, 1);
    let t = w.s.units[w.actor(0)].swing.unwrap().finish;
    go(&mut w, 14);
    assert_eq!(w.s.heroes[0].ready[0], t + at(7.5 * 100. / (100. + haste)));
}
