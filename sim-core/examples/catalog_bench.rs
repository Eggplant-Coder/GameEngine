//! Measure independent file opens, verified decoding and index construction.
//! "first" means first request in this process, without flushing OS file caches.
#![forbid(unsafe_code)]
use serde_json::json;
use sim_core::{Catalog, Champion, PACK, read_catalog};
use std::{collections::BTreeMap, fs, hint::black_box, path::Path, time::Instant};

fn measure(use_json: bool) -> [u64; 5] {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let now = Instant::now();
    let files = if use_json {
        [
            "champions",
            "abilities",
            "items",
            "lane",
            "jungle",
            "general",
            "objectives",
        ]
        .into_iter()
        .map(|p| fs::read(root.join(format!("content/{p}.json"))).unwrap())
        .collect()
    } else {
        vec![fs::read(root.join("play/rules.ldb")).unwrap()]
    };
    let loaded = Instant::now();
    let def = if use_json {
        let c = Catalog {
            champions: serde_json::from_slice(&files[0]).unwrap(),
            kits: serde_json::from_slice(&files[1]).unwrap(),
            items: serde_json::from_slice(&files[2]).unwrap(),
            lane: serde_json::from_slice(&files[3]).unwrap(),
            jungle: serde_json::from_slice(&files[4]).unwrap(),
            general: serde_json::from_slice(&files[5]).unwrap(),
            objectives: serde_json::from_slice(&files[6]).unwrap(),
        };
        assert!(c.valid());
        c
    } else {
        read_catalog(&files[0]).unwrap()
    };
    let decoded = Instant::now();
    let mut kits = std::array::from_fn::<_, { Champion::COUNT }, _>(|_| None);
    for kit in def.kits {
        let index = Champion::from_key(&kit.key).unwrap() as usize;
        kits[index] = Some(kit);
    }
    let items: BTreeMap<_, _> = def.items.into_iter().map(|it| (it.id, it)).collect();
    let indexed = Instant::now();
    assert!(black_box(&kits).iter().all(Option::is_some));
    assert!(black_box(&items).contains_key(&1055));
    assert!(def.champions.iter().any(|row| row.key == "ashe"));
    [
        files.iter().map(Vec::len).sum::<usize>() as u64,
        (loaded - now).as_nanos() as u64,
        (decoded - loaded).as_nanos() as u64,
        (indexed - decoded).as_nanos() as u64,
        (indexed - now).as_nanos() as u64,
    ]
}
fn main() {
    let times = 101;
    let mut results = [vec![], vec![]];
    for i in 0..times {
        for k in [i % 2, 1 - i % 2] {
            results[k].push(measure(k == 0))
        }
    }
    let rules = sim_core::shared_rules();
    let hash = rules
        .hash
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    assert_eq!(fs::read(root.join("play/rules.ldb")).unwrap(), PACK);
    println!(
        "{}",
        json!({"columns":["bytes","read_ns","verified_decode_ns","index_ns","total_ns"],
      "runs":times,"pid":std::process::id(),"rules":hash,"json":results[0],"ldb":results[1]})
    );
}
