//! Normalization for the history search `since` query.
//!
//! LatestNews accepts seconds, milliseconds, UTC dates, and timestamps with
//! an explicit timezone, then echoes one UTC millisecond number in `meta`.
//! Keeping this conversion in the contract crate makes request construction
//! and response echo validation use the same rule.

use serde_json::Value;
use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset, format_description};

use crate::history::MAX_ARTICLE_MILLISECONDS;

const SINCE_UNITS_THRESHOLD: u64 = 100_000_000_000;
/// Converts a caller or wire `since` value to a UTC millisecond JSON number.
///
/// Numeric values below `1e11` are interpreted as seconds. Numeric strings
/// use the same rule. Date-only values mean midnight UTC; other strings must
/// carry an explicit timezone. Invalid, non-finite, zero, negative, or
/// out-of-range values return `None`.
pub fn normalize_history_since(value: &Value) -> Option<Value> {
    let milliseconds = match value {
        Value::Number(number) => normalize_numeric(number.as_f64()?),
        Value::String(value) => normalize_string(value.trim()),
        _ => return None,
    }?;
    Some(Value::Number(serde_json::Number::from(milliseconds)))
}

/// Encodes a canonical timestamp so LatestNews does not reinterpret early
/// millisecond values as seconds.
///
/// The service parses numeric inputs below `1e11` as seconds. It therefore
/// receives UTC RFC3339 text for those dates. Values at and above the boundary
/// remain integer milliseconds. Response echoes continue to use integer ms.
pub fn history_since_wire_value(value: &Value) -> Option<Value> {
    let normalized = normalize_history_since(value)?;
    let milliseconds = normalized.as_u64()?;
    history_since_wire_value_from_millis(milliseconds)
}

/// Encodes an already normalized millisecond timestamp without interpreting it
/// as seconds. Returns None for timestamps outside the supported range.
pub fn history_since_wire_value_from_millis(milliseconds: u64) -> Option<Value> {
    if milliseconds == 0 || milliseconds > MAX_ARTICLE_MILLISECONDS {
        return None;
    }
    if milliseconds >= SINCE_UNITS_THRESHOLD {
        return Some(Value::from(milliseconds));
    }
    let timestamp =
        OffsetDateTime::from_unix_timestamp_nanos(i128::from(milliseconds) * 1_000_000).ok()?;
    Some(Value::String(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        timestamp.year(),
        timestamp.month() as u8,
        timestamp.day(),
        timestamp.hour(),
        timestamp.minute(),
        timestamp.second(),
        timestamp.millisecond(),
    )))
}

fn normalize_string(value: &str) -> Option<u64> {
    if value.is_empty() {
        return None;
    }
    if numeric_string(value) {
        return normalize_numeric(value.parse::<f64>().ok()?);
    }
    parse_date(value)
}

fn numeric_string(value: &str) -> bool {
    let mut integer_digits = 0;
    let mut fractional_digits = 0;
    let mut dot = false;
    for character in value.chars() {
        if character.is_ascii_digit() {
            if dot {
                fractional_digits += 1;
            } else {
                integer_digits += 1;
            }
        } else if character == '.' && !dot {
            dot = true;
        } else {
            return false;
        }
    }
    integer_digits > 0 && (!dot || fractional_digits > 0)
}

fn normalize_numeric(value: f64) -> Option<u64> {
    if !value.is_finite() {
        return None;
    }
    let milliseconds = if value < SINCE_UNITS_THRESHOLD as f64 {
        value * 1000.0
    } else {
        value
    };
    if !milliseconds.is_finite() || milliseconds <= 0.0 {
        return None;
    }
    let milliseconds = milliseconds.trunc();
    (milliseconds >= 1.0 && milliseconds <= MAX_ARTICLE_MILLISECONDS as f64)
        .then_some(milliseconds as u64)
}

fn parse_date(value: &str) -> Option<u64> {
    if value.len() == 10 && value.as_bytes().get(4) == Some(&b'-') {
        let format = format_description::parse_borrowed::<3>("[year]-[month]-[day]").ok()?;
        let date = Date::parse(value, &format).ok()?;
        return timestamp_milliseconds(PrimitiveDateTime::new(date, Time::MIDNIGHT).assume_utc());
    }

    if let Some(normalized) = normalize_timezone_suffix(value) {
        // LatestNews accepts calendar clocks that stop at HH:MM. The Rust
        // Rfc3339 parser requires seconds, so add the same implicit `:00`
        // before parsing. The helper only changes a zoned HH:MM value and
        // leaves malformed or fractional-without-seconds input rejected.
        let normalized = insert_missing_seconds(&normalized);
        if let Ok(timestamp) =
            OffsetDateTime::parse(&normalized, &format_description::well_known::Rfc3339)
        {
            return timestamp_milliseconds(timestamp);
        }
    }
    parse_rss_date(value)
}

fn normalize_timezone_suffix(value: &str) -> Option<String> {
    let mut normalized = value.trim().to_owned();
    let has_iso_separator = normalized
        .as_bytes()
        .get(10)
        .is_some_and(|separator| *separator == b'T' || *separator == b't');
    if normalized.as_bytes().get(10) == Some(&b't') {
        normalized.replace_range(10..11, "T");
    }
    if has_iso_separator && (normalized.ends_with('Z') || normalized.ends_with('z')) {
        normalized.replace_range(normalized.len() - 1.., "Z");
        return Some(normalized);
    }
    if has_iso_separator && has_colon_offset(&normalized) {
        return Some(normalized);
    }
    if has_iso_separator && has_compact_offset(&normalized) {
        let offset_start = normalized.len() - 5;
        normalized.insert(offset_start + 3, ':');
        return Some(normalized);
    }
    let named_zone_length = if ends_with_ascii_case_insensitive(&normalized, " GMT")
        || ends_with_ascii_case_insensitive(&normalized, " UTC")
    {
        Some(4)
    } else if has_iso_separator
        && (ends_with_ascii_case_insensitive(&normalized, "GMT")
            || ends_with_ascii_case_insensitive(&normalized, "UTC"))
    {
        Some(3)
    } else {
        None
    };
    if let Some(zone_length) = named_zone_length {
        normalized.truncate(normalized.len().saturating_sub(zone_length));
        normalized = normalized.trim_end().to_owned();
        normalized.push('Z');
        if !has_iso_separator {
            normalized = insert_iso_separator(normalized)?;
        }
        return Some(normalized);
    }
    if !has_iso_separator && has_colon_offset(&normalized) {
        normalized = insert_iso_separator(normalized)?;
        return Some(normalized);
    }
    if has_compact_offset(&normalized) {
        let offset_start = normalized.len() - 5;
        normalized.insert(offset_start + 3, ':');
        if !has_iso_separator {
            normalized = insert_iso_separator(normalized)?;
        }
        return Some(normalized);
    }
    None
}

fn insert_missing_seconds(value: &str) -> String {
    if value.as_bytes().get(10) != Some(&b'T') {
        return value.to_owned();
    }
    let zone_start = if value.ends_with('Z') {
        value.len().saturating_sub(1)
    } else if has_colon_offset(value) {
        value.len().saturating_sub(6)
    } else {
        return value.to_owned();
    };
    if zone_start <= 11 {
        return value.to_owned();
    }
    let time = &value[11..zone_start];
    if time.matches(':').count() != 1 {
        return value.to_owned();
    }
    let mut normalized = value.to_owned();
    normalized.insert_str(zone_start, ":00");
    normalized
}

fn parse_rss_date(value: &str) -> Option<u64> {
    let mut fields = value.split_whitespace().collect::<Vec<_>>();
    if fields.len() == 6 && is_weekday(fields[0]) {
        fields.remove(0);
    }
    if fields.len() != 5 {
        return None;
    }
    let day = parse_fixed_digits(fields[0], 1, 2)?;
    let month = parse_rss_month(fields[1])?;
    let year = parse_rss_year(fields[2])?;
    let (hour, minute, second, fraction) = parse_rss_clock(fields[3])?;
    let zone = normalize_rss_zone(fields[4])?;
    timestamp_from_components(TimestampComponents {
        year,
        month,
        day,
        hour,
        minute,
        second,
        millisecond: fraction,
        offset_seconds: zone,
    })
}

struct TimestampComponents {
    year: i32,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    millisecond: u16,
    offset_seconds: i32,
}

fn is_weekday(value: &str) -> bool {
    let value = value.strip_suffix(',').unwrap_or(value);
    matches!(
        value.to_ascii_lowercase().as_str(),
        "mon" | "tue" | "wed" | "thu" | "fri" | "sat" | "sun"
    )
}

fn parse_rss_month(value: &str) -> Option<u8> {
    match value.to_ascii_lowercase().as_str() {
        "jan" => Some(1),
        "feb" => Some(2),
        "mar" => Some(3),
        "apr" => Some(4),
        "may" => Some(5),
        "jun" => Some(6),
        "jul" => Some(7),
        "aug" => Some(8),
        "sep" => Some(9),
        "oct" => Some(10),
        "nov" => Some(11),
        "dec" => Some(12),
        _ => None,
    }
}

fn parse_rss_year(value: &str) -> Option<i32> {
    if !matches!(value.len(), 2 | 4) || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let year = value.parse::<i32>().ok()?;
    match value.len() {
        2 => Some(if year < 50 { year + 2000 } else { year + 1900 }),
        4 => Some(year),
        _ => None,
    }
}

fn parse_rss_clock(value: &str) -> Option<(u8, u8, u8, u16)> {
    let parts = value.split(':').collect::<Vec<_>>();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    let hour = parse_fixed_digits(parts[0], 2, 2)?;
    let minute = parse_fixed_digits(parts[1], 2, 2)?;
    let (second, fraction) = match parts.get(2) {
        None => (0, 0),
        Some(value) => {
            let (second, fraction) = value.split_once('.').unwrap_or((value, ""));
            let second = parse_fixed_digits(second, 2, 2)?;
            if value.ends_with('.') {
                return None;
            }
            (second, parse_fraction(fraction)?)
        }
    };
    Some((hour, minute, second, fraction))
}

fn parse_fraction(value: &str) -> Option<u16> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return if value.is_empty() { Some(0) } else { None };
    }
    value
        .chars()
        .take(3)
        .collect::<String>()
        .parse::<u16>()
        .ok()
        .map(|fraction| fraction * 10_u16.pow(3_u32.saturating_sub(value.len().min(3) as u32)))
}

fn normalize_rss_zone(value: &str) -> Option<i32> {
    if value.eq_ignore_ascii_case("GMT") || value.eq_ignore_ascii_case("UTC") {
        return Some(0);
    }
    if value.len() != 5 || !matches!(value.as_bytes()[0], b'+' | b'-') {
        return None;
    }
    let hours = parse_fixed_digits(&value[1..3], 2, 2)? as i32;
    let minutes = parse_fixed_digits(&value[3..5], 2, 2)? as i32;
    (hours <= 23 && minutes <= 59)
        .then_some((hours * 60 + minutes) * 60 * if value.as_bytes()[0] == b'-' { -1 } else { 1 })
}

fn parse_fixed_digits(value: &str, min: usize, max: usize) -> Option<u8> {
    if !(min..=max).contains(&value.len()) || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

fn timestamp_from_components(components: TimestampComponents) -> Option<u64> {
    let date = Date::from_calendar_date(
        components.year,
        Month::try_from(components.month).ok()?,
        components.day,
    )
    .ok()?;
    let time = Time::from_hms_milli(
        components.hour,
        components.minute,
        components.second,
        components.millisecond,
    )
    .ok()?;
    let offset = UtcOffset::from_whole_seconds(components.offset_seconds).ok()?;
    timestamp_milliseconds(PrimitiveDateTime::new(date, time).assume_offset(offset))
}

fn has_colon_offset(value: &str) -> bool {
    let Some(suffix) = value.get(value.len().saturating_sub(6)..) else {
        return false;
    };
    let bytes = suffix.as_bytes();
    bytes.len() == 6
        && (bytes[0] == b'+' || bytes[0] == b'-')
        && bytes[1].is_ascii_digit()
        && bytes[2].is_ascii_digit()
        && bytes[3] == b':'
        && bytes[4].is_ascii_digit()
        && bytes[5].is_ascii_digit()
}

fn has_compact_offset(value: &str) -> bool {
    let Some(suffix) = value.get(value.len().saturating_sub(5)..) else {
        return false;
    };
    let bytes = suffix.as_bytes();
    bytes.len() == 5
        && (bytes[0] == b'+' || bytes[0] == b'-')
        && bytes[1..].iter().all(u8::is_ascii_digit)
}

fn ends_with_ascii_case_insensitive(value: &str, suffix: &str) -> bool {
    value.len() >= suffix.len() && value[value.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

fn insert_iso_separator(value: String) -> Option<String> {
    let separator = value.find(' ')?;
    let mut normalized = value;
    normalized.replace_range(separator..=separator, "T");
    if let Some(suffix) = normalized.get(11..)
        && let Some(gap) = suffix.find(" +").or_else(|| suffix.find(" -"))
    {
        normalized.remove(11 + gap);
    }
    Some(normalized)
}

fn timestamp_milliseconds(value: OffsetDateTime) -> Option<u64> {
    let milliseconds = value.unix_timestamp_nanos().checked_div(1_000_000)?;
    (milliseconds > 0 && milliseconds <= i128::from(MAX_ARTICLE_MILLISECONDS))
        .then_some(milliseconds as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(value: &Value) -> u64 {
        normalize_history_since(value)
            .and_then(|value| value.as_u64())
            .expect("valid normalized timestamp")
    }

    #[test]
    fn normalizes_seconds_milliseconds_and_numeric_strings() {
        assert_eq!(number(&serde_json::json!(1_780_000_000)), 1_780_000_000_000);
        assert_eq!(
            number(&serde_json::json!(1_780_000_000_000_u64)),
            1_780_000_000_000
        );
        assert_eq!(number(&serde_json::json!("1780000000")), 1_780_000_000_000);
        assert_eq!(
            number(&serde_json::json!("1780000000000")),
            1_780_000_000_000
        );
    }

    #[test]
    fn rejects_positive_seconds_that_truncate_to_zero_milliseconds() {
        for value in [serde_json::json!(0.0001), serde_json::json!("0.0001")] {
            assert_eq!(normalize_history_since(&value), None, "{value:?}");
        }
    }

    #[test]
    fn encodes_early_milliseconds_as_utc_dates_and_keeps_modern_milliseconds_numeric() {
        for (input, expected) in [
            (
                serde_json::json!("1970-01-01T00:00:00.001Z"),
                serde_json::json!("1970-01-01T00:00:00.001Z"),
            ),
            (
                serde_json::json!("1971-01-01"),
                serde_json::json!("1971-01-01T00:00:00.000Z"),
            ),
            (
                serde_json::json!("1973-03-03T09:46:39.999Z"),
                serde_json::json!("1973-03-03T09:46:39.999Z"),
            ),
            (
                serde_json::json!("1973-03-03T09:46:40.000Z"),
                serde_json::json!(100_000_000_000_u64),
            ),
            (
                serde_json::json!("2023-11-14T00:00:00+08:00"),
                serde_json::json!(1_699_891_200_000_u64),
            ),
        ] {
            assert_eq!(
                history_since_wire_value(&input),
                Some(expected.clone()),
                "{input:?}"
            );
        }
    }

    #[test]
    fn old_wire_timestamp_encoding_rejects_zero_millisecond_values() {
        for input in [serde_json::json!(0.0001), serde_json::json!("0.0001")] {
            assert_eq!(history_since_wire_value(&input), None, "{input:?}");
        }
    }

    #[test]
    fn normalizes_utc_dates_and_explicit_timezone_strings() {
        assert_eq!(number(&serde_json::json!("2026-06-20")), 1_781_913_600_000);
        assert_eq!(
            number(&serde_json::json!("2026-06-20T12:00:00+08:00")),
            1_781_928_000_000
        );
        assert_eq!(
            number(&serde_json::json!("2026-06-20 04:00:00 UTC")),
            1_781_928_000_000
        );
        assert_eq!(
            number(&serde_json::json!("2026-06-20 04:00:00 GMT")),
            1_781_928_000_000
        );
        assert_eq!(
            number(&serde_json::json!("2026-06-20T12:00:00+0800")),
            1_781_928_000_000
        );
        assert_eq!(
            number(&serde_json::json!("2026-06-20 12:00:00+08:00")),
            1_781_928_000_000
        );
        assert_eq!(
            number(&serde_json::json!("2026-06-20T12:00:00 UTC")),
            1_781_956_800_000
        );
        assert_eq!(
            number(&serde_json::json!("2026-06-20T12:00:00UTC")),
            1_781_956_800_000
        );
        assert_eq!(
            number(&serde_json::json!("Thu, 26 Nov 2026 07:53:35 GMT")),
            1_795_679_615_000
        );
    }

    #[test]
    fn normalizes_latestnews_calendar_clocks_without_seconds() {
        for (value, expected) in [
            ("2026-11-26T07:53Z", 1_795_679_580_000),
            ("2026-11-26 07:53 UTC", 1_795_679_580_000),
            ("2026-11-26T07:53+08:00", 1_795_650_780_000),
            ("2026-11-26 15:53 +0800", 1_795_679_580_000),
        ] {
            let actual =
                normalize_history_since(&serde_json::json!(value)).and_then(|value| value.as_u64());
            assert_eq!(actual, Some(expected), "{value}");
        }
        assert!(normalize_history_since(&serde_json::json!("2026-11-26T07:53")).is_none());
        assert!(normalize_history_since(&serde_json::json!("2026-11-26T07:53.123Z")).is_none());
        assert!(normalize_history_since(&serde_json::json!("a +0800")).is_none());
    }

    #[test]
    fn normalizes_latestnews_rss_dates_with_two_digit_years_and_offsets() {
        assert_eq!(
            number(&serde_json::json!("26 Nov 26 09:53:35 +0200")),
            1_795_679_615_000
        );
        assert_eq!(
            number(&serde_json::json!("26 Nov 2026 07:53 GMT")),
            1_795_679_580_000
        );
    }

    #[test]
    fn rejects_invalid_zero_negative_unzoned_and_out_of_range_values() {
        for value in [
            serde_json::json!(0),
            serde_json::json!(-1),
            serde_json::json!(MAX_ARTICLE_MILLISECONDS + 1),
            serde_json::json!("2026-02-30"),
            serde_json::json!("Mon, 30 Feb 2026 12:00:00 GMT"),
            serde_json::json!("31 Apr 2026 12:00:00 +0800"),
            serde_json::json!("2026-06-20 12:00:00"),
            serde_json::json!("2026-06-20T12:00:00"),
            serde_json::json!("26 Nov 2026 07:53:35 +2460"),
            serde_json::json!("1."),
            serde_json::json!(".1"),
            serde_json::json!("not-a-date"),
            serde_json::json!(true),
        ] {
            assert!(normalize_history_since(&value).is_none(), "{value:?}");
        }
    }
}
