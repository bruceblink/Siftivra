//! Local-time formatting for desktop display. Stored timestamps remain UTC.

use serde_json::Value;
use siftivra_contract::normalize_history_since;
use time::{
    Date, OffsetDateTime, UtcOffset, format_description,
    format_description::well_known::{Rfc2822, Rfc3339},
};

/// Formats a source timestamp. Date-only values mean midnight UTC under the
/// source contract. Missing or invalid values remain explicitly unknown.
pub(crate) fn published(raw: &str) -> String {
    let raw = raw.trim();
    if !raw.is_ascii() || raw.is_empty() {
        return "unknown".to_owned();
    }
    // RFC 3339 is the common feed representation. Parse it directly to avoid
    // allocating JSON and converting through Unix milliseconds on each frame.
    if let Ok(value) = OffsetDateTime::parse(raw, &Rfc3339) {
        return format_local(value).unwrap_or_else(|| "Time unavailable".to_owned());
    }
    // The query contract rejects zero and pre-epoch instants. Both can be
    // displayed without changing the query contract.
    if raw == "0" {
        return timestamp(0);
    }
    if let Some(ms) =
        normalize_history_since(&Value::String(raw.to_owned())).and_then(|value| value.as_u64())
    {
        return timestamp(ms);
    }
    parse_early_date(raw)
        .and_then(format_local)
        .unwrap_or_else(|| "unknown".to_owned())
}

/// Formats UTC Unix milliseconds in the device's local timezone. The offset is
/// resolved for this instant, so daylight-saving transitions are respected.
pub(crate) fn timestamp(ms: u64) -> String {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
        .ok()
        .and_then(format_local)
        .unwrap_or_else(|| "Time unavailable".to_owned())
}

fn parse_early_date(raw: &str) -> Option<OffsetDateTime> {
    if let Ok(value) = OffsetDateTime::parse(raw, &Rfc2822) {
        return Some(value);
    }
    let format = format_description::parse_borrowed::<3>("[year]-[month]-[day]").ok()?;
    Date::parse(raw, &format)
        .ok()
        .map(|date| date.midnight().assume_utc())
}

fn format_local(value: OffsetDateTime) -> Option<String> {
    let utc = value.checked_to_offset(UtcOffset::UTC)?;
    let offset = UtcOffset::local_offset_at(utc).ok()?;
    format_at_offset(utc, offset)
}

fn format_at_offset(value: OffsetDateTime, offset: UtcOffset) -> Option<String> {
    let value = value.checked_to_offset(offset)?;
    if !(1..=9999).contains(&value.year()) {
        return None;
    }
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        value.year(),
        value.month() as u8,
        value.day(),
        value.hour(),
        value.minute(),
        value.second(),
    ))
}

#[cfg(test)]
mod tests {
    use super::{OffsetDateTime, UtcOffset, format_at_offset, published, timestamp};

    #[test]
    fn invalid_values_are_explicit() {
        assert_eq!(timestamp(u64::MAX), "Time unavailable");
        assert_eq!(published(""), "unknown");
        assert_eq!(published("2024-02-30"), "unknown");
        assert_eq!(published("2024-01-01T12:00:00"), "unknown");
        assert_eq!(published("二〇二四年一月一日"), "unknown");
        assert_eq!(published("2024-01-01T12:00:00+时区"), "unknown");
    }

    #[test]
    fn offset_conversion_checks_calendar_bounds() {
        let late = OffsetDateTime::from_unix_timestamp(253_402_300_799).unwrap();
        let east = UtcOffset::from_hms(8, 0, 0).unwrap();
        assert_eq!(format_at_offset(late, east), None);
        assert_eq!(
            format_at_offset(OffsetDateTime::UNIX_EPOCH, east).as_deref(),
            Some("1970-01-01 08:00:00")
        );
    }

    #[cfg(unix)]
    #[test]
    fn local_time_uses_the_target_instants_timezone() {
        use std::process::Command;

        for zone in ["UTC", "Asia/Shanghai", "America/New_York", "Asia/Kathmandu"] {
            let output = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "display_time::tests::timezone_child",
                    "--nocapture",
                ])
                .env("TZ", zone)
                .env("SIFTIVRA_TEST_TIMEZONE", zone)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{zone}: {} {}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(
                String::from_utf8_lossy(&output.stdout).contains("test result: ok. 1 passed"),
                "{zone}: child test did not run"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn timezone_child() {
        let Ok(zone) = std::env::var("SIFTIVRA_TEST_TIMEZONE") else {
            return;
        };
        let (winter, summer) = match zone.as_str() {
            "UTC" => ("2024-01-01 00:00:00", "2024-07-01 00:00:00"),
            "Asia/Shanghai" => ("2024-01-01 08:00:00", "2024-07-01 08:00:00"),
            "America/New_York" => ("2023-12-31 19:00:00", "2024-06-30 20:00:00"),
            "Asia/Kathmandu" => ("2024-01-01 05:45:00", "2024-07-01 05:45:00"),
            _ => panic!("unexpected test timezone"),
        };
        assert_eq!(timestamp(1_704_067_200_000), winter);
        assert_eq!(timestamp(1_719_792_000_000), summer);
        assert_eq!(published("2024-01-01T08:00:00.123456789+08:00"), winter);
        assert_eq!(published("2024-07-01T00:00:00Z"), summer);
        if zone == "UTC" {
            assert_eq!(timestamp(0), "1970-01-01 00:00:00");
            assert_eq!(timestamp(999), "1970-01-01 00:00:00");
            assert_eq!(timestamp(1_709_164_800_000), "2024-02-29 00:00:00");
            assert_eq!(published("1704067200"), winter);
            assert_eq!(published("1704067200123"), winter);
            assert_eq!(published("2024-02-29"), "2024-02-29 00:00:00");
            assert_eq!(published("1968-02-29"), "1968-02-29 00:00:00");
            assert_eq!(published("1969-12-31T23:59:59Z"), "1969-12-31 23:59:59");
            assert_eq!(
                published("Wed, 31 Dec 1969 23:59:59 GMT"),
                "1969-12-31 23:59:59"
            );
            assert_eq!(published("0"), "1970-01-01 00:00:00");
            assert_eq!(
                published("Tue, 02 Jan 2024 03:04:05 GMT"),
                "2024-01-02 03:04:05"
            );
        }
        if zone == "America/New_York" {
            assert_eq!(timestamp(1_710_053_999_000), "2024-03-10 01:59:59");
            assert_eq!(timestamp(1_710_054_000_000), "2024-03-10 03:00:00");
        }
    }
}
