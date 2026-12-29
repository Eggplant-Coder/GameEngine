use super::{
    p3_candidates::{full, order},
    v3_scenarios::submitted,
    *,
};
use crate::definitions::Recipient;

fn passive() -> Ability {
    submitted(Champion::Nasus).spells[0].clone()
}

#[test]
fn level_table_is_the_only_authoritative_source() {
    let p = passive();
    let BasicEffect::ModifyStat {
        stat: StatChange::LifeSteal,
        scaling: Some(s),
        values,
    } = &p.effects[0].basic_effects[0]
    else {
        panic!("expected level modifier")
    };
    assert_eq!(s.levels, [1, 7, 13]);
    assert_eq!(values, &[0.1, 0.15, 0.2]);
    if let Some(old) = p.stats.get("level_steps") {
        assert_eq!(
            old,
            &s.levels.iter().copied().map(f64::from).collect::<Vec<_>>()
        );
    }
    assert!(p.stats.is_empty(), "redundant level_steps still present");
    p.validate("nasus", 0).unwrap();
    assert!(p.validate_legacy("nasus", 0).is_err());
    assert!(!p.valid("nasus", 1));
    assert!(!p.valid("garen", 0));
    let mut alternate = p.clone();
    alternate.effects[0].key = "sustain".into();
    alternate.validate("amumu", 0).unwrap();
    let mut old = p;
    old.stats.insert("level_steps".into(), vec![1., 7., 13.]);
    assert!(
        old.validate_legacy("nasus", 0)
            .unwrap_err()
            .contains("level_steps")
    );
    assert!(
        old.validate("nasus", 0)
            .unwrap_err()
            .contains("level_steps")
    );
    old.stats.get_mut("level_steps").unwrap()[1] = 6.;
    assert!(old.validate("nasus", 0).is_err());
}

#[test]
fn reject_incomplete_or_unread_passive_parameters() {
    for case in 0..17 {
        let mut p = passive();
        p.stats.clear();
        let e = &mut p.effects[0];
        let BasicEffect::ModifyStat {
            values, scaling, ..
        } = &mut e.basic_effects[0]
        else {
            unreachable!()
        };
        let s = scaling.as_mut().unwrap();
        match case {
            0 => s.levels.clear(),
            1 => s.levels[0] = 0,
            2 => s.levels[0] = 2,
            3 => s.levels[1] = 13,
            4 => s.levels.swap(1, 2),
            5 => s.levels[2] = 19,
            6 => {
                values.pop();
            }
            7 => values[1] = -0.1,
            8 => values[1] = f64::NAN,
            9 => s.ap_ratio = Some(0.5),
            10 => e.basic_effects.push(e.basic_effects[0].clone()),
            11 => e.target = Recipient::HitTarget,
            12 => e.conditions.push(Condition::OwnerAlive),
            13 => p.cd[0] = 1.,
            14 => p.cast = 0.25,
            15 => p.cost.mana[0] = 10.,
            _ => p.target_type = TargetType::SelfCast,
        }
        let err = p.validate("nasus", 0).unwrap_err();
        if case < 10 {
            assert!(
                err.contains("life_steal") && err.contains("basic_effects[0]"),
                "{case}: {err}"
            );
        }
    }
}

#[test]
fn spawn_level_up_refresh_and_inventory_use_one_contribution() {
    let mut w = full(&[(0, Champion::Nasus), (5, Champion::Nasus)]);
    let before = w.s.heroes[0].lifesteal;
    assert_eq!(
        before, 0.1,
        "level 1 must work before any purchase or forced refresh"
    );
    for level in 1..=18 {
        if level > 1 {
            let xp = w.rules.general.xp_start + f64::from(level - 2) * w.rules.general.xp_step;
            w.grant(0, 0., xp);
        }
        assert_eq!(w.s.heroes[0].level, level);
        let expected = if level < 7 {
            0.10
        } else if level < 13 {
            0.15
        } else {
            0.20
        };
        assert_eq!(w.s.heroes[0].lifesteal, expected);
        for _ in 0..3 {
            w.refresh_stats(0);
        }
        assert_eq!(w.s.heroes[0].lifesteal, expected);
        assert_eq!(w.s.heroes[5].lifesteal, before);
    }
    w.grant(0, 900., 0.);
    order(&mut w, 0, CommandKind::Buy(1053));
    go(&mut w, 1);
    assert_eq!(w.s.heroes[0].items[0], 1053);
    assert!((w.s.heroes[0].lifesteal - 0.27).abs() < 1e-9);
    w.refresh_stats(0);
    assert!((w.s.heroes[0].lifesteal - 0.27).abs() < 1e-9);
    order(&mut w, 0, CommandKind::Sell(0));
    go(&mut w, 1);
    assert_eq!(w.s.heroes[0].items[0], 0);
    assert_eq!(w.s.heroes[0].lifesteal, 0.2);
}

#[test]
fn basic_attack_heals_from_actual_loss_and_survives_reload() {
    let mut w = full(&[(0, Champion::Nasus)]);
    let a = at_pos(&mut w, 0, 0., 0.);
    let b = at_pos(&mut w, 5, 150., 0.);
    w.s.units[a].hp -= 150.;
    order(&mut w, 0, CommandKind::Attack(b));
    go(&mut w, 1);
    let mut copy =
        World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()).unwrap();
    for g in [&mut w, &mut copy] {
        let mut count = 0;
        for _ in 0..14 {
            let before = g.s.units[a].hp;
            go(g, 1);
            for h in g.trace().iter().filter(|e| e.source == a && e.target == b) {
                assert!(h.loss > 0.);
                assert!((g.s.units[a].hp - before - h.loss * 0.1).abs() < 1e-8);
                count += 1;
            }
        }
        assert_eq!(count, 1);
    }
    assert_eq!(w.hash(), copy.hash());
}
