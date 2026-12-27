//! Acceptance tests for the authoring surface; use the shipped tables rather
//! than a second copy of the proposed definitions.
use super::*;
use serde_json::{Value, json};

fn books() -> Vec<Value> {
    serde_json::from_str(include_str!("../../../content/abilities.json")).unwrap()
}
fn slot(champ: &str, n: usize) -> Value {
    books().into_iter().find(|v| v["key"] == champ).unwrap()["spells"][n].take()
}
fn binding<'a>(s: &'a mut Value, key: &str) -> &'a mut Value {
    s["effects"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["key"] == key)
        .unwrap()
}
fn valid(s: Value, champ: &str, n: usize) -> bool {
    serde_json::from_value::<SpellDefinition>(s).is_ok_and(|a| a.valid(champ, n))
}

#[test]
fn every_live_spell_and_item_uses_only_v3_selectors() {
    let mut count = 0;
    let check = |e: &Value| {
        assert!(
            e.get("trigger").is_none() && e.get("condition").is_none(),
            "{e}"
        );
        assert!(
            e["triggers"].as_array().is_some_and(|v| !v.is_empty()),
            "{e}"
        );
        assert!(e.get("conditions").is_none_or(Value::is_array));
        assert!(e.get("target").is_some());
    };
    for kit in books() {
        for s in kit["spells"].as_array().unwrap() {
            count += 1;
            assert!(
                s.get("target").is_none() && s.get("target_kinds").is_none(),
                "{}",
                s["name"]
            );
            assert!(s["target_type"].is_string());
            assert_eq!(s["target_type"] == "Unit", s["target_filter"].is_object());
            for e in s["effects"].as_array().unwrap() {
                check(e)
            }
        }
    }
    assert_eq!(count, Champion::COUNT * 5);
    let items: Vec<Value> =
        serde_json::from_str(include_str!("../../../content/items.json")).unwrap();
    for item in items {
        for e in item["effects"].as_array().into_iter().flatten() {
            check(e)
        }
    }
    let jungle: Value = serde_json::from_str(include_str!("../../../content/jungle.json")).unwrap();
    for e in jungle["companion_effects"].as_array().unwrap() {
        check(e)
    }
}

#[test]
fn missing_contact_source_and_invalid_window_contracts_are_rejected() {
    let mut q = slot("ahri", 3);
    binding(&mut q, "charm")
        .as_object_mut()
        .unwrap()
        .remove("from");
    assert!(!valid(q, "ahri", 3));
    let mut r = slot("ahri", 4);
    binding(&mut r, "rush")["triggers"] = json!(["OnRecast", "OnRelease"]);
    assert!(
        valid(r.clone(), "ahri", 4),
        "OR order must not affect eligibility"
    );
    r.as_object_mut().unwrap().remove("recast");
    assert!(!valid(r, "ahri", 4));
    let mut e = slot("lux", 3);
    binding(&mut e, "damage")["conditions"] = json!([{"EndReasonIn":["Expired","Expired"]}]);
    assert!(!valid(e, "lux", 3));
}

#[test]
fn references_must_point_to_unique_reachable_areas() {
    let mut e = slot("lux", 3);
    binding(&mut e, "launch")["basic_effects"][0]["SendProjectile"]["count"] = json!(3);
    assert!(!valid(e, "lux", 3));
    let mut e = slot("lux", 3);
    binding(&mut e, "field")["triggers"] = json!(["OnProjectileHit"]);
    assert!(!valid(e, "lux", 3));
}

#[test]
fn unit_filters_are_distinct_from_effect_recipients() {
    let m = slot("morgana", 3);
    let d = slot("darius", 4);
    for (s, team) in [(&m, "Ally"), (&d, "Enemy")] {
        assert_eq!(s["target_type"], "Unit");
        assert_eq!(s["target_filter"], json!({"team":team,"kinds":["Hero"]}));
    }
    for filter in [
        Value::Null,
        json!({"team":"Ally"}),
        json!({"kinds":["Hero"]}),
        json!({"team":"Ally","kinds":[]}),
        json!({"team":"Ally","kinds":["Invalid"]}),
        json!({"team":"Enemy","kinds":["Hero"]}),
    ] {
        let mut bad = m.clone();
        bad["target_filter"] = filter;
        assert!(!valid(bad, "morgana", 3));
    }
    let mut q = slot("lux", 1);
    q["target_filter"] = m["target_filter"].clone();
    assert!(!valid(q, "lux", 1));
    let mut old = d;
    old["target"] = json!("Enemy");
    assert!(!valid(old, "darius", 4));
}

#[test]
fn required_triggers_optional_conjunctive_conditions() {
    let mut q = slot("lux", 1);
    binding(&mut q, "root")
        .as_object_mut()
        .unwrap()
        .remove("conditions");
    assert!(valid(q.clone(), "lux", 1));
    binding(&mut q, "root")["conditions"] = json!([]);
    assert!(valid(q.clone(), "lux", 1));
    for (name, value) in [
        ("trigger", json!("OnProjectileHit")),
        ("condition", json!("Hero")),
        ("triggers", json!([])),
        ("triggers", json!("OnProjectileHit")),
        ("triggers", json!(["OnProjectileHit", "OnProjectileHit"])),
        ("conditions", json!("Hero")),
        ("conditions", json!(["Unknown"])),
        ("basic_effects", json!([])),
        ("from", json!("absent")),
        ("from", json!("damage")),
    ] {
        let mut bad = q.clone();
        binding(&mut bad, "root")[name] = value.clone();
        assert!(!valid(bad, "lux", 1), "{name} = {value}");
    }
    for field in ["from", "triggers"] {
        let mut bad = q.clone();
        binding(&mut bad, "root")
            .as_object_mut()
            .unwrap()
            .remove(field);
        assert!(!valid(bad, "lux", 1), "missing {field}");
    }
}

#[test]
fn area_ref_is_an_operand_not_a_listener() {
    let mut e = slot("lux", 3);
    assert_eq!(binding(&mut e, "field")["from"], "launch");
    assert_eq!(
        binding(&mut e, "vision")["triggers"],
        json!(["OnAreaStart"])
    );
    assert_eq!(
        binding(&mut e, "detonate")["target"],
        json!({"ref":"field"})
    );
    assert!(binding(&mut e, "detonate").get("from").is_none());
    assert!(valid(e.clone(), "lux", 3));
    for (rule, field, val) in [
        ("field", "from", json!("field")),
        ("detonate", "from", json!("field")),
        ("launch", "from", json!("field")),
        ("detonate", "target", json!({"ref":"launch"})),
        ("detonate", "target", json!({"ref":"missing"})),
        ("detonate", "target", json!("Ground")),
        ("vision", "from", json!("launch")),
        ("damage", "from", json!("launch")),
        ("damage", "target", json!({"ref":"field"})),
        ("damage", "conditions", json!([{"EndReasonIn":[]}])),
    ] {
        let mut bad = e.clone();
        binding(&mut bad, rule)[field] = val.clone();
        assert!(!valid(bad, "lux", 3), "{rule} {field}={val}");
    }
    e["effects"].as_array_mut().unwrap().reverse();
    assert!(valid(e, "lux", 3), "forward references must resolve");
}

#[test]
fn release_and_recast_are_independent_entries() {
    let mut r = slot("ahri", 4);
    assert_eq!(
        binding(&mut r, "rush")["triggers"],
        json!(["OnRelease", "OnRecast"])
    );
    assert_eq!(binding(&mut r, "volley")["from"], "rush");
    assert_eq!(binding(&mut r, "damage")["from"], "volley");
    assert!(r["recast"].get("action").is_none());
    assert!(valid(r.clone(), "ahri", 4));
    for (name, val) in [
        ("action", json!("RepeatRelease")),
        ("period_ms", json!(0)),
        ("max_recasts", json!(1)),
    ] {
        let mut bad = r.clone();
        bad["recast"][name] = val;
        assert!(!valid(bad, "ahri", 4));
    }
    binding(&mut r, "volley")["from"] = json!("damage");
    assert!(!valid(r, "ahri", 4));
    let mut w = slot("ahri", 2);
    assert_eq!(binding(&mut w, "damage")["from"], "flames");
    let selection =
        &mut binding(&mut w, "flames")["basic_effects"][0]["SendProjectile"]["selection"];
    selection["base_hit_ref"] = json!("haste");
    assert!(!valid(w, "ahri", 2));
}

#[test]
fn compiled_listeners_use_the_producer_and_merge_sibling_tags() {
    use crate::actions::EventIndex;
    let mut s = slot("lux", 1);
    let mut second = binding(&mut s, "launch").clone();
    second["key"] = json!("second");
    let mut other = binding(&mut s, "root").clone();
    other["key"] = json!("other");
    other["from"] = json!("second");
    other["triggers"] = json!(["OnProjectileHit", "OnSpellHit"]);
    s["effects"].as_array_mut().unwrap().extend([second, other]);
    let def: Ability = serde_json::from_value(s).unwrap();
    let idx = EventIndex::compile(&def.effects).unwrap();
    let id = |key: &str| def.effects.iter().position(|e| e.key == key).unwrap() as u8;
    assert_eq!(
        idx.listeners(None, &[Trigger::OnRelease]),
        (1 << id("launch")) | (1 << id("second"))
    );
    for tags in [
        &[Trigger::OnProjectileHit, Trigger::OnSpellHit],
        &[Trigger::OnSpellHit, Trigger::OnProjectileHit],
    ] {
        assert_eq!(idx.listeners(Some(id("second")), tags), 1 << id("other"));
        assert_eq!(
            idx.listeners(Some(id("launch")), tags),
            (1 << id("damage")) | (1 << id("root"))
        );
        assert_eq!(idx.listeners(None, tags), 0);
    }
}

#[test]
fn compile_rejects_cycles_even_through_implicit_end_area() {
    use crate::actions::EventIndex;
    let mut s = slot("lux", 3);
    let mut end = binding(&mut s, "detonate").clone();
    end["key"] = json!("again");
    end["triggers"] = json!(["OnAreaEnd"]);
    end["from"] = json!("field");
    s["effects"].as_array_mut().unwrap().push(end);
    let def: Ability = serde_json::from_value(s).unwrap();
    let err = EventIndex::compile(&def.effects).unwrap_err();
    assert!(err.contains("again") && err.contains("cycle"), "{err}");
    let mut s = slot("lux", 1);
    let start = binding(&mut s, "launch");
    start["from"] = json!("launch");
    start["triggers"] = json!(["OnProjectileHit"]);
    let def: Ability = serde_json::from_value(s).unwrap();
    assert!(
        EventIndex::compile(&def.effects)
            .unwrap_err()
            .contains("cycle")
    );
}

#[test]
fn graph_export_matches_live_v3_definitions_and_action_owners() {
    let graph: Value =
        serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/skill_graphs.json"))).unwrap();
    let rows = graph["spells"].as_array().unwrap();
    assert_eq!(rows.len(), 5 * Champion::COUNT);
    for kit in books() {
        for (slot, s) in kit["spells"].as_array().unwrap().iter().enumerate() {
            let row = rows
                .iter()
                .find(|v| {
                    v["champion"] == kit["key"] && v["slot"] == ["P", "Q", "W", "E", "R"][slot]
                })
                .unwrap();
            let nodes = row["rules"].as_array().unwrap();
            assert_eq!(nodes.len(), s["effects"].as_array().unwrap().len());
            for (i, node) in nodes.iter().enumerate() {
                let r = &s["effects"][i];
                assert_eq!(node["key"], r["key"]);
                assert_eq!(node["id"], i);
                assert_eq!(node["triggers"], r["triggers"]);
                if r["from"].is_string() {
                    assert_eq!(
                        nodes[node["from"].as_u64().unwrap() as usize]["key"],
                        r["from"]
                    );
                } else {
                    assert!(node["from"].is_null())
                }
                let ops = node["operations"].as_array().unwrap();
                assert_eq!(ops.len(), r["basic_effects"].as_array().unwrap().len());
                for (op, raw) in ops.iter().zip(r["basic_effects"].as_array().unwrap()) {
                    assert_eq!(
                        op["kind"],
                        raw.as_object().unwrap().keys().next().unwrap().as_str()
                    );
                    assert!(op["system"].as_str().is_some_and(|x| x.ends_with("System")));
                }
                if r["key"] == "detonate" && kit["key"] == "lux" {
                    assert_eq!(
                        nodes[node["target_ref"].as_u64().unwrap() as usize]["key"],
                        "field"
                    );
                    assert_eq!(ops[0]["system"], "AreaSystem");
                }
            }
        }
    }
}
