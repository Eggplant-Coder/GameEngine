use super::v3_scenarios::scene;
use super::*;
#[test]
fn omitted_first_pulse_waits_one_period_while_explicit_zero_fires_at_start() {
    let kit = super::v3_scenarios::submitted(Champion::Nasus);
    let s = &kit.spells[3];
    let mut a = s.area().unwrap().clone();
    a.first_pulse_ms = None;
    let start = 19;
    let mut clock = a.pulses(start, s).unwrap();
    assert_eq!(clock.next(), start + ms(1000));
    assert!(clock.pop(start).is_none());
    a.first_pulse_ms = Some(0);
    assert_eq!(a.pulses(start, s).unwrap().pop(start), Some(start));
    a.first_pulse_ms = Some(a.duration_ms);
    assert!(a.valid(true));
    a.first_pulse_ms = Some(a.duration_ms + 1);
    assert!(!a.valid(true));
}

#[test]
fn default_pulse_is_due_even_when_period_equals_lifetime() {
    let kit = super::v3_scenarios::submitted(Champion::Nasus);
    let s = &kit.spells[3];
    let mut a = s.area().unwrap().clone();
    a.duration_ms = a.interval_ms;
    a.first_pulse_ms = None;
    assert!(a.valid(true));
    let mut clock = a.pulses(7, s).unwrap();
    let when = 7 + ms(a.duration_ms);
    assert!(clock.pop(when - 1).is_none());
    assert_eq!(clock.pop(when), Some(when));
    assert!(clock.pop(when).is_none());
    assert!(clock.pop(when + ms(1000)).is_none());
}
#[test]
fn an_area_cannot_have_two_clocks_or_two_owners_of_expiry() {
    let k = super::v3_scenarios::submitted(Champion::Amumu);
    let mut a = serde_json::to_value(&k.spells[2]).unwrap();
    assert_eq!(a["toggle"], true);
    let zone = &mut a["effects"][0]["basic_effects"][0]["CreateArea"];
    zone["duration_ms"] = serde_json::json!(5000);
    assert!(!serde_json::from_value::<Ability>(a).is_ok_and(|s| s.validate_phases().is_ok()));
}

#[test]
fn toggle_pays_once_per_owner_follows_teleport_and_closes_before_due_contact() {
    for count in [0u8, 1, 2] {
        let mut w = scene(Champion::Amumu);
        let owner = w.actor(0);
        for k in 0..count {
            at_pos(&mut w, 5 + k, 200., 0.);
        }
        aim(&mut w, 0, Slot::W, 0., 0.);
        let m = w.s.heroes[0].mana;
        go(&mut w, 1);
        assert_eq!(
            w.trace().iter().filter(|h| h.source == owner).count(),
            count as usize
        );
        assert!((m - w.s.heroes[0].mana - 8. * DT).abs() < 1e-7);
        assert_eq!(w.s.magic.areas.len(), 1);
        go(&mut w, ms(500));
        assert_eq!(
            w.trace().iter().filter(|h| h.source == owner).count(),
            count as usize
        );
        at_pos(&mut w, 0, 1200., 0.);
        let next = at_pos(&mut w, 8, 1300., 0.);
        assert_eq!(w.observe(0).unwrap().areas[0].center.x, 1200.);
        let wait = ms(1000) + 1 - w.tick();
        go(&mut w, wait);
        assert_eq!(w.trace().iter().filter(|h| h.target == next).count(), 1);
        let n = ms(1500) - w.tick();
        go(&mut w, n);
        let mut copy =
            World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()).unwrap();
        for g in [&mut w, &mut copy] {
            aim(g, 0, Slot::W, 0., 0.);
            go(g, 1);
            assert_eq!(
                g.s.heroes[0].runtime.last_toggle_end.unwrap().1,
                fields::ToggleEnd::Manual
            );
            assert!(g.s.magic.areas.is_empty());
            assert!(!g.trace().iter().any(|h| h.source == owner));
            aim(g, 0, Slot::W, 0., 0.);
            g.s.heroes[0].mana = 0.;
            go(g, 1);
            assert_eq!(
                g.s.heroes[0].runtime.last_toggle_end.unwrap().1,
                fields::ToggleEnd::InsufficientMana
            );
            assert!(g.s.magic.areas.is_empty());
        }
        assert_eq!(w.hash(), copy.hash());
    }
}
#[test]
fn follow_owner_duration_is_shared_and_old_life_releases_form() {
    let mut w = scene(Champion::Nasus);
    let id = w.actor(0);
    let old = w.s.units[id].max_hp;
    aim(&mut w, 0, Slot::R, 0., 0.);
    go(&mut w, ms(200) + 1);
    let f = w.observe(0).unwrap().areas[0];
    assert_eq!(f.until, ms(200) + ms(15000));
    assert_eq!(f.radius, 424.);
    assert_eq!(w.s.units[id].max_hp, old + 300.);
    let before = w.s.heroes[0].ready[3];
    w.refresh_stats(0);
    assert_eq!(w.s.heroes[0].ready[3], before);
    w.s.units[id].life += 1;
    go(&mut w, 1);
    assert!(w.s.magic.areas.is_empty());
    assert_eq!(w.s.units[id].max_hp, old);
}

#[test]
fn restore_rejects_wrong_field_owner_and_duplicate_source() {
    for duplicate in [false, true] {
        let mut w = scene(Champion::Amumu);
        aim(&mut w, 0, Slot::W, 0., 0.);
        go(&mut w, 1);
        if duplicate {
            w.s.magic.areas.push(w.s.magic.areas[0]);
        } else {
            w.s.heroes[0].runtime.toggle.as_mut().unwrap().owner = w.actor(1);
        }
        assert!(matches!(
            World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()),
            Err(Reject::InvalidSnapshot)
        ));
    }
}
#[test]
fn distinct_owners_have_independent_areas_and_close_on_only_their_own_life() {
    let mut w = scene(Champion::Amumu);
    for seat in 0..5 {
        let hero = &mut w.s.heroes[seat];
        hero.champion = Champion::Amumu;
        hero.rank[1] = 1;
        w.refresh_stats(seat);
        w.s.heroes[seat].mana = w.s.heroes[seat].max_mana;
        at_pos(&mut w, seat as u8, 0., 0.);
        aim(&mut w, seat as u8, Slot::W, 0., 0.);
    }
    let target = at_pos(&mut w, 5, 130., 0.);
    go(&mut w, ms(500) + 1);
    assert_eq!(w.trace().iter().filter(|e| e.target == target).count(), 5);
    let wait = ms(1000) - w.tick();
    go(&mut w, wait);
    aim(&mut w, 1, Slot::W, 0., 0.);
    assert_eq!(w.s.magic.areas.len(), 4);
    let old = w.actor(3);
    w.s.units[old].life += 1;
    go(&mut w, 1);
    assert_eq!(w.trace().iter().filter(|e| e.target == target).count(), 3);
    assert_eq!(w.s.magic.areas.len(), 3);
}
#[test]
fn dash_mask_and_cast_agree_and_dont_disable_the_follow_movement() {
    let mut w = scene(Champion::Amumu);
    at_pos(&mut w, 5, 650., 0.);
    aim(&mut w, 0, Slot::Q, 900., 0.);
    for _ in 0..40 {
        if w.s.heroes[0].runtime.dash.is_some() {
            break;
        }
        go(&mut w, 1)
    }
    assert!(w.s.heroes[0].runtime.dash.is_some());
    let mask = w.actions(0);
    assert!(!mask.attack && !mask.locomotion && mask.cast[1] && !mask.cast[2]);
    assert_eq!(point(&mut w, 0, Slot::E, 0., 0.), Err(Reject::Disabled));
    aim(&mut w, 0, Slot::W, 0., 0.);
    go(&mut w, 20);
    assert!(w.s.units[w.actor(0)].pos.x > 450.);
    assert!(w.s.heroes[0].runtime.toggle.is_some());
}

#[test]
fn size_then_damage_and_cooldown_are_independent_of_rule_order() {
    for reverse in [false, true] {
        let mut w = scene(Champion::Nasus);
        if reverse {
            let a = std::sync::Arc::get_mut(&mut w.rules)
                .unwrap()
                .test_spell_mut(Champion::Nasus, Slot::R);
            let mut kit = super::v3_scenarios::submitted(Champion::Nasus);
            kit.spells[4].effects.swap(0, 1);
            kit.index_spells().unwrap();
            *a = kit.spells[4].clone();
        }
        let hero = w.actor(0);
        let enemy = at_pos(&mut w, 5, 200., 0.);
        let v = &mut w.s.units[enemy];
        v.hp = 30000.;
        v.max_hp = 30000.;
        v.mr = 0.;
        aim(&mut w, 0, Slot::R, 0., 0.);
        go(&mut w, ms(200) + ms(500) + 1);
        let form = w.s.heroes[0].runtime.form.unwrap();
        let base = w.rules.spell(Champion::Nasus, Slot::Q).unwrap().cooldown(1);
        let victim = w
            .trace()
            .iter()
            .find(|e| e.target == enemy && e.source == hero)
            .unwrap();
        assert_eq!(victim.loss, 120.);
        let mut copy =
            World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()).unwrap();
        for g in [&mut w, &mut copy] {
            aim(g, 0, Slot::Q, 0., 0.);
            assert!(g.s.heroes[0].ready[0] <= g.tick());
            let left = form.until - g.tick() + 1;
            go(g, left);
            assert!(g.s.heroes[0].runtime.form.is_none());
            assert!(g.s.magic.areas.is_empty());
            aim(g, 0, Slot::Q, 0., 0.);
            assert!(g.s.heroes[0].ready[0] <= g.tick());
            let end = g.s.heroes[0].runtime.empowered.unwrap().1;
            let wait = end + 1 - g.tick();
            go(g, wait);
            assert_eq!(g.s.heroes[0].ready[0], end + base);
        }
        assert_eq!(copy.hash(), w.hash());
    }
}

#[test]
fn upkeep_is_idempotent_and_toggle_is_not_a_spellblade_cast() {
    let mut w = scene(Champion::Amumu);
    w.s.heroes[0].items[0] = 3057;
    w.refresh_stats(0);
    assert!(w.s.heroes[0].gear.blade > 0.);
    aim(&mut w, 0, Slot::W, 0., 0.);
    assert_eq!(w.s.heroes[0].gear.charged, 0);
    let before = w.s.heroes[0].mana;
    w.pay_toggles();
    w.pay_toggles();
    assert!((before - w.s.heroes[0].mana - 8. * DT).abs() < 1e-8);
}
#[test]
fn lethal_damage_closes_following_fields_before_a_snapshot() {
    for (c, s) in [(Champion::Amumu, Slot::W), (Champion::Nasus, Slot::R)] {
        let mut w = scene(c);
        let id = w.actor(0);
        aim(&mut w, 0, s, 0., 0.);
        go(&mut w, 10);
        assert_eq!(w.s.magic.areas.len(), 1);
        w.settle(vec![Impact::spell(w.actor(5), id, 5000., DamageType::True)])
            .unwrap();
        assert!(!w.s.units[id].alive());
        assert!(w.s.magic.areas.is_empty());
        World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()).unwrap();
    }
}

// The same natural deadline is observed both from the live world and from
// a snapshot taken just before the optional final pulse.
#[test]
fn nasus_r_has_thirty_pulses_including_expiry_and_no_extra_tick_after_restore() {
    let mut w = scene(Champion::Nasus);
    let owner = w.actor(0);
    let victim = at_pos(&mut w, 5, 100., 0.);
    let edge = at_pos(&mut w, 6, 0., 200.);
    let radius = w.s.units[edge].radius;
    at_pos(&mut w, 6, 0., radius + 412.);
    for id in [victim, edge] {
        let u = &mut w.s.units[id];
        u.hp = 30000.;
        u.max_hp = 30000.;
        u.mr = 0.;
    }
    aim(&mut w, 0, Slot::R, 0., 0.);
    let first = ms(200);
    let end = first + ms(15000);
    let expected = (1..=30).map(|n| first + ms(500 * n)).collect::<Vec<_>>();
    let mut ticks = vec![];
    let mut saved = None;
    for t in 0..=end + 2 {
        if t == end {
            saved = Some(
                World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()).unwrap(),
            );
        }
        go(&mut w, 1);
        if let Some(copy) = &mut saved {
            go(copy, 1);
            assert_eq!(copy.trace(), w.trace());
            assert_eq!(copy.hash(), w.hash());
        }
        let log = w
            .trace()
            .iter()
            .filter(|h| h.source == owner)
            .collect::<Vec<_>>();
        if !log.is_empty() {
            ticks.push(t);
            for id in [victim, edge] {
                assert_eq!(
                    log.iter()
                        .filter(|e| e.target == id && e.loss == 120.)
                        .count(),
                    1,
                    "at {t}"
                );
            }
        }
    }
    assert_eq!(ticks, expected);
    assert!(w.s.magic.areas.is_empty());
    assert!(w.s.heroes[0].runtime.form.is_none());
}
#[test]
fn amumu_w_cannot_pay_on_due_tick_and_never_catches_up_on_reopen() {
    let mut w = scene(Champion::Amumu);
    let id = at_pos(&mut w, 5, 150., 0.);
    // Offset from the world's mana regeneration so the payment really fails.
    go(&mut w, 1);
    aim(&mut w, 0, Slot::W, 0., 0.);
    go(&mut w, ms(500));
    w.s.heroes[0].mana = 0.;
    go(&mut w, 1);
    assert!(w.trace().iter().all(|e| e.target != id));
    assert!(w.s.magic.areas.is_empty());
    w.s.heroes[0].mana = w.s.heroes[0].max_mana;
    let wait = 1 + ms(1000) - w.tick();
    go(&mut w, wait);
    let start = w.tick();
    aim(&mut w, 0, Slot::W, 0., 0.);
    let mut times = vec![];
    for n in 0..=ms(1000) {
        go(&mut w, 1);
        for e in w.trace() {
            if e.target == id {
                times.push(n);
            }
        }
    }
    assert!(start > ms(500));
    assert_eq!(times, [0, ms(500), ms(1000)]);
}

#[test]
fn immediate_pool_keeps_ten_ticks_without_an_eleventh_on_expiry() {
    let mut w = game();
    let owner = at_pos(&mut w, 9, 0., 0.);
    let victim = at_pos(&mut w, 0, 400., 0.);
    aim(&mut w, 9, Slot::W, 400., 0.);
    let mut times = vec![];
    for t in 0..=ms(250) + ms(5000) + 1 {
        go(&mut w, 1);
        for e in w
            .trace()
            .iter()
            .filter(|e| e.target == victim && e.source == owner)
        {
            assert!(e.loss > 0.);
            times.push(t);
        }
    }
    assert_eq!(
        times,
        (0..10).map(|i| ms(250) + ms(500 * i)).collect::<Vec<_>>()
    );
    assert!(w.s.magic.areas.is_empty());
}

// Re-use the authored opening and periodic damage as two independent
// operations. A union of tags on one binding must still execute only once.
#[test]
fn pulse_and_boundary_fact_reach_distinct_bindings_once_each() {
    for boundary in [Trigger::OnAreaStart, Trigger::OnAreaEnd] {
        let mut w = scene(Champion::Nasus);
        let d = std::sync::Arc::get_mut(&mut w.rules)
            .unwrap()
            .test_spell_mut(Champion::Nasus, Slot::E);
        d.effects
            .iter_mut()
            .find(|e| e.key == "initial_damage")
            .unwrap()
            .triggers = vec![boundary];
        d.effects
            .iter_mut()
            .find(|e| e.key == "burn")
            .unwrap()
            .triggers
            .push(boundary);
        if boundary == Trigger::OnAreaStart {
            d.area_mut().unwrap().first_pulse_ms = Some(0);
        }
        d.index = Some(Box::new(
            crate::graph::EventIndex::compile_spell(d).unwrap(),
        ));
        let target = at_pos(&mut w, 5, 300., 0.);
        w.s.units[target].mr = 0.;
        aim(&mut w, 0, Slot::E, 300., 0.);
        go(&mut w, ms(250) + 1);
        let a = w.s.magic.areas[0];
        let when = if boundary == Trigger::OnAreaStart {
            a.start
        } else {
            a.until
        };
        let n = when + 1 - w.tick();
        go(&mut w, n);
        let mut amounts = w
            .trace()
            .iter()
            .filter(|e| e.target == target)
            .map(|e| e.loss)
            .collect::<Vec<_>>();
        amounts.sort_by(f64::total_cmp);
        assert_eq!(amounts, [10., 50.], "{boundary:?}");
        let log = &w.dispatch.delivered;
        assert_eq!(
            log.iter()
                .filter(|m| m.trigger == Trigger::OnAreaPulse)
                .count(),
            1
        );
        assert_eq!(log.iter().filter(|m| m.trigger == boundary).count(), 1);
    }
}

#[test]
fn early_close_never_promotes_a_due_pulse_or_forces_a_non_due_one() {
    for at in [ms(1000) - 1, ms(1000)] {
        let mut w = scene(Champion::Nasus);
        let victim = at_pos(&mut w, 5, 300., 0.);
        aim(&mut w, 0, Slot::E, 300., 0.);
        go(&mut w, ms(250) + 1);
        let wait = w.s.magic.areas[0].start + at - w.tick();
        go(&mut w, wait);
        let t = w.tick();
        let area = &mut w.s.magic.areas[0];
        area.manual = true;
        area.until = t;
        go(&mut w, 1);
        assert!(!w.trace().iter().any(|e| e.target == victim));
        assert!(w.s.magic.areas.is_empty());
    }
}

#[test]
fn bounded_area_rejects_zero_cap_and_non_periodic_cap() {
    let a = super::v3_scenarios::submitted(Champion::Nasus).spells[3].clone();
    let mut zone = a.area().unwrap().clone();
    zone.max_pulses = Some(0);
    assert!(!zone.valid(true));
    zone.max_pulses = Some(2);
    assert!(zone.valid(true));
    let mut clock = zone.pulses(0, &a).unwrap();
    assert_eq!(clock.pop(ms(1000)), Some(ms(1000)));
    assert_eq!(clock.pop(ms(2000)), Some(ms(2000)));
    assert!(clock.pop(ms(3000)).is_none());
    zone.interval_ms = 0;
    assert!(!zone.valid(false));
}

#[test]
fn natural_deadline_without_a_scheduled_pulse_never_generates_a_free_tick() {
    let mut w = scene(Champion::Nasus);
    let def = std::sync::Arc::get_mut(&mut w.rules)
        .unwrap()
        .test_spell_mut(Champion::Nasus, Slot::E);
    def.area_mut().unwrap().duration_ms = 4999;
    let id = at_pos(&mut w, 5, 300., 0.);
    aim(&mut w, 0, Slot::E, 300., 0.);
    let mut pulses = vec![];
    for t in 0..180 {
        go(&mut w, 1);
        if w.trace().iter().any(|h| h.target == id) {
            pulses.push(t);
        }
    }
    let start = ms(250) + ms(264);
    assert_eq!(
        pulses,
        (0..=4).map(|i| start + ms(i * 1000)).collect::<Vec<_>>()
    );
}

#[test]
fn omitted_periodic_offset_uses_period_even_outside_areas() {
    let mut data = serde_json::to_value(
        read_catalog(PACK)
            .unwrap()
            .items
            .into_iter()
            .find(|i| i.id == 2003)
            .unwrap()
            .effects
            .remove(0),
    )
    .unwrap();
    data.as_object_mut().unwrap().remove("first_pulse_ms");
    let heal: EffectDefinition = serde_json::from_value(data).unwrap();
    assert!(heal.valid_header(1));
    assert_eq!(heal.first_pulse_ms(), heal.interval_ms);
}

#[test]
fn same_tick_regeneration_counts_before_a_toggle_payment() {
    let mut w = scene(Champion::Amumu);
    let id = at_pos(&mut w, 5, 150., 0.);
    aim(&mut w, 0, Slot::W, 0., 0.);
    go(&mut w, ms(500));
    w.s.heroes[0].mana = 0.;
    go(&mut w, 1);
    assert!(w.s.heroes[0].runtime.toggle.is_some());
    assert_eq!(w.trace().iter().filter(|e| e.target == id).count(), 1);
}

#[test]
fn non_periodic_areas_only_deal_their_authored_start_or_end_hits() {
    // No periodic clock on these fields. Keep the two intentional hits of
    // Equinox and the single natural explosions of both travelling fields.
    for (mut w, seat, slot, expected) in [
        (game(), 8u8, Slot::E, vec![65.]),
        (scene(Champion::Soraka), 0, Slot::E, vec![70., 70.]),
        (scene(Champion::Gragas), 0, Slot::Q, vec![120.]),
    ] {
        let owner = at_pos(&mut w, seat, 0., 0.);
        let target = at_pos(&mut w, if seat < 5 { 5 } else { 0 }, 400., 0.);
        w.s.units[target].mr = 0.;
        aim(&mut w, seat, slot, 400., 0.);
        let mut amounts = vec![];
        for _ in 0..sec(7) {
            go(&mut w, 1);
            assert!(
                !w.dispatch
                    .delivered
                    .iter()
                    .any(|m| m.trigger == Trigger::OnAreaPulse)
            );
            amounts.extend(
                w.trace()
                    .iter()
                    .filter(|h| h.source == owner && h.target == target)
                    .map(|h| h.loss),
            );
        }
        assert_eq!(amounts, expected);
        assert!(w.s.magic.areas.is_empty());
    }
}
