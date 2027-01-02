#![forbid(unsafe_code)]
#[allow(dead_code)]
#[path = "src/actions.rs"]
mod actions;
#[path = "src/bindings.rs"]
mod bindings;
#[path = "src/catalog.rs"]
mod catalog;
#[allow(dead_code)]
#[path = "src/clock.rs"]
mod clock;
#[allow(dead_code)]
#[path = "src/composition.rs"]
mod composition;
#[allow(dead_code)]
#[path = "src/definitions.rs"]
mod definitions;
mod fingerprint;
#[allow(dead_code)]
#[path = "src/graph.rs"]
mod graph;
#[allow(dead_code)]
#[path = "src/item_contracts.rs"]
mod item_contracts;
#[allow(dead_code)]
#[path = "src/parameters.rs"]
mod parameters;
#[allow(dead_code)]
#[path = "src/phases.rs"]
mod phases;
#[allow(dead_code)]
#[path = "src/policies.rs"]
mod policies;
#[path = "src/reserve.rs"]
mod reserve;
#[allow(dead_code)]
#[path = "src/roster.rs"]
mod roster;
#[allow(dead_code)]
#[path = "src/spell_contracts.rs"]
mod spell_contracts;
use sha2::{Digest, Sha256};
use std::{env, fs, path::PathBuf};

fn content(path: &str) -> Vec<u8> {
    println!("cargo:rerun-if-changed={path}");
    fs::read(path).unwrap_or_else(|e| panic!("cannot load {path}: {e}"))
}
// Emit presentation metadata from the same checked edges and typed operations.
// The runtime pack and every World remain independent of this display file.
fn skill_graphs(kits: &[catalog::Kit], hash: &str) -> serde_json::Value {
    use serde_json::json;
    let mut spells = Vec::new();
    for kit in kits {
        for (slot, spell) in kit.spells.iter().enumerate() {
            let idx = kit
                .compile_slot(slot)
                .expect("validated ability graph and kit references");
            let rules: Vec<_> = spell
                .effects
                .iter()
                .enumerate()
                .map(|(id, e)| {
                    let operations: Vec<_> = e
                        .basic_effects
                        .iter()
                        .map(|op| {
                            let value = serde_json::to_value(op).unwrap();
                            let kind = value.as_object().unwrap().keys().next().unwrap();
                            json!({"kind":kind,"system":op.system()})
                        })
                        .collect();
                    let mut rule = serde_json::to_value(idx.rules[id]).unwrap();
                    let fields = rule.as_object_mut().unwrap();
                    fields.insert("id".into(), json!(id));
                    fields.insert("key".into(), json!(e.key));
                    fields.insert("triggers".into(), json!(e.triggers));
                    fields.insert(
                        "listeners".into(),
                        json!(
                            e.events()
                                .map(definitions::Trigger::owner)
                                .collect::<Vec<_>>()
                        ),
                    );
                    fields.insert("operations".into(), json!(operations));
                    rule
                })
                .collect();
            spells.push(
                json!({"champion":kit.key,"slot":(["P","Q","W","E","R"][slot]),"rules":rules}),
            );
        }
    }
    json!({"schema_version":3,"rules_hash":hash,"spells":spells})
}

fn compatibility(
    roles: &serde_json::Value,
    tables: &catalog::Catalog,
    groups: &serde_json::Map<String, serde_json::Value>,
    dir: &std::path::Path,
) {
    use serde_json::{Value, json};
    let v: Value = serde_json::from_slice(&content("../version.json")).unwrap();
    let release = &v["release"];
    let mut generated = String::new();
    for (name, n) in [
        ("R", &release["r"]),
        ("A", &release["a"]),
        ("B", &release["b"]),
        ("LOGIC_REVISION", &v["rules_logic_revision"]),
    ] {
        let number = u32::try_from(n.as_u64().unwrap()).unwrap();
        assert!(number > 0);
        generated.push_str(&format!("pub const {name}:u32={number};\n"));
    }
    fs::write(dir.join("version.rs"), generated).unwrap();
    let ids = roster::Champion::ALL.map(|id| id.key());
    let tables = fingerprint::canonical_catalog(serde_json::to_value(tables).unwrap(), &ids);
    let mut geo: Value = serde_json::from_slice(&content("../content/geometry.json")).unwrap();
    geo.as_object_mut().unwrap().remove("version");
    let map: Value =
        serde_json::from_slice(&content("../client/assets/maps/rift-nav.json")).unwrap();
    let nav = content("../client/assets/maps/rift-nav.bin");
    let section = |name: &str| {
        let v = &map["sections"][name];
        let start = v[0].as_u64().unwrap() as usize;
        let len = v[1].as_u64().unwrap() as usize;
        format!("{:x}", Sha256::digest(&nav[start..start + len]))
    };
    let effective = json!({
        "seat_roles": roles, "default_roster": roster::DEFAULT_ROSTER,
        "logic":v["rules_logic_revision"],"tick_ms":clock::TICK_MS,
        "champions":ids,"units":catalog::Kind::ALL,"groups":groups,"tables":tables,
        "geometry":geo,"grid":[map["width"],map["height"],map["cellSize"],map["minimum"],
        map["heightWidth"],map["heightHeight"],map["heightSpacing"],section("flags"),section("heights")]
    });
    let fingerprint = Sha256::new()
        .chain_update(b"rift-rules-v1\0")
        .chain_update(serde_json::to_vec(&effective).unwrap())
        .finalize();
    fs::write(dir.join("rules.fingerprint"), fingerprint).unwrap();
}

fn main() {
    let champions = content("../content/champions.json");
    let general = content("../content/general.json");
    let tables = catalog::Catalog {
        objectives: serde_json::from_slice(&content("../content/objectives.json")).unwrap(),
        jungle: serde_json::from_slice(&content("../content/jungle.json")).unwrap(),
        lane: serde_json::from_slice(&content("../content/lane.json")).unwrap(),
        kits: serde_json::from_slice(&content("../content/abilities.json"))
            .expect("invalid content/abilities.json"),
        items: serde_json::from_slice(&content("../content/items.json")).unwrap(),
        champions: serde_json::from_slice(&champions).unwrap(),
        general: serde_json::from_slice(&general).unwrap(),
    };
    for kit in &tables.kits {
        kit.validate_attack_delivery(&tables.champions)
            .unwrap_or_else(|e| panic!("content/abilities.json {e}"));
        for (i, spell) in kit.spells.iter().enumerate() {
            kit.cooldown_target(i)
                .unwrap_or_else(|e| panic!("content/abilities.json {e}"));
            spell
                .validate(&kit.key, i)
                .unwrap_or_else(|e| panic!("content/abilities.json {e}"));
        }
    }
    if !tables.valid() {
        for item in &tables.items {
            assert!(
                item_contracts::valid_item(item),
                "invalid item effect or attribute on {} ({})",
                item.name,
                item.id
            );
        }
        assert!(
            item_contracts::valid(&tables.items, &tables.jungle.companion_effects),
            "missing item or invalid companion effects"
        );
        panic!("missing sources or invalid catalog values");
    }
    let bytes = bincode::serialize(&tables).unwrap();
    let mut out = Vec::new();
    out.extend(catalog::PACK_MAGIC);
    out.extend(catalog::PACK_VERSION.to_le_bytes());
    out.extend(clock::TICK_MS.to_le_bytes());
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(Sha256::digest(&bytes));
    out.extend(bytes);
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let protocol: serde_json::Value =
        serde_json::from_slice(&content("../protocol/schema.json")).unwrap();
    let names = protocol["champions"]
        .as_array()
        .expect("champion ID registry");
    let canonical: Vec<_> = names
        .iter()
        .map(|name| name.as_str().expect("champion name").replace('_', ""))
        .collect();
    assert_eq!(
        serde_json::to_value(roster::Champion::ALL).unwrap(),
        serde_json::json!(canonical),
        "playable IDs must match the binary protocol, including order"
    );
    for (id, name) in roster::Champion::ALL.iter().zip(&canonical) {
        assert_eq!(
            id.key(),
            name.to_ascii_lowercase(),
            "champion keys must match protocol names"
        );
    }
    // Read the common seat order used by the wire clients and the browser.
    let roles = protocol["seat_roles"].as_array().unwrap();
    let names: Vec<_> = roles
        .iter()
        .map(|v| match v.as_str().unwrap() {
            "top" => "Role::Top",
            "jungle" => "Role::Jungle",
            "mid" => "Role::Mid",
            "bot" => "Role::Bot",
            "support" => "Role::Support",
            name => panic!("unknown role {name}"),
        })
        .collect();
    assert_eq!(names.len(), roster::TEAM_SIZE);
    assert_eq!(
        names
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        roster::TEAM_SIZE
    );
    fs::write(dir.join("seat_roles.rs"), format!("[{}]", names.join(", "))).unwrap();
    let roster_ids = roster::DEFAULT_ROSTER.map(|id| id as u8);
    fs::write(
        dir.join("roster.json"),
        serde_json::to_vec(&roster_ids).unwrap(),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(catalog::Kind::ALL).unwrap(),
        protocol["units"],
        "unit kind order must match the binary protocol"
    );
    let groups: serde_json::Map<_, _> = catalog::Kind::ALL
        .iter()
        .map(|kind| {
            (
                format!("{kind:?}"),
                serde_json::to_value(kind.group()).unwrap(),
            )
        })
        .collect();
    fs::write(
        dir.join("unit_groups.json"),
        serde_json::to_vec(&groups).unwrap(),
    )
    .unwrap();
    compatibility(&protocol["seat_roles"], &tables, &groups, &dir);
    fs::write(dir.join("rules.ldb"), out).unwrap();
    let draft_bytes = content("../content/reserve/abilities.json");
    let drafts: Vec<catalog::Kit> =
        serde_json::from_slice(&draft_bytes).expect("invalid reserve skills");
    reserve::validate(&drafts, &tables).expect("reserve graph contract");
    let encoded = bincode::serialize(&drafts).unwrap();
    let revision = format!("{:x}", Sha256::digest(&encoded));
    fs::write(dir.join("reserve.ldb"), &encoded).unwrap();
    let mut preview = skill_graphs(&drafts, &revision);
    preview["source_hash"] = format!("{:x}", Sha256::digest(&draft_bytes)).into();
    fs::write(
        dir.join("reserve_graphs.json"),
        serde_json::to_vec(&preview).unwrap(),
    )
    .unwrap();
    // Legacy build identity for exact LSB pairing. Never use it for snapshot or replay compatibility.
    // A change to a unit-test-only module cannot change a normal match.
    // Keep all non-test Rust source bytes, including module declarations.
    let lib = fs::read_to_string("src/lib.rs").unwrap();
    let lines: Vec<_> = lib.lines().collect();
    let test_files: std::collections::BTreeSet<_> = lines
        .windows(2)
        .filter(|p| p[0].trim() == "#[cfg(test)]")
        .filter_map(|p| p[1].trim().strip_prefix("mod ")?.strip_suffix(';'))
        .map(|name| format!("{name}.rs"))
        .collect();
    let mut paths: Vec<_> = fs::read_dir("src")
        .unwrap()
        .map(|v| v.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
        .filter(|p| !test_files.contains(p.file_name().unwrap().to_str().unwrap()))
        .collect();
    paths.sort();
    let mut hash = Sha256::new();
    hash.update(b"lanesight-v3-tick-ms");
    hash.update(fs::read(dir.join("rules.fingerprint")).unwrap());
    hash.update(fs::read(dir.join("version.rs")).unwrap());
    for source in [
        "../content/geometry.json",
        "../client/assets/maps/rift-nav.bin",
        "../client/assets/maps/rift-nav.json",
    ] {
        hash.update(Sha256::digest(content(source)));
    }
    for path in paths {
        hash.update(path.file_name().unwrap().to_str().unwrap().as_bytes());
        let source = String::from_utf8(content(path.to_str().unwrap()))
            .unwrap()
            .replace("\r\n", "\n");
        // Asset relocation does not change simulation rules. Canonicalize
        // just the include declarations to their original replay labels.
        // The actual input bytes are hashed separately above and below.
        let source = match path.file_name().and_then(|p| p.to_str()) {
            Some("navigation.rs") => source
                .replace(
                    "const META: &[u8] = include_bytes!",
                    "const META: &[u8] =\n    include_bytes!",
                )
                .replace(
                    "../../client/assets/maps/",
                    "../../../practice/web-lol-main/public/assets/maps/",
                ),
            Some("ldb.rs") => source.replace(
                "../../content/ashe.ldb",
                "../../../docs/engine/examples/ashe.ldb",
            ),
            _ => source,
        };
        hash.update(Sha256::digest(source));
    }
    hash.update(Sha256::digest(fs::read(dir.join("rules.ldb")).unwrap()));
    let digest = hash.finalize();
    fs::write(dir.join("rules.hash"), digest).unwrap();
    let graphs = skill_graphs(&tables.kits, &format!("{digest:x}"));
    fs::write(
        dir.join("skill_graphs.json"),
        serde_json::to_vec(&graphs).unwrap(),
    )
    .unwrap();
}
