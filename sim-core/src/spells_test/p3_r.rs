use super::{
    p3_candidates::{cast, full, order, reload},
    v3_scenarios::submitted,
    *,
};

#[test]
fn form_contract_has_one_deadline_and_five_distinct_stats() {
    let mut r = submitted(Champion::Nasus).spells[4].clone();
    r.validate("nasus", 4).unwrap();
    assert!(r.validate_legacy("nasus", 4).is_err());
    assert!(r.stats.is_empty());
    r.effects[1].basic_effects.reverse();
    r.effects.reverse();
    r.validate("amumu", 4).unwrap();
    assert!(!r.valid("nasus", 2));
    let original = serde_json::to_value(&r).unwrap();
    for case in 0..18 {
        let mut x = original.clone();
        let e = &mut x["effects"];
        match case {
            0 => x["duration_ms"] = 0.into(),
            1 => e[1]["inherit_duration"] = false.into(),
            2 => e[1]["duration_ms"] = 3000.into(),
            3 => e[2]["basic_effects"][0]["CreateArea"]["duration_ms"] = 3000.into(),
            4 => e[2]["basic_effects"][0]["CreateArea"]["anchor"] = "Fixed".into(),
            5 => {
                e[1]["basic_effects"].as_array_mut().unwrap().pop();
            }
            6 => e[1]["basic_effects"][0]["ModifyStat"]["stat"] = "Size".into(),
            7 => e[1]["basic_effects"][4]["ModifyStat"]["values"] = serde_json::json!([1, 2]),
            8 => e[0]["basic_effects"][0]["Damage"]["policy"]["cap_per_second"] = (-1).into(),
            9 => e[0]["from"] = "empower".into(),
            10 => x["cooldown_modifier"]["multiplier"] = 1.5.into(),
            11 => x["cooldown_modifier"]["multiplier"] = 0.into(),
            12 => x["stats"]["range_bonus"] = serde_json::json!([50]),
            13 => e[2]["basic_effects"][0]["CreateArea"]["first_pulse_ms"] = 0.into(),
            14 => e[1]["stacking"]["scope"] = "SourceTarget".into(),
            15 => e[0]["basic_effects"][0]["Damage"]["policy"]["can_crit"] = true.into(),
            16 => e[0]["basic_effects"][0]["Damage"]["amount"]["ad"] = 0.4.into(),
            _ => e[2]["basic_effects"][0]["CreateArea"]["interval_ms"] = 0.into(),
        }
        assert!(
            serde_json::from_value::<Ability>(x)
                .unwrap()
                .validate("nasus", 4)
                .is_err(),
            "case {case}"
        );
    }
}

#[test]
fn cooldown_reference_must_resolve_to_exactly_one_other_active_slot() {
    let live = read_catalog(PACK).unwrap();
    for case in 0..4 {
        let mut kits: Vec<Kit> =
            bincode::deserialize(include_bytes!(concat!(env!("OUT_DIR"), "/reserve.ldb"))).unwrap();
        let k = kits.iter_mut().find(|k| k.key == "nasus").unwrap();
        let name = match case {
            0 => "".to_owned(),
            1 => k.spells[0].name.clone(),
            2 => k.spells[4].name.clone(),
            _ => {
                k.spells[3].name = k.spells[1].name.clone();
                k.spells[1].name.clone()
            }
        };
        k.spells[4].cooldown_modifier.as_mut().unwrap().spell = name;
        assert!(reserve::validate(&kits, &live).is_err(), "case {case}");
    }
}

pub(super) fn learn_form(w: &mut World, seat: u8) {
    let r = &w.rules.general;
    w.grant(usize::from(seat), 0., 5. * r.xp_start + 10. * r.xp_step);
    for slot in [Slot::Q, Slot::R] {
        order(w, seat, CommandKind::Learn(slot));
    }
}

#[test]
fn level_one_form_caps_all_thirty_hits_and_expires_once() {
    let mut w = full(&[(0, Champion::Nasus)]);
    let a = at_pos(&mut w, 0, 0., 0.);
    let b = at_pos(&mut w, 5, 0., 0.);
    let edge = 412. + w.s.units[b].radius;
    at_pos(&mut w, 5, edge, 0.);
    w.s.units[b].max_hp = 30000.;
    w.s.units[b].hp = 30000.;
    w.s.units[b].mr = 0.;
    learn_form(&mut w, 0);
    let old = w.s.units[a].clone();
    cast(&mut w, 0, Slot::R, None);
    go(&mut w, 7);
    assert!(w.s.heroes[0].runtime.form.is_none());
    go(&mut w, 1);
    let f = w.s.heroes[0].runtime.form.unwrap();
    assert_eq!((f.until, f.reduced, f.factor), (462, Some(Slot::Q), 0.5));
    assert_eq!(w.s.magic.areas[0].until, f.until);
    assert_eq!(w.observe(0).unwrap().areas[0].radius, 424.);
    for _ in 0..2 {
        w.refresh_stats(0);
        let u = &w.s.units[a];
        assert_eq!(
            (u.max_hp, u.armor, u.mr, u.range),
            (
                old.max_hp + 300.,
                old.armor + 40.,
                old.mr + 40.,
                old.range + 50.
            )
        );
        assert_eq!(u.radius, old.radius * 1.3);
        assert_eq!(u.path_radius, old.path_radius);
    }
    let mut hits = Vec::new();
    for t in 8..=464 {
        let mut copy = (t == 462).then(|| reload(&w));
        go(&mut w, 1);
        if let Some(c) = &mut copy {
            go(c, 1);
            assert_eq!(w.trace(), c.trace());
            assert_eq!(w.hash(), c.hash());
        }
        for h in w.trace().iter().filter(|h| h.source == a && h.target == b) {
            hits.push(t);
            assert_eq!(h.loss, 120.);
        }
    }
    assert_eq!(hits, (1..=30).map(|n| 7 + ms(500 * n)).collect::<Vec<_>>());
    let u = &w.s.units[a];
    assert_eq!(
        (u.max_hp, u.armor, u.mr, u.range, u.radius),
        (old.max_hp, old.armor, old.mr, old.range, old.radius)
    );
    assert!(w.s.magic.areas.is_empty() && w.s.heroes[0].runtime.form.is_none());
}

#[test]
fn losing_one_owner_does_not_remove_the_other_form() {
    let mut w = full(&[(0, Champion::Nasus), (1, Champion::Nasus)]);
    let a = w.actor(0);
    let b = w.actor(1);
    let radius = w.s.units[a].radius;
    for i in 0..2 {
        learn_form(&mut w, i);
        cast(&mut w, i, Slot::R, None);
    }
    go(&mut w, 8);
    assert_eq!(w.s.magic.areas.len(), 2);
    let second = w.s.heroes[1].runtime.form.unwrap().cast;
    w.settle(vec![Impact::spell(w.actor(5), a, 20000., DamageType::True)])
        .unwrap();
    assert!(w.s.heroes[0].runtime.form.is_none());
    assert_eq!(w.s.magic.areas.len(), 1);
    w.s.heroes[0].respawn_tick = w.tick() + 1;
    go(&mut w, 2);
    assert!(w.s.units[a].alive());
    assert_eq!(w.s.units[a].radius, radius);
    assert_eq!(w.s.heroes[1].runtime.form.unwrap().cast, second);
    assert_eq!(w.s.magic.areas[0].spell.owner, b);
    assert_eq!(reload(&w).hash(), w.hash());
}

#[test]
fn q_multiplier_is_sampled_on_consumption_or_expiry() {
    for during in [false, true] {
        for consume in [false, true] {
            let mut w = full(&[(0, Champion::Nasus)]);
            learn_form(&mut w, 0);
            let v = at_pos(&mut w, 5, -2200., -440.);
            if during {
                cast(&mut w, 0, Slot::R, None);
                go(&mut w, 460);
            }
            let armed = w.tick();
            cast(&mut w, 0, Slot::Q, None);
            go(&mut w, 1);
            let expected = if during { 228 } else { 114 };
            assert!(!w.actions(0).cast[0]);
            assert!(w.s.heroes[0].ready[0] <= w.tick());
            if !during {
                cast(&mut w, 0, Slot::R, None);
            }
            go(&mut w, 9);
            assert_eq!(w.s.heroes[0].runtime.form.is_some(), !during);
            if consume {
                order(&mut w, 0, CommandKind::Attack(v));
            }
            let mut copy = reload(&w);
            for g in [&mut w, &mut copy] {
                while g.s.heroes[0].runtime.empowered.is_some() && g.tick() <= armed + ms(10000) {
                    go(g, 1);
                }
                let used = g.tick() - 1;
                if consume {
                    assert!(used < armed + 40);
                } else {
                    assert_eq!(used, armed + ms(10000));
                }
                assert_eq!(g.s.heroes[0].ready[0], used + expected);
                assert!(g.s.heroes[0].runtime.delayed_cooldown.is_none());
            }
            assert_eq!(w.hash(), copy.hash());
        }
    }
}

#[test]
fn releasing_r_halves_only_the_remaining_cooldown_once() {
    let mut w = full(&[(0, Champion::Nasus)]);
    learn_form(&mut w, 0);
    let v = at_pos(&mut w, 5, -2200., -440.);
    cast(&mut w, 0, Slot::Q, None);
    order(&mut w, 0, CommandKind::Attack(v));
    go(&mut w, 20);
    assert!(w.s.heroes[0].runtime.delayed_cooldown.is_none());
    let before = w.s.heroes[0].ready[0];
    cast(&mut w, 0, Slot::R, None);
    let release = w.tick() + ms(200);
    go(&mut w, ms(200));
    assert_eq!(w.s.heroes[0].ready[0], before);
    go(&mut w, 1);
    assert_eq!(w.s.heroes[0].runtime.form.unwrap().reduced, Some(Slot::Q));
    let deadline = release + (before - release).div_ceil(2);
    assert_eq!(w.s.heroes[0].ready[0], deadline);
    let mut copy = reload(&w);
    for g in [&mut w, &mut copy] {
        g.refresh_stats(0);
        go(g, 20);
        assert_eq!(g.s.heroes[0].ready[0], deadline);
    }
    assert_eq!(copy.hash(), w.hash());
}
