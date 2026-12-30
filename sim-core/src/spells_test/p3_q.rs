use super::{
    p3_candidates::{cast, full, order, reload},
    p3_r::learn_form,
    v3_scenarios::submitted,
    *,
};
use crate::combat::AttackTag;

fn strike() -> Ability {
    submitted(Champion::Nasus).spells[1].clone()
}

#[test]
fn melee_strike_requires_a_consumer_and_does_not_steal_a_ranged_slot() {
    let mut live = read_catalog(PACK).unwrap();
    let missile = live
        .champions
        .iter()
        .find(|c| c.key == "ashe")
        .unwrap()
        .missile;
    live.champions
        .iter_mut()
        .find(|c| c.key == "nasus")
        .unwrap()
        .missile = missile;
    assert!(
        live.kits
            .iter()
            .find(|k| k.key == "nasus")
            .unwrap()
            .validate_attack_delivery(&live.champions)
            .unwrap_err()
            .contains("melee")
    );
}

#[test]
fn same_tick_credit_follows_the_lethal_entry_and_is_order_independent() {
    for hp in [55., 110., 150.] {
        let mut outcomes = vec![];
        for reverse in [false, true] {
            let (mut w, a, b) = armed();
            w.s.units[b].hp = hp;
            w.s.units[b].armor = 0.;
            let mut h = Impact::basic(a, b, 67.);
            w.enhanced_basic(&mut h, &mut vec![]);
            let mut hits = vec![h, Impact::basic(w.actor(1), b, 90.)];
            if reverse {
                hits.reverse();
            }
            w.settle(hits).unwrap();
            let lethal = w
                .trace()
                .iter()
                .filter(|e| e.target == b && e.lethal)
                .collect::<Vec<_>>();
            assert_eq!(lethal.len(), 1);
            let earned = w.s.heroes[0].permanent_stacks;
            assert_eq!(w.observe(0).unwrap().me.stacks, earned);
            assert_eq!(earned, if lethal[0].source == a { 10 } else { 0 });
            outcomes.push((lethal[0].source, earned));
        }
        assert_eq!(outcomes[0], outcomes[1]);
    }
}

#[test]
fn direct_strike_contract_uses_edges_policies_and_a_unique_counter() {
    let mut q = strike();
    q.validate("nasus", 1).unwrap();
    assert!(q.validate_legacy("nasus", 1).is_err());
    assert!(!q.stats.contains_key("range_bonus"));
    q.effects[0].key = "empower".into();
    q.effects[1].from = Some("empower".into());
    q.effects[2].conditions.reverse();
    q.effects.reverse();
    q.validate("malphite", 2).unwrap();
    let original = serde_json::to_value(&q).unwrap();
    for case in 0..23 {
        let mut x = original.clone();
        let e = &mut x["effects"];
        match case {
            0 => {
                e[2]["basic_effects"][0]["EmpowerAttack"]["permissions"]["bonus_range"] =
                    (-1).into()
            }
            1 => e[2]["basic_effects"][0]["EmpowerAttack"]["permissions"]["charges"] = 2.into(),
            2 => {
                e[2]["basic_effects"][0]["EmpowerAttack"]["permissions"]["uncancellable_windup"] =
                    serde_json::Value::Null
            }
            3 => e[2]["basic_effects"][0]["EmpowerAttack"]["reset_attack"] = false.into(),
            4 => {
                e[1]["basic_effects"][0]["Damage"]["policy"]["crit_applies_to_base_only"] =
                    false.into()
            }
            5 => e[1]["basic_effects"][0]["Damage"]["amount"]["counter"] = "different".into(),
            6 => e[1]["basic_effects"][0]["Damage"]["amount"]["flat_per_stack"] = 0.into(),
            7 => e[1]["basic_effects"][0]["Damage"]["amount"]["ap"] = 1.into(),
            8 => e[1]["from"] = serde_json::Value::Null,
            9 => e[0]["conditions"][1]["KilledWith"] = "BasicAttack".into(),
            10 => {
                e[0]["conditions"][0]["Exclude"]
                    .as_array_mut()
                    .unwrap()
                    .pop();
            }
            11 => e[0]["conditions"][0]["Exclude"][0] = "Monster".into(),
            12 => e[0]["basic_effects"][0]["UpdateCounter"]["permanent"] = false.into(),
            13 => e[0]["basic_effects"][0]["UpdateCounter"]["add"] = 0.into(),
            14 => {
                e[0]["basic_effects"][0]["UpdateCounter"]["hero_large_minion_or_large_monster_add"] =
                    0.into()
            }
            15 => e[0]["basic_effects"][0]["UpdateCounter"]["reset_on_death"] = true.into(),
            16 => e[0]["target"] = "HitTarget".into(),
            17 => x["stats"]["windup"] = serde_json::json!([0]),
            18 => x["stats"]["cd_starts_post_effect"] = serde_json::json!([0]),
            19 => x["stats"]["range_bonus"] = serde_json::json!([50]),
            20 => {
                e[1]["basic_effects"][0]["Damage"]["amount"]["by_rank"] = serde_json::json!([1, 2])
            }
            21 => e[2]["duration_ms"] = 0.into(),
            _ => {
                let copy = e[0].clone();
                e.as_array_mut().unwrap().push(copy);
            }
        }
        let d = serde_json::from_value::<Ability>(x).unwrap();
        assert!(d.validate("nasus", 1).is_err(), "case {case}");
    }
}

fn armed() -> (World, EntityId, EntityId) {
    let mut w = full(&[(0, Champion::Nasus)]);
    let a = at_pos(&mut w, 0, 0., 0.);
    let b = at_pos(&mut w, 5, 230., 0.);
    order(&mut w, 0, CommandKind::Learn(Slot::Q));
    cast(&mut w, 0, Slot::Q, None);
    go(&mut w, 1);
    (w, a, b)
}

#[test]
fn critical_strike_scales_flat_rank_damage_but_not_stacks_or_items() {
    for crit in [false, true] {
        for on_hit in [0., 17.] {
            let (mut w, a, b) = armed();
            w.s.heroes[0].gear.crit = if crit { 1. } else { 0. };
            w.s.heroes[0].permanent_stacks = 14;
            w.s.heroes[0].on_hit = on_hit;
            w.s.units[b].armor = 0.;
            w.s.units[a].hp -= 100.;
            let hp = w.s.units[a].hp;
            order(&mut w, 0, CommandKind::Attack(b));
            let mut hits = 0;
            for _ in 0..14 {
                go(&mut w, 1);
                for h in w.trace().iter().filter(|h| h.source == a && h.target == b) {
                    let expected = if crit { 208. } else { 111. } + on_hit;
                    let ctx = h.context.unwrap();
                    assert_eq!(ctx.raw_damage, 111.);
                    assert_eq!(ctx.pre_mitigation, expected);
                    assert_eq!(h.loss, expected);
                    assert!((w.s.units[a].hp - hp - expected * 0.10).abs() < 1e-8);
                    hits += 1;
                }
            }
            assert_eq!(hits, 1);
            assert_eq!(w.s.heroes[0].permanent_stacks, 14);
        }
    }
}

#[test]
fn committed_strike_survives_move_stop_and_stun_but_not_target_loss() {
    for case in 0..5 {
        let (mut w, a, b) = armed();
        order(&mut w, 0, CommandKind::Attack(b));
        go(&mut w, 1);
        let finish = 1 + at(w.s.units[a].windup);
        assert_eq!(w.s.units[a].swing.unwrap().finish, finish);
        match case {
            0 => order(&mut w, 0, CommandKind::Move(Point::new(-700., 0.))),
            1 => order(&mut w, 0, CommandKind::Stop),
            2 => {
                let mut stun = Impact::spell(b, a, 1., DamageType::True);
                stun.stun = 30;
                w.settle(vec![stun]).unwrap();
            }
            3 => w.s.units[b].untargetable = 10,
            _ => w.s.units[b].life += 1,
        }
        let mut copy = reload(&w);
        for g in [&mut w, &mut copy] {
            go(g, finish - 2);
            assert!(g.s.heroes[0].runtime.empowered.is_some());
            go(g, 1);
            let landed = g
                .trace()
                .iter()
                .any(|e| e.source == a && e.target == b && e.loss > 0.);
            assert_eq!(landed, case < 3, "case {case}");
            assert_eq!(g.s.heroes[0].runtime.empowered.is_none(), case < 3);
            if landed {
                assert_eq!(g.s.heroes[0].ready[0], finish + 228);
            }
        }
        assert_eq!(w.hash(), copy.hash());
    }
}

#[test]
fn attack_moves_into_range_and_uses_both_range_sources_once() {
    let mut w = full(&[(0, Champion::Nasus)]);
    learn_form(&mut w, 0);
    let a = at_pos(&mut w, 0, 0., 0.);
    let b = at_pos(&mut w, 5, 700., 0.);
    cast(&mut w, 0, Slot::R, None);
    go(&mut w, 8);
    cast(&mut w, 0, Slot::Q, None);
    order(&mut w, 0, CommandKind::Attack(b));
    go(&mut w, 1);
    assert_eq!(w.s.units[a].range, 175.);
    assert_eq!(w.empower_range(Some(0)), 50.);
    assert!(w.s.units[a].pos.x > 0. && w.s.units[a].swing.is_none());
    for _ in 0..50 {
        if w.s.units[a].swing.is_some() {
            break;
        }
        go(&mut w, 1);
    }
    let u = &w.s.units[a];
    let v = &w.s.units[b];
    let edge = u.pos.distance(v.pos) - u.radius - v.radius;
    assert!(edge <= 225. && edge > 175. && u.swing.is_some(), "{edge}");
    let delay = w.s.units[a].swing.unwrap().finish + 1 - w.tick();
    go(&mut w, delay);
    assert_eq!(w.empower_range(Some(0)), 0.);
    assert_eq!(w.s.units[a].range, 175.);
}

fn unit(w: &mut World, kind: Kind, serial: u64, hp: f64, monster: Option<MonsterKind>) -> EntityId {
    let mut u = state::Unit::blank(
        kind,
        if monster.is_some() {
            Team::Neutral
        } else {
            Team::Red
        },
        Point::new(160., 0.),
        serial,
    );
    u.hp = hp;
    u.max_hp = hp;
    u.monster = monster;
    let id = w.s.units.insert(u);
    w.rebuild_index();
    id
}

#[test]
fn normal_commands_last_hit_melee_then_siege_and_keep_stacks_after_death() {
    let (mut w, a, b) = armed();
    let creep = unit(&mut w, Kind::Melee, 112, 20., None);
    let siege = unit(&mut w, Kind::Siege, 113, 20., None);
    for (victim, previous, after) in [(creep, 0, 4), (siege, 4, 14)] {
        if previous > 0 {
            let delay = w.s.heroes[0].ready[0] - w.tick();
            go(&mut w, delay);
            cast(&mut w, 0, Slot::Q, None);
        }
        order(&mut w, 0, CommandKind::Attack(victim));
        let mut found = 0;
        for _ in 0..15 {
            go(&mut w, 1);
            for hit in w.trace().iter().filter(|h| h.target == victim && h.lethal) {
                assert_eq!(hit.context.unwrap().raw_damage, 97. + f64::from(previous));
                found += 1;
            }
        }
        assert_eq!(found, 1);
        assert_eq!(w.s.heroes[0].permanent_stacks, after);
    }
    cast_after_ready(&mut w);
    let tick = w.tick();
    w.settle(vec![Impact::spell(b, a, 20000., DamageType::True)])
        .unwrap();
    assert_eq!(w.s.heroes[0].ready[0], tick + 228);
    assert!(w.s.heroes[0].runtime.empowered.is_none());
    w.s.heroes[0].respawn_tick = tick + 1;
    go(&mut w, 2);
    assert_eq!(w.s.heroes[0].permanent_stacks, 14);
}

fn cast_after_ready(w: &mut World) {
    let delay = w.s.heroes[0].ready[0] - w.tick();
    go(w, delay);
    cast(w, 0, Slot::Q, None);
    go(w, 1);
}

#[test]
fn stack_credit_requires_a_direct_lethal_empowered_contact() {
    for (kind, monster, n) in [
        (Kind::Melee, None, 4),
        (Kind::Siege, None, 10),
        (Kind::Super, None, 10),
        (Kind::Monster, Some(MonsterKind::Blue), 10),
        (Kind::Monster, Some(MonsterKind::Pup), 4),
        (Kind::Turret, None, 4),
        (Kind::Inhibitor, None, 0),
        (Kind::Nexus, None, 0),
        (Kind::Ward, None, 4),
        (Kind::Summon, None, 4),
    ] {
        let (mut w, a, _) = armed();
        let id = unit(&mut w, kind, 118, 1., monster);
        let mut h = Impact::basic(a, id, 67.);
        let mut extra = vec![];
        w.enhanced_basic(&mut h, &mut extra);
        assert!(extra.is_empty());
        w.settle(vec![h, h]).unwrap();
        assert_eq!(w.s.heroes[0].permanent_stacks, n, "{kind:?}");
        assert_eq!(w.trace().iter().filter(|e| e.target == id).count(), 1);
    }
}

#[test]
fn item_secondary_hits_and_unrelated_kills_never_steal_credit() {
    for case in 0..9 {
        let (mut w, a, b) = armed();
        let mut h = Impact::basic(a, b, 67.);
        w.s.units[b].hp = 10.;
        w.s.units[b].armor = 0.;
        if case != 0 {
            w.enhanced_basic(&mut h, &mut vec![]);
        }
        match case {
            0 => {}
            1 => h.area = true,
            2 => h.tag = AttackTag::Proc,
            3 => h.reflected = true,
            4 => {
                h.cause = Some(resolution::DamageCause {
                    root: 10,
                    parent: 11,
                    depth: 1,
                })
            }
            5 => h.contact_event = None,
            6 => {
                w.s.units[b].hp = 103.;
                w.s.heroes[0].on_hit = 30.;
            }
            7 => {
                w.s.units[b].hp = 103.;
                w.s.heroes[0].on_hit = 30.;
                w.s.units[b].armor = 10.;
            }
            _ => {
                w.settle(vec![Impact::basic(w.actor(1), b, 200.)]).unwrap();
            }
        }
        w.settle(vec![h]).unwrap();
        assert!(!w.s.units[b].alive(), "{case}");
        assert_eq!(w.s.heroes[0].permanent_stacks, 0, "case {case}");
    }
}
