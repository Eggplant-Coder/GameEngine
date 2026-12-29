use super::{
    p3_candidates::{cast, full, order},
    v3_scenarios::submitted,
    *,
};
use crate::definitions::{Reapply, Recipient, Scope};
fn original() -> Ability {
    submitted(Champion::Nasus).spells[2].clone()
}

#[test]
fn one_release_visits_both_operations_exactly_once() {
    let (mut w, _, v) = duel(1);
    cast(&mut w, 0, Slot::W, Some(v));
    go(&mut w, ms(250));
    assert!(w.dispatch.ramp_work.is_empty());
    go(&mut w, 1);
    assert_eq!(w.dispatch.ramp_work, [(w.s.cast_id, 0, 2)]);
    go(&mut w, 1);
    assert!(w.dispatch.ramp_work.is_empty());
}

#[test]
fn wrong_team_kind_and_range_reject_before_cost_or_cooldown() {
    let (mut w, _, v) = duel(1);
    let ally = at_pos(&mut w, 1, 150., 0.);
    let minion = w.s.units.insert(state::Unit::blank(
        Kind::Melee,
        Team::Red,
        Point::new(300., 0.),
        1200,
    ));
    w.rebuild_index();
    for (victim, reason) in [
        (ally, Reject::InvalidTarget),
        (minion, Reject::InvalidTarget),
        (v, Reject::OutOfRange),
    ] {
        if victim == v {
            at_pos(&mut w, 5, 940., 0.);
        }
        let mana = w.s.heroes[0].mana;
        cast(&mut w, 0, Slot::W, Some(victim));
        go(&mut w, 1);
        let seq = w.last_sequence(0).unwrap();
        assert!(
            w.observe(0)
                .unwrap()
                .events
                .iter()
                .any(|e| e.seq == Some(seq) && e.kind == EventKind::Rejected(reason))
        );
        assert_eq!((w.s.heroes[0].ready[1], w.s.heroes[0].mana), (0, mana));
    }
    at_pos(&mut w, 5, 5700., 5700.);
    let before = w.hash();
    let c = Command {
        route: w.route(),
        seat: 0,
        tick: w.tick(),
        seq: w.last_sequence(0).unwrap() + 1,
        kind: CommandKind::Cast {
            slot: Slot::W,
            point: w.s.units[v].pos,
            target: Some(v),
        },
    };
    assert_eq!(w.submit(w.seat(0).unwrap(), c), Err(Reject::InvalidTarget));
    assert_eq!(w.hash(), before);
}

#[test]
fn wither_validates_by_operation_not_champion_or_local_key() {
    let mut w = original();
    w.validate("nasus", 2).unwrap();
    w.effects[0].key = "ramp".into();
    w.effects[0].basic_effects.reverse();
    w.validate("amumu", 1).unwrap();
    assert!(!w.valid("nasus", 0));
    assert!(!w.valid("nasus", 4));
    assert!(!w.valid("ashe", 1), "do not shadow a native entry");
}

#[test]
fn each_ramp_requires_a_consumed_policy_and_five_legal_ranks() {
    for j in [0, 1] {
        for case in 0..10 {
            let mut w = original();
            let BasicEffect::ModifyStat {
                stat,
                values,
                scaling,
            } = &mut w.effects[0].basic_effects[j]
            else {
                unreachable!()
            };
            let curve = scaling.as_mut().unwrap();
            match case {
                0 => {
                    curve.max_by_rank.pop();
                }
                1 => {
                    curve.ramp_per_second_by_rank.pop();
                }
                2 => curve.ramp_per_second_by_rank[3] = 0.,
                3 => curve.max_by_rank[1] = 1.,
                4 => curve.max_by_rank[2] = values[0] - 0.01,
                5 => curve.ap_ratio = Some(1.),
                6 => values.push(0.1),
                7 => *stat = StatChange::LifeSteal,
                8 => curve.ramp_per_second_by_rank[1] = f64::INFINITY,
                _ => *scaling = None,
            }
            let err = w.validate("nasus", 2).unwrap_err();
            assert!(
                err.contains("wither") && err.contains(&format!("basic_effects[{j}]")),
                "{case}: {err}"
            );
        }
    }
}

#[test]
fn do_not_accept_foreign_inputs_or_partially_bound_curves() {
    for case in 0..17 {
        let mut w = original();
        let rule = &mut w.effects[0];
        match case {
            0 => rule.target = Recipient::Owner,
            1 => rule.triggers = vec![Trigger::OnCast],
            2 => rule.conditions.push(Condition::Hero),
            3 => rule.duration_ms = 0,
            4 => rule.stacking.as_mut().unwrap().scope = Scope::Target,
            5 => rule.stacking.as_mut().unwrap().max = 2,
            6 => rule.stacking.as_mut().unwrap().on_reapply = Reapply::Ignore,
            7 => rule.basic_effects.push(rule.basic_effects[0].clone()),
            8 => rule.from = Some("wither".into()),
            9 => w.target_filter.as_mut().unwrap().team = TargetTeam::Ally,
            10 => {
                w.target_filter.as_mut().unwrap().kinds =
                    [Kind::Hero, Kind::Melee].into_iter().collect()
            }
            11 => {
                w.stats.insert("other".into(), vec![20.]);
            }
            12 => {
                w.stats.remove("range");
            }
            13 => {
                w.stats.insert("range".into(), vec![0.]);
            }
            14 => rule.triggers.push(Trigger::OnSpellHit),
            15 => rule.inherit_duration = true,
            _ => {
                let mut copy = rule.clone();
                copy.key = "duplicate".into();
                w.effects.push(copy);
            }
        }
        assert!(w.validate("nasus", 2).is_err(), "unexpected case {case}");
    }
}

fn duel(rank: u8) -> (World, EntityId, EntityId) {
    let mut w = full(&[(0, Champion::Nasus)]);
    let n = at_pos(&mut w, 0, 0., 0.);
    let v = at_pos(&mut w, 5, 460., 0.);
    let h = &mut w.s.heroes[0];
    h.level = rank * 2 - 1;
    h.skill_points = rank;
    for _ in 0..rank {
        order(&mut w, 0, CommandKind::Learn(Slot::W));
    }
    go(&mut w, 1);
    (w, n, v)
}

#[test]
fn rank_curves_have_one_start_maximum_and_expiration() {
    for (rank, (max_slow, max_cripple)) in [
        (0.47, 0.3525),
        (0.59, 0.4425),
        (0.71, 0.5325),
        (0.83, 0.6225),
        (0.95, 0.7125),
    ]
    .into_iter()
    .enumerate()
    {
        let (mut w, _, v) = duel(rank as u8 + 1);
        let old = w.s.units[v].attack_speed;
        let windup = w.s.units[v].windup;
        cast(&mut w, 0, Slot::W, Some(v));
        go(&mut w, ms(250));
        let start = w.tick();
        assert_eq!(w.s.units[v].slow, 0.);
        let mut copy =
            World::restore_using(w.route(), &w.snapshot().unwrap(), w.rules.clone()).unwrap();
        for g in [&mut w, &mut copy] {
            go(g, 1);
            let u = &g.s.units[v];
            assert_eq!(u.slow, 0.35);
            assert_eq!(u.cripple, 0.2625);
            assert_eq!(u.slow_until, start + ms(5000));
            assert_eq!(g.s.effects.timed[&v].len(), 2);
            assert_eq!(g.s.heroes[0].ready[1], 1 + sec(15 - rank as u32));
            go(g, 60);
            let u = &g.s.units[v];
            assert!((u.cripple - (0.2625 + (max_cripple - 0.2625) * 0.495)).abs() < 1e-8);
            go(g, ms(4000) - 60);
            let u = &g.s.units[v];
            assert!(
                (u.slow_curve.strength(u.slow, g.tick(), u.slow_until) - max_slow).abs() < 1e-8
            );
            assert!((u.cripple - max_cripple).abs() < 1e-8);
            assert!((u.attack_speed - old * (1. - max_cripple)).abs() < 1e-8);
            let n = start + ms(5000) - g.tick();
            go(g, n);
            assert!(g.s.units[v].cripple > 0.);
            go(g, 1);
            let u = &g.s.units[v];
            assert_eq!((u.slow, u.cripple), (0., 0.));
            assert!((u.attack_speed - old).abs() < 1e-8 && (u.windup - windup).abs() < 1e-8);
        }
        assert_eq!(w.hash(), copy.hash());
    }
}

#[test]
fn original_target_must_survive_until_release() {
    for case in [
        "life",
        "death",
        "generation",
        "immune",
        "slow_immune",
        "magic_shield",
        "untargetable",
    ] {
        let (mut w, _, v) = duel(1);
        cast(&mut w, 0, Slot::W, Some(v));
        go(&mut w, ms(250));
        let mut target = v;
        match case {
            "life" => w.s.units[v].life += 1,
            "death" => w.s.units[v].hp = 0.,
            "generation" => {
                let obj = w.s.units.remove(v).unwrap();
                target = w.s.units.insert(obj);
                w.s.heroes[5].id = target;
                w.rebuild_index();
            }
            "immune" => w.s.units[v].immune_until = 200,
            "slow_immune" => w.s.units[v].slow_immune = 200,
            "magic_shield" => w.s.units[v].magic_until = 200,
            _ => w.s.units[v].untargetable = 200,
        }
        go(&mut w, 1);
        assert_eq!(
            (w.s.units[target].slow, w.s.units[target].cripple),
            (0., 0.),
            "{case}"
        );
        if case == "slow_immune" {
            assert_eq!(w.dispatch.ramp_work, [(w.s.cast_id, 0, 0)]);
        }
    }
}

#[test]
fn tenacity_refresh_and_independent_owners_do_not_leak() {
    let mut w = full(&[(0, Champion::Nasus), (1, Champion::Nasus)]);
    at_pos(&mut w, 0, 0., 0.);
    at_pos(&mut w, 1, 0., 160.);
    let v = at_pos(&mut w, 5, 400., 0.);
    w.s.units[v].item_tenacity = 0.5;
    for seat in [0, 1] {
        order(&mut w, seat, CommandKind::Learn(Slot::W));
    }
    cast(&mut w, 0, Slot::W, Some(v));
    go(&mut w, 9);
    let first = w.s.effects.timed[&v]
        .iter()
        .map(|e| e.id)
        .collect::<Vec<_>>();
    assert_eq!(w.s.units[v].slow_until, 84);
    w.s.heroes[0].ready[1] = 9; // isolate reapplication without changing authored CD
    for seat in [0, 1] {
        cast(&mut w, seat, Slot::W, Some(v));
    }
    go(&mut w, 9);
    let rows = &w.s.effects.timed[&v];
    assert_eq!(rows.len(), 4);
    for id in first {
        assert!(rows.iter().any(|e| e.id == id && e.until == 93));
    }
    let owner = w.actor(0);
    for kind in [Status::Slow, Status::Cripple] {
        w.s.effects
            .clear(v, &mut w.s.units[v], kind, Some(owner), 18);
    }
    assert_eq!(w.s.effects.timed[&v].len(), 2);
    assert!(w.s.effects.timed[&v].iter().all(|e| e.source == w.actor(1)));
    go(&mut w, 76);
    assert_eq!((w.s.units[v].slow, w.s.units[v].cripple), (0., 0.));
}
