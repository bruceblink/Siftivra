//! Convert a response's Retry-After field using the caller's receipt time.

use std::time::{Duration, UNIX_EPOCH};

/// The receipt time is Unix milliseconds. Numeric delays do not depend on
/// whether the platform can represent that timestamp as a SystemTime.
pub(crate) fn duration(value: &str, received_at_millis: u64) -> Option<Duration> {
    let value = value.trim_matches([' ', '\t']);
    let received = if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
        UNIX_EPOCH
    } else {
        UNIX_EPOCH.checked_add(Duration::from_millis(received_at_millis))?
    };
    siftivra_contract::parse_retry_after(value, received)
}
