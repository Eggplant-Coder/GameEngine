#[path = "../fingerprint.rs"]
mod fingerprint;
#[test]
fn source_notes_and_indicator_do_not_change_real_combat_rules() {
    let catalog = sim_core::read_catalog(sim_core::PACK).unwrap();
    let hero_ids = sim_core::Champion::ALL.map(|c| c.key());
    let mut t = serde_json::to_value(catalog).unwrap();
    let original = fingerprint::canonical_catalog(t.clone(), &hero_ids);
    t["lane"]["assumptions"]["source"] = json!("edited documentation only");
    t["kits"][0]["spells"][1]["indicator"] = json!("display only");
    assert!(original == fingerprint::canonical_catalog(t.clone(), &hero_ids));
    t["kits"][0]["spells"][1]["cd"][0] =
        json!(t["kits"][0]["spells"][1]["cd"][0].as_f64().unwrap() + 1.);
    assert!(original != fingerprint::canonical_catalog(t, &hero_ids));
}
use serde_json::json;
#[test]
fn visibility_defaults_are_equivalent_but_detection_and_occlusion_are_gameplay() {
    let canonical = |vision: serde_json::Value| {
        fingerprint::canonical_catalog(
            json!({
                "champions":[],"items":[],
                "kits":[{"key":"nasus","spells":[{"effects":[{"basic_effects":[{"Vision":vision}]}]}]}]
            }),
            &["nasus"],
        )
    };
    let radius = canonical(json!({"radius":200}));
    assert_eq!(
        radius,
        canonical(json!({"radius":200,"detection":"Standard","occlusion":"RadiusOnly"}))
    );
    assert_ne!(
        radius,
        canonical(json!({"radius":200,"detection":"TrueSight"}))
    );
    assert_ne!(
        radius,
        canonical(json!({"radius":200,"occlusion":"LineOfSight"}))
    );
}
#[test]
fn active_values_and_priority_are_hashed_but_provenance_is_not() {
    let source = json!({"champions":[{"key":"a","hp":1,"source":{"url":"url"}},{"key":"reserve","hp":2}],"kits":[{"key":"a","spells":[{"name":"label","effects":[1,2]}]}],"items":[],"lane":{"sources":{"a":42},"speed":33}});
    let digest = |t| fingerprint::canonical_catalog(t, &["a"]);
    let mut t = source.clone();
    t["champions"][0]["source"]["url"] = json!("new");
    t["champions"][1]["hp"] = json!(0);
    t["kits"][0]["spells"][0]["name"] = json!("translated");
    assert_eq!(digest(source.clone()), digest(t.clone()));
    t["kits"][0]["spells"][0]["effects"] = json!([2, 1]);
    assert_ne!(digest(source.clone()), digest(t));
    let mut t = source.clone();
    t["champions"][0]["hp"] = json!(2);
    assert_ne!(digest(source.clone()), digest(t));
    let mut t = source.clone();
    t["lane"]["speed"] = json!(34);
    assert_ne!(digest(source), digest(t));
}
