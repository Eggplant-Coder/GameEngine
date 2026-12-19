use sim_host::wire::*;
#[test]
fn rejects_broken_table_geometry() {
    let frame = build(0, 41, 1, 0, &[(TASKS, &[0; 48])]).unwrap();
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
    assert!(build(0, 43, 0, 0, &[(TASKS, &[0; 48]), (TASKS, &[0; 48])]).is_err());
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
