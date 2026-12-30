//! Reserve definitions are reviewed separately and cannot be selected by a player.
//! No synthetic coefficients or empty stand-in spells.
use super::*;
use crate::graph::EventIndex;
use serde_json::Value;
use std::collections::BTreeSet;

const NAMES: [&str; 7] = [
    "malphite", "soraka", "gragas", "tristana", "chogath", "xinzhao", "jax",
];
fn authored() -> Vec<Kit> {
    let mut data = drafts();
    data.extend(read_catalog(PACK).unwrap().kits);
    data
}
fn drafts() -> Vec<Kit> {
    let data = include_bytes!("../../../content/reserve/abilities.json");
    serde_json::from_slice(data).unwrap()
}

#[test]
fn submitted_kits_match_stat_sources_and_compile_five_graphs_each() {
    let data = drafts();
    let compiled: Vec<Kit> =
        bincode::deserialize(include_bytes!(concat!(env!("OUT_DIR"), "/reserve.ldb"))).unwrap();
    assert_eq!(
        bincode::serialize(&data).unwrap(),
        bincode::serialize(&compiled).unwrap()
    );
    let catalog = shared_rules();
    let graph: Value = serde_json::from_str(include_str!(concat!(
        env!("OUT_DIR"),
        "/reserve_graphs.json"
    )))
    .unwrap();
    let rows = graph["spells"].as_array().unwrap();
    assert_eq!(rows.len(), NAMES.len() * 5);
    assert_eq!(
        data.iter().map(|k| k.key.as_str()).collect::<BTreeSet<_>>(),
        BTreeSet::from(NAMES)
    );
    assert_eq!(data.len(), NAMES.len());
    for k in &data {
        assert!(Champion::from_key(&k.key).is_none());
        let source = &catalog.champion_by_key(&k.key).unwrap().source;
        assert_eq!(
            (k.source.page_id, k.source.revision),
            (source.page_id, source.revision)
        );
        for (i, a) in k.spells.iter().enumerate() {
            let ir = EventIndex::compile(&a.effects).unwrap();
            let row = rows
                .iter()
                .find(|v| v["champion"] == k.key && v["slot"] == ["P", "Q", "W", "E", "R"][i])
                .unwrap();
            let rules = row["rules"].as_array().unwrap();
            assert_eq!(rules.len(), a.effects.len());
            for (j, e) in a.effects.iter().enumerate() {
                assert_eq!(rules[j]["key"], e.key);
                assert_eq!(rules[j]["from"], serde_json::json!(ir.rules[j].from));
                assert!(!e.basic_effects.is_empty());
                assert_eq!(
                    rules[j]["operations"].as_array().unwrap().len(),
                    e.basic_effects.len()
                );
                assert_eq!(
                    ir.listeners(ir.rules[j].from, &e.triggers) & (1 << j),
                    1 << j
                );
            }
        }
    }
}

#[test]
fn no_manufactured_speed_or_vision_radius() {
    let kits = authored();
    let v = kits.iter().find(|k| k.key == "veigar").unwrap();
    let r = &v.spells[4];
    assert_eq!(r.projectile().unwrap().speed, Some(500.));
    assert_eq!(r.stats["acceleration"], [4000.]);
    assert_eq!(r.stats["max_speed"], [4000.]);
    assert!(!r.stats.contains_key("speed"));
    assert!(r.valid("veigar", 4));
    assert!(r.primary().amount().valid(3));
    assert_eq!(
        r.primary().amount().eval(Inputs {
            rank: 1,
            ap: 100.,
            missing_fraction: 1.,
            ..Default::default()
        }),
        480.
    );
    let w = &v.spells[2];
    assert!(w.effects.iter().any(|e| e.key == "telegraph_vision"));
    assert!(!w.stats.contains_key("sight"));
}

#[test]
fn reserve_nonplayer_slots_and_extra_formulas() {
    let kits = authored();
    let find = |key: &str| &kits.iter().find(|k| k.key == key).unwrap().spells;
    let curse = find("amumu")[0].effect(Trigger::OnIncomingMagicDamage);
    assert_eq!(
        curse.amount().eval(Inputs {
            pre_mitigation_magic: 100.,
            ..Default::default()
        }),
        10.
    );
    let tank = find("malphite")[3].primary();
    assert_eq!(
        tank.amount().eval(Inputs {
            rank: 1,
            armor: 100.,
            ap: 100.,
            ..Default::default()
        }),
        160.
    );
    let bolt = find("tristana")[4].primary();
    assert_eq!(
        bolt.amount().eval(Inputs {
            rank: 1,
            ap: 100.,
            bonus_ad: 50.,
            ..Default::default()
        }),
        360.
    );
    let barrier = find("blitzcrank")[0].effect(Trigger::BeforeDamage);
    assert_eq!(
        barrier.amount().eval(Inputs {
            max_mana: 1000.,
            ..Default::default()
        }),
        350.
    );
    let q = &find("amumu")[1];
    q.validate("amumu", 1).unwrap();
    assert!(q.follow_contact());
    assert_eq!(q.ammo.as_ref().unwrap().max, 2);
    let fire = &find("nasus")[3];
    let area = fire.area().unwrap();
    assert_eq!(
        (area.duration_ms, area.interval_ms, area.first_pulse_ms),
        (5000, 1000, None)
    );
    assert_eq!(fire.effect(Trigger::OnAreaPulse).timing, Timing::Once);
    assert!(fire.matching(&[Trigger::OnAreaEnd]).next().is_none());
    let barrel = &find("gragas")[1];
    assert!(barrel.recastable());
    assert_eq!(
        barrel
            .matching(&[Trigger::OnProjectileArrival])
            .next()
            .unwrap()
            .from
            .as_deref(),
        Some("roll")
    );
    assert!(matches!(
        barrel.matching(&[Trigger::OnRecast]).next().unwrap().target,
        definitions::Recipient::Ref(_)
    ));
    assert_eq!(find("soraka")[2].aim(), Aim::Ally);
    assert_eq!(find("kassadin")[4].aim(), Aim::Ground);
}

#[test]
fn reserve_cannot_shadow_a_live_kit_or_smuggle_unknown_rules() {
    let mut data = drafts();
    let stats = read_catalog(PACK).unwrap();
    assert!(crate::reserve::validate(&data, &stats).is_ok());
    data[0].key = "ahri".into();
    assert!(crate::reserve::validate(&data, &stats).is_err());
    let mut data = drafts();
    data[1].spells[1].effects[0].from = Some("bad".into());
    assert!(crate::reserve::validate(&data, &stats).is_err());
    let mut data = drafts();
    data[2].spells[1].effects[0].triggers.clear();
    assert!(crate::reserve::validate(&data, &stats).is_err());
}

#[test]
fn missing_or_unsourced_behavior_cannot_be_published_as_a_live_binding() {
    let mut v = read_catalog(PACK).unwrap();
    let lux = v.kits.iter_mut().find(|k| k.key == "lux").unwrap();
    let skill = &mut lux.spells[3];
    let mut original = skill.clone();
    let mut missing = skill.clone();
    missing
        .effects
        .iter_mut()
        .find(|e| e.key == "vision")
        .unwrap()
        .basic_effects[0] = BasicEffect::Vision {
        lifetime: Some(definitions::Lifetime::SourceArea),
        radius: None,
        detection: Detection::Standard,
        occlusion: None,
    };
    assert!(!missing.valid("lux", 3));
    original
        .effects
        .iter_mut()
        .find(|e| e.key == "launch")
        .unwrap()
        .conditions
        .push(Condition::CooldownReady);
    assert!(!original.valid("lux", 3));
    let mut stale = drafts();
    let area = &mut stale.iter_mut().find(|k| k.key == "gragas").unwrap().spells[1];
    area.ramp.as_mut().unwrap().affects.push("field".into());
    assert!(
        crate::reserve::validate(&stale, &v).is_err(),
        "a scaling coefficient cannot affect its own producer"
    );
}

#[test]
fn no_drift_between_original_isolated_inputs_and_reserve() {
    let kits = authored();
    let q = &kits.iter().find(|k| k.key == "amumu").unwrap().spells[1];
    let old: Ability = serde_json::from_str(include_str!("amumu_q.json")).unwrap();
    assert_eq!(old.stats, q.stats);
    assert_eq!(old.cost, q.cost);
    assert_eq!(old.cd, q.cd);
    assert_eq!(old.primary().amount().by_rank, q.primary().amount().by_rank);
    let v = &kits.iter().find(|k| k.key == "veigar").unwrap().spells;
    let old: Value = serde_json::from_str(include_str!("veigar_partial.json")).unwrap();
    for (i, slot) in ["P", "Q", "W_without_vision", "E"].iter().enumerate() {
        let baseline: Ability = serde_json::from_value(old[slot].clone()).unwrap();
        for binding in baseline.effects {
            let actual = v[i].effects.iter().find(|x| x.key == binding.key).unwrap();
            assert_eq!(
                serde_json::to_value(&binding).unwrap(),
                serde_json::to_value(actual).unwrap()
            );
        }
    }
}

#[test]
fn three_new_kits_keep_cast_inputs_and_explicit_producers() {
    let data = drafts();
    let find = |champ: &str| &data.iter().find(|k| k.key == champ).unwrap().spells;
    let c = find("chogath");
    assert_eq!(c[1].cast, 0.5);
    assert!(matches!(
        c[1].action(Trigger::OnRelease),
        Some(BasicEffect::QueryArea { delay_ms: 627, .. })
    ));
    assert_eq!(
        c[1].effect(Trigger::OnEffectEnd).from.as_deref(),
        Some("knockup")
    );
    assert_eq!(c[1].effect(Trigger::OnEffectEnd).duration_ms, 1500);
    assert_eq!(c[2].indicator.as_deref(), Some("cone"));
    assert_eq!(c[4].aim(), Aim::Enemy);
    let x = find("xinzhao");
    assert_eq!(x[2].cast, 0.5);
    assert_eq!(
        x[2].effects
            .iter()
            .find(|e| e.key == "slash_damage")
            .unwrap()
            .from
            .as_deref(),
        Some("slash_sequence")
    );
    assert_eq!(
        x[2].effects
            .iter()
            .find(|e| e.key == "thrust_damage")
            .unwrap()
            .from
            .as_deref(),
        Some("thrust")
    );
    assert_eq!(x[3].aim(), Aim::Enemy);
    assert_eq!(
        x[3].effects
            .iter()
            .filter(|e| e.from.as_deref() == Some("dash"))
            .count(),
        3
    );
    let j = find("jax");
    assert_eq!(j[1].aim(), Aim::Any);
    assert!(j[1].target_filter.unwrap().kinds.contains(Kind::Ward));
    assert_eq!(
        j[1].matching(&[Trigger::OnArrival])
            .next()
            .unwrap()
            .from
            .as_deref(),
        Some("leap")
    );
    assert!(j[4].can_move_during_cast);
    let end = j[3].matching(&[Trigger::OnRecast]).next().unwrap();
    assert!(end.from.is_none());
    assert_eq!(end.target, definitions::Recipient::Ref("evasion".into()));
    assert_eq!(j[3].matching(&[Trigger::OnAreaHit]).count(), 2);
    assert_eq!(j[3].matching(&[Trigger::OnEffectEnd]).count(), 1);
}

#[test]
fn submitted_branches_keep_units_counters_and_cross_slot_links() {
    let skills = drafts();
    let spell = |k: &str, i: usize| &skills.iter().find(|h| h.key == k).unwrap().spells[i];
    let find =
        |k: &str, i: usize, name: &str| spell(k, i).effects.iter().find(|r| r.key == name).unwrap();

    let passive = find("chogath", 0, "kill_sustain");
    let BasicEffect::RestoreMana(policies::Mana::Level { by_level }) = &passive.basic_effects[1]
    else {
        panic!()
    };
    assert_eq!(
        (by_level.len(), by_level[0], by_level[17]),
        (18, 4.72, 9.48)
    );
    let e = spell("chogath", 3);
    let FlightMode::Piercing(p) = &e.projectile().unwrap().mode else {
        panic!()
    };
    assert_eq!(p.width_by_bonus_size.len(), 7);
    assert_eq!(p.width_by_bonus_size[0].width, 340.);
    assert_eq!(p.width_by_bonus_size[6].width, 500.);
    let BasicEffect::UpdateCounter(feast) = &find("chogath", 4, "feast_stacks").basic_effects[0]
    else {
        panic!()
    };
    assert_eq!(feast.limited_source_cap, Some(6));
    assert_eq!(feast.limited_sources.len(), 2);
    let d = find("xinzhao", 0, "determination_damage");
    let heal = find("xinzhao", 0, "determination_heal");
    for (level, damage, healing) in [
        (1, 20., 60.),
        (5, 20., 60.),
        (6, 40., 85.),
        (11, 60., 120.),
        (16, 80., 120.),
        (18, 80., 120.),
    ] {
        let inputs = Inputs {
            ad: 100.,
            ap: 100.,
            owner_max_hp: 1000.,
            level,
            ..Default::default()
        };
        assert!((d.damage(inputs) - damage).abs() < 1e-8);
        assert!((heal.damage(inputs) - healing).abs() < 1e-8);
    }
    let x = spell("xinzhao", 2);
    let ir = EventIndex::compile(&x.effects).unwrap();
    let id = |name: &str| x.effects.iter().position(|e| e.key == name).unwrap() as u8;
    assert_eq!(
        ir.listeners(Some(id("slash_sequence")), &[Trigger::OnAreaHit]),
        1 << id("slash_damage")
    );
    assert_eq!(
        ir.listeners(Some(id("thrust")), &[Trigger::OnProjectileHit]),
        (1 << id("thrust_damage")) | (1 << id("thrust_slow"))
    );
    assert_eq!(ir.listeners(Some(id("thrust")), &[Trigger::OnAreaHit]), 0);
    assert_eq!(
        ir.listeners(Some(id("slash_sequence")), &[Trigger::OnProjectileHit]),
        0
    );
    let j = spell("jax", 3);
    let ir = EventIndex::compile(&j.effects).unwrap();
    let close = j
        .effects
        .iter()
        .position(|r| r.listens(Trigger::OnRecast))
        .unwrap();
    let evasion = ir.rules[close].target_ref.unwrap();
    assert_eq!(j.effects[evasion as usize].key, "evasion");
    assert_eq!(
        ir.listeners(Some(evasion), &[Trigger::OnEffectEnd])
            .count_ones(),
        1
    );
    assert!(matches!(
        j.effects[close].basic_effects[0],
        BasicEffect::EndEffect {
            enable_after_ms: 1000,
            mana_cost: 0.,
            auto_at_expiration: true,
            ..
        }
    ));
    let q = spell("jax", 1);
    assert!(matches!(
        q.action(Trigger::OnRelease),
        Some(BasicEffect::Dash { speed: None, .. })
    ));
    assert!(!q.stats.contains_key("speed"));
    assert!(EventIndex::compile(&q.effects).unwrap().incomplete);
}

#[test]
fn draft_damage_separates_current_hp_max_hp_and_cast_counters() {
    let data = drafts();
    let rule = |key: &str, slot: usize, name: &str| {
        data.iter().find(|h| h.key == key).unwrap().spells[slot]
            .effects
            .iter()
            .find(|e| e.key == name)
            .unwrap()
    };
    let hit = Inputs {
        rank: 1,
        level: 1,
        max_hp: 2000.,
        missing_hp: 500.,
        ..Default::default()
    };
    let spikes = rule("chogath", 3, "damage");
    assert_eq!(spikes.damage(hit), 30. + 50.);
    assert_eq!(spikes.damage(Inputs { counter: 6, ..hit }), 30. + 50. + 60.);
    assert_eq!(
        rule("chogath", 3, "monster_damage").damage(Inputs {
            monster: true,
            counter: 6,
            ..hit
        }),
        110.
    );

    let sweep = rule("xinzhao", 4, "damage");
    assert_eq!(sweep.damage(hit), 75. + 225.);
    let high = Inputs {
        max_hp: 5000.,
        ..hit
    };
    assert_eq!(sweep.damage(high), 750.);
    assert_eq!(
        sweep.damage(Inputs {
            monster: true,
            ..high
        }),
        600.
    );
    assert_eq!(
        sweep.damage(Inputs {
            minion: true,
            ..high
        }),
        600.
    );
    let slash = rule("xinzhao", 2, "slash_damage");
    assert_eq!(
        slash.damage(Inputs {
            minion: true,
            ..hit
        }),
        3.75
    );
    assert_eq!(
        slash.damage(Inputs {
            minion: true,
            level: 16,
            ..hit
        }),
        7.5
    );

    let counter = rule("jax", 3, "damage");
    for (count, expected) in [(0, 120.), (1, 144.), (5, 240.), (6, 240.)] {
        assert_eq!(
            counter.damage(Inputs {
                counter: count,
                ..hit
            }),
            expected
        );
    }
    let BasicEffect::Damage {
        policy: Some(p), ..
    } = &counter.basic_effects[0]
    else {
        panic!()
    };
    assert_eq!(p.monster_hp_component_cap, Some(9000.));
}

#[test]
fn xin_zhao_w_slashes_start_on_cast_and_finish_before_thrust() {
    let kits = authored();
    let w = &kits.iter().find(|kit| kit.key == "xinzhao").unwrap().spells[2];
    let slash = w
        .effects
        .iter()
        .find(|e| e.key == "slash_sequence")
        .unwrap();
    assert_eq!(slash.triggers, [Trigger::OnCast]);
    let BasicEffect::QueryArea {
        shape:
            Shape::ConeUnion {
                count,
                first_pulse_ms,
                interval_ms,
                window_ms,
                ..
            },
        ..
    } = slash.basic_effects[0]
    else {
        panic!("expected slash sequence");
    };
    assert_eq!(
        (count, first_pulse_ms, interval_ms, window_ms),
        (4, Some(0), 50, 150)
    );
    let thrust = w.effects.iter().find(|e| e.key == "thrust").unwrap();
    assert_eq!(thrust.triggers, [Trigger::OnRelease]);
    let release = crate::clock::at(w.cast);
    assert_eq!(release, 16);
    for start in [0, 101] {
        let mut sequence = crate::clock::PulseSchedule::from_ms(
            start,
            first_pulse_ms.unwrap_or(interval_ms),
            interval_ms,
            window_ms,
        );
        let mut hits = Vec::new();
        for tick in start..=start + release {
            if let Some(due) = sequence.pop(tick) {
                assert_eq!(due, tick);
                hits.push(due - start);
            }
            assert_eq!(sequence.pop(tick), None);
        }
        assert_eq!(hits, [0, 2, 4, 5]);
    }
}

#[test]
fn reserve_rejects_bad_counter_names_cross_skill_links_and_timelines() {
    let live = read_catalog(PACK).unwrap();
    let input: Value =
        serde_json::from_str(include_str!("../../../content/reserve/abilities.json")).unwrap();
    for (k, n, key, pointer, value) in [
        (
            "xinzhao",
            2,
            "slash_sequence",
            "/basic_effects/0/QueryArea/shape/ConeUnion/interval_ms",
            serde_json::json!(0),
        ),
        (
            "xinzhao",
            2,
            "slash_sequence",
            "/basic_effects/0/QueryArea/shape/ConeUnion/first_pulse_ms",
            serde_json::json!(50),
        ),
        (
            "xinzhao",
            2,
            "slash_sequence",
            "/basic_effects/0/QueryArea/shape/ConeUnion/window_ms",
            serde_json::json!(149),
        ),
        (
            "xinzhao",
            2,
            "slash_sequence",
            "/basic_effects/0/QueryArea/shape/ConeUnion/count",
            serde_json::json!(3),
        ),
        (
            "xinzhao",
            2,
            "slash_sequence",
            "/basic_effects/0/QueryArea/shape/ConeUnion/interval_ms",
            serde_json::json!(u32::MAX),
        ),
        ("chogath", 1, "slow", "/from", serde_json::json!("damage")),
        (
            "chogath",
            3,
            "damage",
            "/basic_effects/0/Damage/policy/counter",
            Value::Null,
        ),
        (
            "chogath",
            4,
            "feast_stacks",
            "/basic_effects/0/UpdateCounter/limited_source_cap",
            serde_json::json!(0),
        ),
        (
            "xinzhao",
            4,
            "charge_challenge",
            "/conditions/0/FromSpell",
            serde_json::json!("Crescent Guard"),
        ),
        (
            "jax",
            0,
            "attack_speed",
            "/basic_effects/0/ModifyStat/scaling/levels/5",
            serde_json::json!(19),
        ),
        (
            "chogath",
            3,
            "damage",
            "/basic_effects/0/Damage/policy/counter",
            serde_json::json!("unbound"),
        ),
        (
            "chogath",
            4,
            "lethal_indicator",
            "/lethal_indicator/damage_ref",
            serde_json::json!("feast_stats"),
        ),
        (
            "xinzhao",
            0,
            "determination_damage",
            "/basic_effects/1/Damage/policy/levels",
            serde_json::json!([1, 6, 6, 16]),
        ),
        (
            "xinzhao",
            2,
            "extend_existing_buffs",
            "/basic_effects/0/ExtendDuration/by_cast_time/0/slot",
            serde_json::json!("P"),
        ),
        (
            "xinzhao",
            2,
            "thrust_slow",
            "/from",
            serde_json::json!("slash_sequence"),
        ),
        (
            "xinzhao",
            3,
            "dash",
            "/basic_effects/0/Dash/permissions/range_override/required_mark",
            serde_json::json!("missing"),
        ),
        (
            "jax",
            3,
            "end_evasion",
            "/target/ref",
            serde_json::json!("damage"),
        ),
        (
            "jax",
            3,
            "end_evasion",
            "/basic_effects/0/EndEffect/enable_after_ms",
            serde_json::json!(2000),
        ),
        (
            "jax",
            4,
            "attack_counter",
            "/basic_effects/0/UpdateCounter/consume_on_next_hit_under_buff/effect",
            serde_json::json!("unknown"),
        ),
    ] {
        let mut v = input.clone();
        let hero = v
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["key"] == k)
            .unwrap();
        let e = if key == "lethal_indicator" {
            &mut hero["spells"][n]
        } else {
            hero["spells"][n]["effects"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|r| r["key"] == key)
                .unwrap()
        };
        *e.pointer_mut(pointer).unwrap() = value;
        let table: Vec<Kit> = serde_json::from_value(v).unwrap();
        assert!(
            crate::reserve::validate(&table, &live).is_err(),
            "{k} {key} {pointer}"
        );
    }
}
