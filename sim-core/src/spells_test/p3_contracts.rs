use super::*;

// Audit exact, unmodified slots. Never let a success on one path turn a
// rejection on the selected production path into a pass.
#[test]
fn compare_live_and_reserve_contracts_against_r002() {
    let live = read_catalog(PACK).unwrap();
    let reserve: Vec<Kit> =
        bincode::deserialize(include_bytes!(concat!(env!("OUT_DIR"), "/reserve.ldb"))).unwrap();
    let mut changes = vec![];
    let mut accepted = vec![];
    for kit in live.kits.iter().chain(&reserve) {
        for (slot, spell) in kit.spells.iter().enumerate() {
            let key = format!("{}.{}", kit.key, ["P", "Q", "W", "E", "R"][slot]);
            let old = spell.validate_legacy(&kit.key, slot);
            let now = spell.validate(&kit.key, slot);
            if old.is_ok() != now.is_ok() {
                assert!(old.is_err() && now.is_ok(), "{key}: {now:?}");
                changes.push(key.clone());
            }
            if DEFAULT_ROSTER.iter().any(|c| c.key() == kit.key) {
                assert!(old.is_ok() && now.is_ok(), "{key}");
            } else if now.is_ok() {
                assert!(
                    Champion::from_key(&kit.key).is_some(),
                    "unregistered complete slot {key}"
                );
                accepted.push(key);
            }
        }
    }
    changes.sort();
    assert_eq!(
        changes,
        [
            "amumu.E",
            "amumu.P",
            "amumu.R",
            "amumu.W",
            "blitzcrank.E",
            "blitzcrank.P",
            "blitzcrank.Q",
            "blitzcrank.R",
            "blitzcrank.W",
            "kassadin.E",
            "kassadin.P",
            "kassadin.Q",
            "kassadin.R",
            "kassadin.W",
            "nasus.E",
            "nasus.P",
            "nasus.Q",
            "nasus.R",
            "nasus.W",
            "veigar.R"
        ]
    );
    accepted.sort();
    assert_eq!(
        accepted,
        [
            "amumu.E",
            "amumu.P",
            "amumu.Q",
            "amumu.R",
            "amumu.W",
            "blitzcrank.E",
            "blitzcrank.P",
            "blitzcrank.Q",
            "blitzcrank.R",
            "blitzcrank.W",
            "kassadin.E",
            "kassadin.P",
            "kassadin.Q",
            "kassadin.R",
            "kassadin.W",
            "nasus.E",
            "nasus.P",
            "nasus.Q",
            "nasus.R",
            "nasus.W",
            "veigar.E",
            "veigar.P",
            "veigar.Q",
            "veigar.R",
            "veigar.W"
        ]
    );
}
