//! Deadline arithmetic only. Inputs and outputs are simulation ticks unless
//! explicitly marked as milliseconds. Owners decide when to commit a change.
use crate::{TICK_MS, at, millis};

pub(crate) const fn ready(deadline: u32, now: u32) -> bool {
    deadline <= now
}

pub(crate) const fn remaining(deadline: u32, now: u32) -> u32 {
    deadline.saturating_sub(now)
}

pub(crate) const fn start(now: u32, ticks: u32) -> u32 {
    now.saturating_add(ticks)
}

/// Some existing effects keep historical absolute timestamps even in the past.
/// Pass zero to retain those semantics, or the current tick to clamp to now.
pub(crate) fn reduce(deadline: u32, ticks: u32, earliest: u32) -> u32 {
    deadline.saturating_sub(ticks).max(earliest)
}

pub(crate) enum Rounding {
    Nearest,
    Truncate,
    WholeTicks,
}

pub(crate) fn fraction(basis: u32, ratio: f64, rounding: Rounding) -> u32 {
    let value = f64::from(basis) * ratio;
    match rounding {
        Rounding::Nearest => value.round() as u32,
        Rounding::Truncate => value as u32,
        // Correct floating point noise at integer boundaries, e.g. 90 * 0.7.
        Rounding::WholeTicks => (value + 1e-10).floor() as u32,
    }
}

fn hasted(seconds: f64, haste: f64) -> f64 {
    seconds * 100. / (100. + haste)
}

pub(crate) fn duration(seconds: f64, haste: f64) -> u32 {
    at(hasted(seconds, haste))
}

pub(crate) fn recharge_ms(seconds: f64, haste: f64) -> u32 {
    millis(hasted(seconds, haste)).max(TICK_MS)
}
