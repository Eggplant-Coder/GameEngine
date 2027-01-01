//! Merge the indexed Rayon outputs in caller order. Only per-world offsets
//! change here. No intermediate buffer the size of the combined observations.
use super::*;

pub(super) fn assemble(
    buf: &mut Vec<u8>,
    rows: &mut [Output],
    op: u16,
    id: u64,
    workers_ns: u64,
    limit: usize,
) -> Result<(), u32> {
    let clock = Instant::now();
    let mut sizes = [0usize; TABLES];
    let mut mixed = 0u32;
    // A native client may mix per-world masks. Keep alignment for such callers
    // without paying for placeholder matrices in a status-only request.
    let any_views = rows.iter().any(|row| !row[META_TEAMS].is_empty());
    for row in rows.iter_mut() {
        if any_views && row[META_TEAMS].is_empty() {
            row.fill_empty();
        }
        let count = |k: u32| (sizes[k as usize] / stride(k)) as u32;
        let offsets = [
            (UNIT_START, mixed),
            (SHOT_START, count(SHOT_VALUES)),
            (AREA_START, count(AREA_VALUES)),
            (EVENT_START, count(EVENTS)),
            (DEATH_START, count(META_DEATHS)),
            (GHOST_START, count(GHOSTS)),
            (LIVE_START, count(UNIT_VALUES)),
            (INACTIVE_START, count(INACTIVE)),
        ];
        for record in row[META_DEATHS].chunks_exact_mut(stride(META_DEATHS)) {
            let event = u32_at(record, 0) + count(EVENTS);
            record[..4].copy_from_slice(&event.to_le_bytes());
        }
        for team in row[META_TEAMS].chunks_exact_mut(stride(META_TEAMS)) {
            mixed += u32_at(team, UNIT_START + 4);
            for (p, base) in offsets {
                let start = u32_at(team, p) + base;
                team[p..p + 4].copy_from_slice(&start.to_le_bytes());
            }
        }
        for (size, b) in sizes.iter_mut().zip(&row.tables) {
            *size += b.len();
        }
    }
    sizes[MERGE as usize] = stride(MERGE);
    let measured = |s: &[usize]| {
        s.iter()
            .filter(|&&size| size > 0)
            .map(|size| size + 16)
            .sum::<usize>()
    };
    let overflow = measured(&sizes) > limit;
    if overflow {
        // This step is already committed. Never signal an ordinary pre-dispatch
        // error. Return tick, advance, status and receipts, without observations.
        for (k, size) in sizes.iter_mut().enumerate() {
            if !matches!(k as u32, RESULTS | RECEIPTS | MERGE) {
                *size = 0;
            }
        }
        for row in rows.iter_mut() {
            row[RESULTS][20..24].fill(0);
        }
    }
    let bytes = measured(&sizes);
    // MAX_WORLDS * 4096 receipts at 24 bytes fits well below 64 MiB.
    if bytes > limit {
        return Err(code(Reject::Capacity));
    }
    let n = sizes.iter().filter(|&&size| size > 0).count();
    let offset_ns = clock.elapsed().as_nanos() as u64;
    let previous = buf.capacity();
    buf.clear();
    buf.reserve(HEADER + bytes);
    let capacity = buf.capacity();
    let ready_ns = clock.elapsed().as_nanos() as u64;
    write_header(buf, op, id, rows.len(), 0, bytes, n);
    let mut offset = n * 16;
    for (k, &size) in sizes.iter().enumerate() {
        if size == 0 {
            continue;
        }
        let width = STRIDES[k];
        debug_assert_eq!(size % width, 0);
        for value in [k, offset, size / width, width] {
            buf.extend((value as u32).to_le_bytes());
        }
        offset += size;
    }
    let mut stats = 0;
    for (k, &size) in sizes.iter().enumerate() {
        if size == 0 {
            continue;
        }
        if k == MERGE as usize {
            stats = buf.len();
            buf.resize(stats + size, 0);
        } else {
            for row in rows.iter() {
                buf.extend_from_slice(&row.tables[k]);
            }
        }
    }
    debug_assert_eq!(buf.len(), HEADER + bytes);
    let measured = [
        workers_ns,
        offset_ns,
        ready_ns - offset_ns,
        clock.elapsed().as_nanos() as u64 - ready_ns,
        capacity as u64,
        previous as u64,
        u64::from(overflow),
    ];
    for (dst, metric) in buf[stats..stats + stride(MERGE)]
        .as_chunks_mut::<8>()
        .0
        .iter_mut()
        .zip(measured)
    {
        dst.copy_from_slice(&metric.to_le_bytes());
    }
    Ok(())
}
