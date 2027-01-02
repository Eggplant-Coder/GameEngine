//! Database rows, playable IDs and the ten occupants of one match are distinct.
use crate::*;
use serde_json::{Value, json};

#[test]
fn own_stack_display_does_not_truncate_permanent_kills_or_keep_expired_blink_costs() {
    let mut cfg = Config::rift(123);
    cfg.roster[1] = Champion::Nasus;
    cfg.roster[3] = Champion::Veigar;
    cfg.roster[8] = Champion::Kassadin;
    let mut w = World::new(Route::new(1, 1), cfg).unwrap();
    for i in [1, 3] {
        w.s.heroes[i].permanent_stacks = 320;
        assert_eq!(w.observe(i as u8).unwrap().me.stacks, 320);
    }
    w.s.heroes[8].runtime.stacks = 3;
    w.s.heroes[8].runtime.expires = 2;
    assert_eq!(w.observe(8).unwrap().me.stacks, 3);
    w.step_ticks(2).unwrap();
    assert_eq!(w.observe(8).unwrap().me.stacks, 0);
}

#[test]
fn fifteen_playable_champions_keep_ten_seats_and_the_original_wire_ids() {
    let additions = ["nasus", "amumu", "kassadin", "blitzcrank", "veigar"];
    let rules = shared_rules();
    let mut cfg = Config::rift(3510402581);
    assert_eq!(cfg.roster, DEFAULT_ROSTER);
    assert_eq!(SEATS, 10);
    for (seat, original) in Champion::ALL[..SEATS].iter().enumerate() {
        assert_eq!(Champion::from_id(seat as u8), Some(*original));
    }
    let reserve: Vec<Kit> =
        bincode::deserialize(include_bytes!(concat!(env!("OUT_DIR"), "/reserve.ldb"))).unwrap();
    for (i, key) in additions.into_iter().enumerate() {
        let c = Champion::from_key(key).unwrap_or_else(|| panic!("{key} not registered"));
        assert_eq!(Champion::from_id(10 + i as u8), Some(c));
        assert_eq!(rules.champions[c as usize].key, key);
        assert!(!reserve.iter().any(|kit| kit.key == key));
        let kit = &rules.kits[c as usize];
        assert_eq!(kit.key, key);
        for (index, spell) in kit.spells.iter().enumerate() {
            assert!(spell.index.is_some());
            spell.validate(key, index).unwrap();
        }
        cfg.roster[[1, 7, 3, 9, 8][i]] = c;
    }
    let mut w = World::new(Route::new(1, 1), cfg).unwrap();
    assert!(w.rules.candidates.is_empty());
    for (i, expected) in cfg.roster.iter().enumerate() {
        assert_eq!(w.s.heroes[i].champion, *expected);
    }
    w.step_ticks(90).unwrap();
    let other = World::restore(w.route(), &w.snapshot().unwrap()).unwrap();
    assert_eq!(other.hash(), w.hash());
}

fn pack_with_spare_stats() -> Result<Catalog, serde_json::Error> {
    // Deserialize through the authoring boundary. This fails on a fixed-size
    // [ChampionDef; SEATS] even if an extra slot is never selected.
    let mut data = serde_json::to_value(read_catalog(PACK).unwrap()).unwrap();
    let stats = data["champions"].as_array_mut().unwrap();
    let mut spare = stats[0].clone();
    spare["key"] = json!("fixture_spare");
    spare["ms"] = json!(999.);
    stats.insert(0, spare);
    serde_json::from_value(data)
}

#[test]
fn extra_stats_do_not_change_match_size_or_grant_a_pick() {
    let original = read_catalog(PACK).unwrap();
    let c = pack_with_spare_stats().expect("champion table must accept more rows than seats");
    assert_eq!(c.champions.len(), original.champions.len() + 1);
    assert!(c.valid());
    let mut w = World::new(Route::new(1, 1), Config::fixture(7)).unwrap();
    crate::duels::install_test_catalog(&mut w, c);
    assert_eq!(w.s.heroes.len(), 10);
    assert_eq!(
        w.s.heroes
            .iter()
            .filter(|h| w.s.units[h.id].team == Team::Blue)
            .count(),
        5
    );
    assert_eq!(
        w.s.heroes
            .iter()
            .filter(|h| w.s.units[h.id].team == Team::Red)
            .count(),
        5
    );
    for h in &w.s.heroes {
        let def = &w.rules.champions[h.champion as usize];
        assert_eq!(def.key, h.champion.key());
        assert_ne!(def.ms, 999.);
    }
    assert_eq!(w.rules.champion_by_key("fixture_spare").unwrap().ms, 999.);
    assert!(w.rules.champion_by_key("missing").is_none());
    assert_eq!(w.rules.champion_by_key("ashe").unwrap().key, "ashe");
    assert_eq!(w.rules.kits.len(), Champion::COUNT);
    assert!(serde_json::from_str::<Champion>("\"fixture_spare\"").is_err());
}

#[test]
fn reversing_stats_and_rotating_kits_cannot_change_ids_or_gameplay() {
    let mut c = read_catalog(PACK).unwrap();
    c.champions.reverse();
    c.kits.rotate_left(3);
    let mut cfg = Config::rift(431);
    cfg.roster[0] = Champion::Vi;
    cfg.roster[9] = Champion::Ashe;
    let mut w = World::new(Route::new(2, 1), cfg).unwrap();
    crate::duels::install_test_catalog(&mut w, c);
    let standard = shared_rules();
    for champion in Champion::ALL {
        let def = &w.rules.champions[champion as usize];
        assert_eq!(def.key, champion.key());
        assert_eq!(
            w.rules.passive(champion).name,
            standard.passive(champion).name
        );
        for s in Slot::ALL {
            assert_eq!(
                w.rules.spell(champion, s).unwrap().name,
                standard.spell(champion, s).unwrap().name
            );
        }
    }
    for i in 0..10 {
        w.refresh_stats(i);
        let id = w.actor(i as u8);
        assert_eq!(
            w.s.units[id].ms,
            standard.champions[cfg.roster[i] as usize].ms
        );
    }
}

#[test]
fn duplicate_rows_and_incomplete_playable_data_are_rejected() {
    let mut c = read_catalog(PACK).unwrap();
    c.kits.pop();
    assert!(!c.valid());
    let mut c = pack_with_spare_stats().unwrap();
    c.champions[0].key = c.champions[1].key.clone();
    assert!(!c.valid());
    let mut c = pack_with_spare_stats().unwrap();
    c.champions[0].key.clear();
    assert!(!c.valid());
    let mut c = read_catalog(PACK).unwrap();
    c.champions[0].key = "other".into();
    assert!(!c.valid());
}

fn request(session: &mut Session, input: Value) -> Value {
    serde_json::from_slice(&session.request(&serde_json::to_vec(&input).unwrap())).unwrap()
}
#[test]
fn describe_has_a_separate_playable_registry_and_fixed_default_roster() {
    let expected = json!([
        "Garen", "MasterYi", "Ahri", "Ashe", "Leona", "Darius", "Vi", "Lux", "Ezreal", "Morgana"
    ]);
    let mut session = Session::default();
    let desc = request(&mut session, json!({"op":"describe"}));
    assert_eq!(desc["seats"], 10);
    assert_eq!(desc["roster"], expected);
    assert_eq!(desc["champions"], json!(Champion::ALL));
    assert_eq!(json!(Config::rift(0).roster), expected);
    for n in [9, 10, 11] {
        let reply = request(
            &mut session,
            json!({"op":"create","map":"Rift","seed":77,"roster":vec!["Vi";n]}),
        );
        assert_eq!(reply.get("route").is_some(), n == 10, "{reply}");
    }
    let mut bad = vec!["Vi"; 10];
    bad[9] = "fixture_spare";
    assert_eq!(
        request(
            &mut session,
            json!({"op":"create","seed":3,"map":"Rift","roster":bad})
        )["error"],
        "InvalidCommand"
    );
}

#[test]
fn binary_catalog_capacity_is_independent_of_the_one_byte_pick_id() {
    use sha2::{Digest, Sha256};
    let mut c = read_catalog(PACK).unwrap();
    let base = serde_json::to_value(&c.champions[0]).unwrap();
    for n in (0..300).rev() {
        let mut row = base.clone();
        row["key"] = json!(format!("unused_{n}"));
        row["hp"] = json!(1000 + n);
        c.champions.push(serde_json::from_value(row).unwrap());
    }
    let total = c.champions.len();
    let payload = bincode::serialize(&c).unwrap();
    let mut bytes = PACK[..12].to_vec();
    bytes.extend((payload.len() as u32).to_le_bytes());
    bytes.extend(Sha256::digest(&payload));
    bytes.extend(payload);
    let rules = Rules::from_validated(read_catalog(&bytes).unwrap(), [1; 32]);
    assert_eq!(rules.champions.len(), total);
    assert_eq!(rules.kits.len(), Champion::COUNT);
    assert_eq!(rules.champion_by_key("unused_299").unwrap().hp, 1299.);
    let spawned = state::State::fixture(Config::fixture(1), &rules);
    assert_eq!(spawned.heroes.len(), 10);
    for (h, expected) in spawned.heroes.iter().zip(DEFAULT_ROSTER) {
        assert_eq!(h.champion, expected);
        assert_eq!(
            spawned.units[h.id].hp,
            shared_rules().champions[expected as usize].hp
        );
    }
    for n in 0..=u8::MAX {
        assert_eq!(
            Champion::from_id(n),
            Champion::ALL.get(usize::from(n)).copied()
        );
    }
    bytes[..4].copy_from_slice(b"LDB9");
    bytes[4..8].copy_from_slice(&9u32.to_le_bytes());
    assert!(matches!(read_catalog(&bytes), Err(Reject::WrongVersion)));
}

#[test]
fn wiki_catalog_preserves_missing_projectiles_resources_and_real_zeroes() {
    let rules = shared_rules();
    let row = |name: &str| {
        serde_json::to_value(rules.champion_by_key(name).expect("missing wiki champion")).unwrap()
    };
    assert!(rules.champions.len() >= 173);
    for key in ["jinx", "jayce", "aphelios"] {
        let entry = row(key);
        assert_eq!(entry.get("missile"), Some(&Value::Null), "{key}");
    }
    assert_eq!(row("senna")["missile"], json!(0.));
    assert_eq!(row("jhin")["as_ratio"], json!(0.));
    assert_eq!(row("ashe")["missile"], json!(2500.));
    assert_eq!(row("akali")["mana"], json!(0.));
    assert_eq!(row("akali")["other_resource"]["kind"], "Energy");
    assert_eq!(row("akali")["other_resource"]["base"], json!(200.));
    assert_eq!(row("akali")["other_resource"]["regen5"], json!(50.));
    assert_eq!(row("kled")["hp"], json!(810.));
    assert_eq!(row("gnar")["range"], json!(175.));
    assert!(rules.champion_by_key("megagnar").is_none());
    assert!(rules.champion_by_key("kledandskaarl").is_none());
}

#[test]
fn unavailable_missile_is_rejected_for_a_playable_champion() {
    let mut c = pack_with_spare_stats().unwrap();
    let mut raw = serde_json::to_value(&c.champions[0]).unwrap();
    raw["missile"] = Value::Null;
    c.champions[0] = serde_json::from_value(raw).unwrap();
    assert!(c.valid());
    let index = c.champions.iter().position(|d| d.key == "ashe").unwrap();
    let mut raw = serde_json::to_value(&c.champions[index]).unwrap();
    raw["missile"] = Value::Null;
    c.champions[index] = serde_json::from_value(raw).unwrap();
    assert!(!c.valid());
}
