use sim_host::wire::*;
#[test]
fn rejects_broken_table_geometry() {
    let frame = build(0, 41, 1, 0, &[(TASKS, &[0; 44])]).unwrap();
    let p = decode(&frame).unwrap();
    assert_eq!(p.rows(TASKS).count(), 1);
    assert_eq!(p.id, 41);
    for pos in [0, 4, 8, 40, 80, 98, 100, 104, 108] {
        let mut bad = frame.clone();
        bad[pos] ^= 0xff;
        assert!(decode(&bad).is_err(), "offset {pos}")
    }
    assert!(decode(&frame[..frame.len() - 1]).is_err());
    assert!(build(0, 42, 0, 0, &[(TASKS, &[0; 3])]).is_err());
    assert!(build(0, 43, 0, 0, &[(TASKS, &[0; 44]), (TASKS, &[0; 44])]).is_err());
}
#[test]
fn untrusted_content_cannot_crash_or_allocate_from_count() {
    let mut service = Service::new(2).unwrap();
    let h = build(0, 1, 0, 0, &[]).unwrap();
    let mut random = 29u32;
    for n in 0..1000 {
        random = random.wrapping_mul(1664525).wrapping_add(1013904223);
        let mut b = h.clone();
        let i = random as usize % b.len();
        b[i] ^= (n % 255 + 1) as u8;
        let response = service.call(&b);
        assert!(decode(&response).is_ok())
    }
    let good = service.call(&h);
    let p = decode(&good).unwrap();
    assert_eq!(p.code, 0);
    assert!(p.section(BYTES).unwrap().len() > 60);
}

#[test]
fn v5_has_one_native_layout_and_rejects_old_headers() {
    let h = build(0, 71, 0, 0, &[]).unwrap();
    assert_eq!(&h[..8], b"LSB5\x05\0\0\0");
    let mut v4 = h.clone();
    v4[..8].copy_from_slice(b"LSB4\x04\0\0\0");
    assert!(decode(&v4).is_err());
    let mut v3 = h.clone();
    v3[..8].copy_from_slice(b"LSB3\x03\0\0\0");
    assert!(decode(&v3).is_err());
    let mut v2 = h;
    v2[..8].copy_from_slice(b"LSB2\x02\0\x02\0");
    assert!(decode(&v2).is_err());
    let schema: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../protocol/schema.json")).unwrap();
    let tables = &schema["sections"];
    assert_eq!(tables["heroes"]["columns"].as_array().unwrap().len(), 36);
    assert_eq!(tables["kill_feed"]["stride"], 8);
    assert_eq!(
        tables["self_state"]["columns"].as_array().unwrap().len(),
        28
    );
    for old in ["seats", "teams", "units", "missiles", "areas"] {
        assert!(tables[old].is_null());
    }
    let hdr = build(0, 3, 0, 0, &[(TASKS, &[0; 44]), (BYTES, &[1])]).unwrap();
    let mut dupe = hdr.clone();
    dupe[HEADER + 16..HEADER + 20].copy_from_slice(&TASKS.to_le_bytes());
    assert!(decode(&dupe).is_err());
    let mut overlap = hdr;
    overlap[HEADER + 20..HEADER + 24].copy_from_slice(&32u32.to_le_bytes());
    assert!(decode(&overlap).is_err());
}
