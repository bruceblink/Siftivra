//! Bounded service retry delays for one read lane.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const MAX_ENDPOINT_DELAYS: usize = 16;

#[derive(Clone, Copy)]
struct Delay {
    received: Instant,
    duration: Duration,
}

impl Delay {
    fn remaining(self, now: Instant) -> Option<Duration> {
        let remaining = self
            .duration
            .saturating_sub(now.saturating_duration_since(self.received));
        (!remaining.is_zero()).then_some(remaining)
    }
}

#[derive(Default)]
pub(super) struct RetryDelays {
    endpoints: BTreeMap<String, Delay>,
}

impl RetryDelays {
    /// A full table delays untracked endpoints until the first slot expires.
    /// Active service delays are never evicted to admit another endpoint.
    pub(super) fn remaining(&self, endpoint: &str, now: Instant) -> Option<Duration> {
        let active = |delay: &Delay| delay.remaining(now);
        if let Some(delay) = self.endpoints.get(endpoint).and_then(active) {
            return Some(delay);
        }
        let mut delays = self.endpoints.values().filter_map(active);
        let first = delays.next()?;
        let (count, earliest) = delays.fold((1, first), |(count, earliest), delay| {
            (count + 1, earliest.min(delay))
        });
        (count >= MAX_ENDPOINT_DELAYS).then_some(earliest)
    }

    /// Called only by the lane's worker after a request passed admission.
    pub(super) fn record(&mut self, endpoint: &str, received: Instant, duration: Duration) {
        if duration.is_zero() {
            return;
        }
        self.endpoints
            .retain(|_, delay| delay.remaining(received).is_some());
        if let Some(previous) = self.endpoints.get(endpoint)
            && previous
                .remaining(received)
                .is_some_and(|remaining| remaining >= duration)
        {
            return;
        }
        // The worker serializes sends and checks capacity before dispatch.
        assert!(
            self.endpoints.contains_key(endpoint) || self.endpoints.len() < MAX_ENDPOINT_DELAYS
        );
        self.endpoints
            .insert(endpoint.to_owned(), Delay { received, duration });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delays_are_isolated_and_expire_at_the_boundary() {
        let now = Instant::now();
        let mut delays = RetryDelays::default();
        delays.record("a", now, Duration::from_secs(5));
        assert_eq!(delays.remaining("a", now), Some(Duration::from_secs(5)));
        assert_eq!(delays.remaining("b", now), None);
        assert_eq!(
            delays.remaining("a", now + Duration::from_secs(4)),
            Some(Duration::from_secs(1))
        );
        assert_eq!(delays.remaining("a", now + Duration::from_secs(5)), None);
    }

    #[test]
    fn full_table_keeps_active_delays_and_reopens_at_first_expiry() {
        let now = Instant::now();
        let mut delays = RetryDelays::default();
        for index in 0..MAX_ENDPOINT_DELAYS {
            delays.record(
                &index.to_string(),
                now,
                Duration::from_secs(index as u64 + 1),
            );
        }
        assert_eq!(delays.remaining("new", now), Some(Duration::from_secs(1)));
        assert_eq!(delays.remaining("15", now), Some(Duration::from_secs(16)));
        let later = now + Duration::from_secs(1);
        assert_eq!(delays.remaining("new", later), None);
        delays.record("new", later, Duration::MAX);
        assert_eq!(delays.remaining("new", later), Some(Duration::MAX));
        assert_eq!(delays.remaining("15", later), Some(Duration::from_secs(15)));
    }

    #[test]
    fn recording_a_shorter_delay_does_not_shorten_an_existing_delay() {
        let now = Instant::now();
        let mut delays = RetryDelays::default();
        delays.record("a", now, Duration::from_secs(10));
        delays.record("a", now + Duration::from_secs(2), Duration::from_secs(1));
        assert_eq!(
            delays.remaining("a", now + Duration::from_secs(2)),
            Some(Duration::from_secs(8))
        );
    }
}
