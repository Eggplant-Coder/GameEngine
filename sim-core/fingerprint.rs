use serde_json::Value;

// This view is computed from validated structs, after defaults have been applied.
// Keep execution order inside a kit. Top-level registries are resolved by key.
pub fn canonical_catalog(mut data: Value, ids: &[&str]) -> Value {
    // Keep the LDB16 meaning of ordinary radius-based areas. Only normalize
    // the unmodified defaults. Non-default detection or line of sight stays
    // in the canonical input and changes the fingerprint.
    fn vision_defaults(row: &mut Value) {
        let Some(rules) = row.get_mut("effects").and_then(Value::as_array_mut) else {
            return;
        };
        for rule in rules {
            let Some(ops) = rule.get_mut("basic_effects").and_then(Value::as_array_mut) else {
                continue;
            };
            for op in ops {
                if let Some(v) = op.get_mut("Vision").and_then(Value::as_object_mut) {
                    if v.get("detection").and_then(Value::as_str) == Some("Standard") {
                        v.remove("detection");
                    }
                    if v.get("occlusion")
                        .is_some_and(|o| o.is_null() || o.as_str() == Some("RadiusOnly"))
                    {
                        v.remove("occlusion");
                    }
                }
            }
        }
    }
    for table in ["champions", "kits"] {
        let rows = data[table].as_array_mut().unwrap();
        rows.retain(|row| ids.contains(&row["key"].as_str().unwrap()));
        rows.sort_by_key(|row| ids.iter().position(|k| Some(*k) == row["key"].as_str()));
        for row in rows {
            let row = row.as_object_mut().unwrap();
            row.remove("source");
            if let Some(spells) = row.get_mut("spells") {
                for s in spells.as_array_mut().unwrap() {
                    vision_defaults(s);
                    // LDB15 omitted the implicit cast-time default. Preserve the
                    // semantic fingerprint and hash every non-default policy.
                    if s["cooldown_start"] == "OnCast" {
                        s.as_object_mut().unwrap().remove("cooldown_start");
                    }
                    s.as_object_mut().unwrap().remove("name");
                    s.as_object_mut().unwrap().remove("indicator");
                }
            }
        }
    }
    let items = data["items"].as_array_mut().unwrap();
    items.sort_by_key(|i| i["id"].as_u64());
    for item in items {
        vision_defaults(item);
        let item = item.as_object_mut().unwrap();
        item.remove("name");
        item.remove("source");
    }
    for group in ["general", "lane", "jungle", "objectives"] {
        if let Some(table) = data.get_mut(group).and_then(Value::as_object_mut) {
            table.remove("sources");
            if group == "lane"
                && let Some(notes) = table.get_mut("assumptions").and_then(Value::as_object_mut)
            {
                notes.remove("source");
            }
            if group == "jungle"
                && let Some(monsters) = table.get_mut("monsters").and_then(Value::as_array_mut)
            {
                for row in monsters {
                    row.as_object_mut().unwrap().remove("source");
                }
            }
        }
    }
    data
}
