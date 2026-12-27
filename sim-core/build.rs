#![forbid(unsafe_code)]
#[allow(dead_code)]
#[path = "src/actions.rs"]
mod actions;
#[path = "src/catalog.rs"]
mod catalog;
#[allow(dead_code)]
#[path = "src/clock.rs"]
mod clock;
#[allow(dead_code)]
#[path = "src/definitions.rs"]
mod definitions;
#[allow(dead_code)]
#[path = "src/graph.rs"]
mod graph;
#[allow(dead_code)]
#[path = "src/item_contracts.rs"]
mod item_contracts;
#[allow(dead_code)]
#[path = "src/parameters.rs"]
mod parameters;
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
            let idx = graph::EventIndex::build(&spell.effects);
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
        for (i, spell) in kit.spells.iter().enumerate() {
            graph::EventIndex::compile(&spell.effects).unwrap_or_else(|e| {
                panic!(
                    "content/abilities.json {}.{}: {e}",
                    kit.key,
                    ["P", "Q", "W", "E", "R"][i]
                )
            });
        }
    }
    if !tables.valid() {
        for kit in &tables.kits {
            for (slot, spell) in kit.spells.iter().enumerate() {
                assert!(
                    spell.valid(&kit.key, slot),
                    "invalid content/abilities.json rule for {} {} ({}) with effects {:?}",
                    kit.key,
                    ["P", "Q", "W", "E", "R"][slot],
                    spell.name,
                    spell.effects.iter().map(|e| &e.key).collect::<Vec<_>>()
                );
            }
        }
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
    // Any change to the simulation, numeric inputs or embedded terrain invalidates old snapshots.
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
