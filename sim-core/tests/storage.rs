use sha2::{Digest, Sha256};
use sim_core::*;
const LDB: &[u8] = include_bytes!("../../content/ashe.ldb");
#[test]
fn typed_catalog_shared_between_worlds() {
    assert!(read_catalog(&PACK[..16]).is_err());
    let mut damaged = PACK.to_vec();
    damaged[60] ^= 2;
    assert!(read_catalog(&damaged).is_err());
    let conf = Config::fixture(9);
    let a = World::new(Route::new(1, 1), conf).unwrap();
    let b = World::new(Route::new(2, 1), conf).unwrap();
    assert!(a.shares_catalog(&b));
    for c in Champion::ALL {
        let k = &shared_rules().champions[c as usize];
        assert!(k.source.verified() && k.key == c.key());
    }
}
#[test]
fn tiny_and_dense_areas_match_full_scan() {
    let mut g = Grid::default();
    let mut result = vec![];
    for i in 0..700 {
        let p = Point::new((i % 5) as f64, (i % 27) as f64);
        g.insert(
            EntityId {
                slot: i,
                generation: 1,
            },
            Bounds::disc(p, 90.),
        );
    }
    g.query(Bounds::disc(Point::ZERO, 5.), &mut result);
    assert_eq!(result.len(), 700);
    assert_eq!(g.used(), 700);
    assert!(g.any(Bounds::disc(Point::ZERO, 0.), |id| id.slot == 699));
}

#[test]
fn ldb_is_checked_before_lookup() {
    let hash = LDB[32..64].try_into().unwrap();
    let p = Ldb::open(LDB, hash).unwrap();
    let w = p.spell(1, 2).unwrap();
    assert_eq!((w.windup, w.range, w.width, w.speed), (15, 1200, 20, 2000));
    assert_eq!(w.rank(1).unwrap().count, 7);
    assert_eq!(w.rank(5).unwrap().cooldown, 240);
    assert_eq!(w.rank(3).unwrap().angle_mdeg, 37000);
    assert!(w.rank(0).is_none() && w.rank(6).is_none());
    assert!(Ldb::open(LDB, [0; 32]).is_err());
    for n in 0..LDB.len() {
        assert!(Ldb::open(&LDB[..n], hash).is_err());
    }
    for k in [0, 4, 8, 12, 16, 20, 24, 28, 32, 64, 96, 128, 256, 385] {
        let mut x = LDB.to_vec();
        x[k] ^= 1;
        assert!(Ldb::open(&x, hash).is_err());
    }
    for (k, v) in [
        (132, u32::MAX),
        (136, u32::MAX),
        (164, 256),
        (324, 77),
        (356, 99),
        (328, 9),
    ] {
        let mut x = LDB.to_vec();
        x[k..k + 4].copy_from_slice(&u32::to_le_bytes(v));
        let sig = Sha256::digest(&x[128..]);
        x[64..96].copy_from_slice(&sig);
        assert!(Ldb::open(&x, hash).is_err(), "invalid field at {k}");
    }
}
#[test]
fn recycled_slot_never_aliases_previous_life() {
    let mut p = Pool::new(1);
    let ids: Vec<_> = (0..4097).map(|i| p.insert(i)).collect();
    for i in (0..4097).step_by(2) {
        assert_eq!(p.remove(ids[i]), Some(i));
    }
    assert!(p.valid());
    for i in 0..2049 {
        let _ = p.insert(10000 + i);
    }
    for (i, &id) in ids.iter().enumerate() {
        if i % 2 == 0 {
            assert!(p.get(id).is_none());
            assert!(p.remove(id).is_none())
        } else {
            assert_eq!(p[id], i)
        }
    }
    assert!(p.valid())
}
#[test]
fn grid_equals_exhaustive_swept_aabb_filter() {
    for width in [128, 256, 512] {
        let mut grid = Grid::new(width);
        let mut values = vec![];
        for i in 0..656u32 {
            let start = Point::new(
                (i * 937 % 14400) as f64 - 7200.,
                (i * 277 % 14400) as f64 - 7200.,
            );
            let end = start + Point::new(45., -38.);
            let id = EntityId {
                slot: i,
                generation: 1,
            };
            let aabb = Bounds::sweep(start, end, (i % 100) as f64);
            grid.insert(id, aabb);
            values.push((id, aabb));
        }
        for i in 0..144u32 {
            let a = Point::new(-7425., (i * 461 % 14400) as f64 - 7200.);
            let b = Point::new(7425., a.y + 440.);
            let area = Bounds::sweep(a, b, 10.);
            let mut ids = vec![];
            grid.query(area, &mut ids);
            let filtered: Vec<_> = values
                .iter()
                .filter(|(_, q)| q.overlaps(area))
                .map(|(id, _)| *id)
                .collect();
            assert_eq!(ids, filtered)
        }
        grid.clear();
        let mut ids = vec![];
        grid.query(Bounds::disc(Point::ZERO, 32000.), &mut ids);
        assert!(ids.is_empty());
    }
}

#[test]
fn groups_expand_to_exact_kinds_and_keep_the_ldb4_layout() {
    use Kind::*;
    let minions: TargetKinds = serde_json::from_str(r#"["Minion"]"#).unwrap();
    let structures: TargetKinds = serde_json::from_str(r#"["Structure"]"#).unwrap();
    let mixed: TargetKinds = serde_json::from_str(r#"["Siege","Structure","Turret"]"#).unwrap();
    for &kind in Kind::ALL {
        assert_eq!(minions.contains(kind), kind.minion());
        assert_eq!(structures.contains(kind), kind.structure());
        assert_eq!(mixed.contains(kind), kind == Siege || kind.structure());
    }
    assert!(serde_json::from_str::<TargetKinds>(r#"["Hero","Minoin"]"#).is_err());
    let expected = vec![Melee, Caster, Siege, Super];
    let bytes = bincode::serialize(&minions).unwrap();
    assert_eq!(bytes, bincode::serialize(&expected).unwrap());
    assert_eq!(
        bincode::deserialize::<TargetKinds>(&bytes).unwrap(),
        minions
    );
    assert_eq!(
        serde_json::to_value(structures).unwrap(),
        serde_json::json!(["Turret", "Inhibitor", "Nexus"])
    );
}

#[test]
fn lane_catalog_rejects_legacy_or_invalid_curve_parameters() {
    assert_eq!(&PACK[..4], b"LDB\0");
    assert_eq!(PACK[4..8], 17u32.to_le_bytes());
    let mut previous = PACK.to_vec();
    for version in [14_u32, 15, 16] {
        previous[4..8].copy_from_slice(&version.to_le_bytes());
        assert!(matches!(read_catalog(&previous), Err(Reject::WrongVersion)));
    }
    let mut old = PACK.to_vec();
    old[0..4].copy_from_slice(b"LDB3");
    old[4..8].copy_from_slice(&3_u32.to_le_bytes());
    assert!(matches!(read_catalog(&old), Err(Reject::WrongVersion)));
    let mut table = read_catalog(PACK).unwrap();
    let valid = table.lane.super_hp5_last_upgrade;
    table.lane.super_hp5_last_upgrade = table.lane.super_hp5_flat_through - 1;
    assert!(!table.valid());
    table.lane.super_hp5_last_upgrade = valid;
    table.lane.structure_attack_ap = f64::NAN;
    assert!(!table.valid());
    table.lane.structure_attack_ap = 0.6;
    table.lane.wave_change.swap(0, 1);
    assert!(!table.valid());
}
