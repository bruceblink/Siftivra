//! Per-endpoint failure delays. The caller supplies a stable, salted sample
//! for each attempt so cloned schedulers keep the same timing decisions.

use std::time::Duration;

const MAX_FAILURES: u8 = 64;
const MAX_LOCAL_DELAY_MILLIS: u64 = 30 * 60 * 1_000;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct FailureBackoff {
    pub(super) failures: u8,
}

impl FailureBackoff {
    /// Records a failure and returns a delay between the configured interval
    /// and the capped exponential delay. The first failure uses the base.
    pub(super) fn fail(&mut self, interval: Duration, sample: u64) -> Duration {
        self.failures = self.failures.saturating_add(1).min(MAX_FAILURES);
        let base = u64::try_from(interval.as_millis())
            .unwrap_or(u64::MAX)
            .max(1);
        let cap = base.max(MAX_LOCAL_DELAY_MILLIS);
        let mut nominal = base;
        for _ in 1..self.failures {
            nominal = nominal.saturating_mul(2).min(cap);
            if nominal == cap {
                break;
            }
        }
        // Subtracting a quarter rounds the lower bound up to 75%.
        let lower = (nominal - nominal / 4).max(base);
        let delay = lower + sample % (nominal - lower + 1);
        Duration::from_millis(delay)
    }

    pub(super) fn recover(&mut self) {
        self.failures = 0;
    }
}
