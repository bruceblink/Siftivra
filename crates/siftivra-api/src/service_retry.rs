//! Bounded service retry delays shared by native transports and read lanes.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use siftivra_contract::parse_retry_after;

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
pub(crate) struct RetryDelays {
    endpoints: BTreeMap<String, Delay>,
    overflow: Option<Delay>,
}

impl RetryDelays {
    /// A full table delays untracked endpoints until the first slot expires.
    /// Active service delays are never evicted to admit another endpoint.
    pub(crate) fn remaining(&self, endpoint: &str, now: Instant) -> Option<Duration> {
        let active = |delay: &Delay| delay.remaining(now);
        let overflow = self.overflow.as_ref().and_then(active);
        if let Some(delay) = self.endpoints.get(endpoint).and_then(active) {
            return Some(overflow.map_or(delay, |other| delay.max(other)));
        }
        let mut delays = self.endpoints.values().filter_map(active);
        let Some(first) = delays.next() else {
            return overflow;
        };
        let (count, earliest) = delays.fold((1, first), |(count, earliest), delay| {
            (count + 1, earliest.min(delay))
        });
        let full = (count >= MAX_ENDPOINT_DELAYS).then_some(earliest);
        match (overflow, full) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        }
    }

    /// Concurrent requests may return after all slots are occupied. Keep their
    /// longest delay in one conservative overflow slot without evicting a delay.
    pub(crate) fn record(&mut self, endpoint: &str, received: Instant, duration: Duration) {
        if duration.is_zero() {
            return;
        }
        self.endpoints
            .retain(|_, delay| delay.remaining(received).is_some());
        let incoming = Delay { received, duration };
        if let Some(previous) = self.endpoints.get(endpoint) {
            if !incoming.extends(*previous) {
                return;
            }
        } else if self.endpoints.len() >= MAX_ENDPOINT_DELAYS {
            if self
                .overflow
                .is_none_or(|previous| incoming.extends(previous))
            {
                self.overflow = Some(incoming);
            }
            return;
        }
        self.endpoints.insert(endpoint.to_owned(), incoming);
    }
}

impl Delay {
    fn extends(self, previous: Self) -> bool {
        let now = self.received.max(previous.received);
        self.remaining(now).unwrap_or_default() > previous.remaining(now).unwrap_or_default()
    }
}

/// Parses a single Retry-After field on a throttled response.
pub(crate) fn response_delay<'a>(
    status: u16,
    headers: impl Iterator<Item = (&'a str, &'a str)>,
    received_at: SystemTime,
) -> Option<Duration> {
    if !matches!(status, 429 | 503) {
        return None;
    }
    let mut values = headers.filter(|(name, _)| name.eq_ignore_ascii_case("retry-after"));
    let (_, value) = values.next()?;
    if values.next().is_some() {
        return None;
    }
    parse_retry_after(value, received_at)
}

/// Shared, bounded service delays for native transports. Clones retain delays
/// across requests and endpoint switches without storing request contents.
#[derive(Clone, Default)]
pub struct ServiceRetryDelays(Arc<Mutex<RetryDelays>>);

impl ServiceRetryDelays {
    pub(crate) fn remaining(&self, endpoint: &str) -> Option<Duration> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remaining(endpoint, Instant::now())
    }

    pub(crate) fn observe(&self, endpoint: &str, status: u16, headers: &BTreeMap<String, String>) {
        let received = Instant::now();
        if let Some(delay) = response_delay(
            status,
            headers
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str())),
            SystemTime::now(),
        ) {
            self.0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .record(endpoint, received, delay);
        }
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

    #[test]
    fn concurrent_overflow_preserves_delays_without_evicting_active_endpoints() {
        let now = Instant::now();
        let mut delays = RetryDelays::default();
        for index in 0..MAX_ENDPOINT_DELAYS {
            delays.record(&index.to_string(), now, Duration::from_secs(10));
        }
        delays.record("already-in-flight", now, Duration::from_secs(30));
        delays.record("another-in-flight", now, Duration::from_secs(20));
        assert_eq!(delays.endpoints.len(), MAX_ENDPOINT_DELAYS);
        assert_eq!(delays.remaining("0", now), Some(Duration::from_secs(30)));
        assert_eq!(delays.remaining("new", now), Some(Duration::from_secs(30)));
        assert_eq!(delays.remaining("new", now + Duration::from_secs(30)), None);
    }

    #[test]
    fn response_delay_requires_one_valid_field_on_a_throttling_status() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(784_111_777);
        let date = "Sun, 06 Nov 1994 08:49:47 GMT";
        assert_eq!(
            response_delay(503, [("Retry-After", date)].into_iter(), now),
            Some(Duration::from_secs(10))
        );
        assert_eq!(
            response_delay(200, [("Retry-After", "60")].into_iter(), now),
            None
        );
        assert_eq!(
            response_delay(429, [("Retry-After", "bad")].into_iter(), now),
            None
        );
        assert_eq!(
            response_delay(
                429,
                [("Retry-After", "60"), ("retry-after", "120")].into_iter(),
                now
            ),
            None
        );
    }
}
