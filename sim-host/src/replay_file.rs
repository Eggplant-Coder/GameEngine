//! LRP3. Fixed-width little-endian metadata and command timing. The two variable
//! fields use length-prefixed JSON with stable names, never Rust enum ordinals.
use crate::wire::MAX_BYTES;
use bincode::Options;
use sim_core::{Input, Reject, Replay, version};

type Order = (u32, u32, u8, u64, Vec<u8>);
type Payload = (u32, u32, u32, u32, [u8; 32], Vec<u8>, Vec<Order>);

pub fn encode(t: &Replay) -> Result<Vec<u8>, Reject> {
    let mut out = version::BINARY.to_vec();
    out.extend(t.r.to_le_bytes());
    out.extend(t.rules_fingerprint);
    let rows: Vec<Order> = t
        .orders
        .iter()
        .map(|o| {
            (
                o.submitted,
                o.tick,
                o.seat,
                o.seq,
                serde_json::to_vec(&o.kind).unwrap(),
            )
        })
        .collect();
    let payload: Payload = (
        t.a,
        t.b,
        t.digest_version,
        t.until,
        t.hash,
        serde_json::to_vec(&t.config).unwrap(),
        rows,
    );
    bincode::serialize_into(&mut out, &payload).map_err(|_| Reject::Capacity)?;
    Ok(out)
}

pub fn decode(bytes: &[u8]) -> Result<Replay, Reject> {
    if bytes.len() < 40
        || !bytes.starts_with(version::BINARY)
        || bytes[4..8] != version::R.to_le_bytes()
        || bytes[8..40] != version::FINGERPRINT
    {
        return Err(Reject::WrongVersion);
    }
    let (a, b, digest_version, until, hash, cfg, rows): Payload = bincode::DefaultOptions::new()
        .with_fixint_encoding()
        .with_limit(MAX_BYTES as u64)
        .reject_trailing_bytes()
        .deserialize(&bytes[40..])
        .map_err(|_| Reject::InvalidSnapshot)?;
    if digest_version != version::DIGEST {
        return Err(Reject::WrongVersion);
    }
    let config = serde_json::from_slice(&cfg).map_err(|_| Reject::InvalidSnapshot)?;
    let orders = rows
        .into_iter()
        .map(|(submitted, tick, seat, seq, kind)| {
            Ok(Input {
                submitted,
                tick,
                seat,
                seq,
                kind: serde_json::from_slice(&kind).map_err(|_| Reject::InvalidSnapshot)?,
            })
        })
        .collect::<Result<_, Reject>>()?;
    Ok(Replay {
        version: version::REPLAY,
        r: version::R,
        a,
        b,
        rules_fingerprint: version::FINGERPRINT,
        digest_version,
        config,
        until,
        orders,
        hash,
    })
}
