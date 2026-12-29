//! All authoritative times are tick boundaries. 33 ms is exact, not 1/30 s.
//! Within the four-hour world limit, both ticks and elapsed ms fit in u32.
pub const TICK_MS: u32 = 33;
pub const DT: f64 = TICK_MS as f64 / 1000.0;
pub const HOUR_TICKS: u32 = ms(3_600_000);
pub const MAX_WORLD_TICKS: u32 = ms(14_400_000);

/// Quantize an absolute deadline or a one-off duration. Never fire early.
pub const fn ms(millis: u32) -> u32 {
    millis.div_ceil(TICK_MS)
}
pub const fn sec(seconds: u32) -> u32 {
    ms(seconds.saturating_mul(1000))
}
pub const fn elapsed_ms(tick: u32) -> u32 {
    tick.saturating_mul(TICK_MS)
}
pub fn seconds(tick: u32) -> f64 {
    elapsed_ms(tick) as f64 / 1000.
}
/// Gameplay data in seconds, including derived durations (attack speed, etc.).
pub fn at(seconds: f64) -> u32 {
    (seconds * 1000. / TICK_MS as f64 - 1e-10).ceil().max(0.) as u32
}
/// Configured periods are in whole milliseconds. Keep this value unquantized
/// until the absolute deadline of each individual occurrence is known.
pub(crate) fn millis(seconds: f64) -> u32 {
    (seconds * 1000.).round() as u32
}

/// Is there a deadline in (previous boundary, current boundary]? Tick 0
/// includes a zero deadline. Callers opt out of the first pulse explicitly.
pub(crate) fn due_from(tick: u32, first_ms: u32, period_ms: u32) -> bool {
    elapsed_ms(tick)
        .checked_sub(first_ms)
        .is_some_and(|d| d % period_ms < TICK_MS)
}
pub(crate) fn due(tick: u32, period_ms: u32) -> bool {
    due_from(tick, 0, period_ms)
}

/// Store the intended deadlines, never a rounded tick increment. A refresh
/// extends the window but must not restart the first-hit delay or pulse phase.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct PulseSchedule {
    next_ms: u32,
    period_ms: u32,
    end_ms: u32,
}

impl PulseSchedule {
    pub fn from_ms(start: u32, first_ms: u32, period_ms: u32, duration_ms: u32) -> Self {
        let base = elapsed_ms(start);
        debug_assert!(period_ms == 0 || period_ms >= TICK_MS);
        Self {
            next_ms: base + first_ms,
            period_ms,
            end_ms: base + duration_ms,
        }
    }
    pub fn refresh_ms(&mut self, tick: u32, duration: u32) {
        self.end_ms = elapsed_ms(tick) + duration;
    }
    pub fn extend_ms(&mut self, duration: u32) {
        self.end_ms = self.end_ms.saturating_add(duration);
    }
    pub fn next(self) -> u32 {
        ms(self.next_ms)
    }
    pub fn end(self) -> u32 {
        ms(self.end_ms)
    }
    pub fn valid(self) -> bool {
        // A refreshed duration need not span an integer number of pulses.
        // The next deadline can be one period beyond the current window.
        if self.period_ms == 0 {
            self.next_ms <= self.end_ms
        } else {
            self.period_ms >= TICK_MS && self.next_ms <= self.end_ms.saturating_add(self.period_ms)
        }
    }
    pub fn repeating(self) -> bool {
        self.period_ms != 0
    }
    pub(crate) fn valid_charges(self, period: u32, stacks: u8, tick: u32, until: u32) -> bool {
        stacks > 0
            && self.period_ms == period
            && self.next() >= tick
            && self.end() == until
            && self.end_ms.checked_sub(self.next_ms) == period.checked_mul(u32::from(stacks - 1))
    }
    /// Consume at most one due pulse, including a deadline exactly at expiry.
    /// Multiple processing phases in one tick cannot consume the same deadline.
    pub fn pop(&mut self, tick: u32) -> Option<u32> {
        let due = self.next();
        if tick < due || tick > self.end() || self.next_ms > self.end_ms {
            return None;
        }
        self.next_ms = if self.period_ms == 0 {
            u32::MAX
        } else {
            self.next_ms.saturating_add(self.period_ms)
        };
        Some(due)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_boundaries_and_global_pulses() {
        assert_eq!(elapsed_ms(1000), 33_000);
        assert_eq!(HOUR_TICKS, 109_091);
        assert_eq!(sec(4 * 3600), MAX_WORLD_TICKS);
        assert_eq!(
            [0., 0.033, 0.1, 0.25, 0.35, 0.5, 0.75, 1.].map(at),
            [0, 1, 4, 8, 11, 16, 23, 31]
        );
        let pulses: Vec<_> = (1..=ms(1250)).filter(|&t| due(t, 250)).collect();
        assert_eq!(pulses, [8, 16, 23, 31, 38]);
        for period in [50, 100, 250, 500, 1000, 30000] {
            let mut count = 0;
            for t in 0..=HOUR_TICKS {
                if due_from(t, 65_000, period) {
                    assert_eq!(t, ms(65_000 + count * period));
                    count += 1;
                }
            }
            assert_eq!(count, 1 + (3_600_000 - 65_000) / period)
        }
    }
}
