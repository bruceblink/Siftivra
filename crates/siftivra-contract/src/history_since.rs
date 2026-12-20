//! Normalization for the history search `since` query.
//!
//! LatestNews accepts seconds, milliseconds, UTC dates, and timestamps with
//! an explicit timezone, then echoes one UTC millisecond number in `meta`.
//! Keeping this conversion in the contract crate makes request construction
//! and response echo validation use the same rule.

use serde_json::Value;
use time::{Date, OffsetDateTime, PrimitiveDateTime, Time, format_description};

use crate::history::MAX_ARTICLE_MILLISECONDS;

const SECONDS_THRESHOLD: f64 = 100_000_000_000.0;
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
    let milliseconds = if value < SECONDS_THRESHOLD {
        value * 1000.0
    } else {
        value
    };
    if !milliseconds.is_finite() || milliseconds <= 0.0 {
        return None;
    }
    let milliseconds = milliseconds.trunc();
    (milliseconds <= MAX_ARTICLE_MILLISECONDS as f64).then_some(milliseconds as u64)
}

fn parse_date(value: &str) -> Option<u64> {
    if value.len() == 10 && value.as_bytes().get(4) == Some(&b'-') {
        let format = format_description::parse_borrowed::<3>("[year]-[month]-[day]").ok()?;
        let date = Date::parse(value, &format).ok()?;
        return timestamp_milliseconds(PrimitiveDateTime::new(date, Time::MIDNIGHT).assume_utc());
    }

    let normalized = normalize_timezone_suffix(value)?;
    let timestamp =
        OffsetDateTime::parse(&normalized, &format_description::well_known::Rfc3339).ok()?;
    timestamp_milliseconds(timestamp)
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
    if !has_iso_separator
        && (ends_with_ascii_case_insensitive(&normalized, " GMT")
            || ends_with_ascii_case_insensitive(&normalized, " UTC"))
    {
        normalized.truncate(normalized.len().saturating_sub(4));
        normalized = normalized.trim_end().to_owned();
        normalized.push('Z');
        if !has_iso_separator {
            normalized = insert_iso_separator(normalized)?;
        }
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
    }

    #[test]
    fn rejects_invalid_zero_negative_unzoned_and_out_of_range_values() {
        for value in [
            serde_json::json!(0),
            serde_json::json!(-1),
            serde_json::json!(MAX_ARTICLE_MILLISECONDS + 1),
            serde_json::json!("2026-06-20 12:00:00"),
            serde_json::json!("2026-06-20T12:00:00"),
            serde_json::json!("2026-06-20T12:00:00 UTC"),
            serde_json::json!("2026-06-20T12:00:00 GMT"),
            serde_json::json!("2026-06-20 12:00:00+00:00"),
            serde_json::json!("1."),
            serde_json::json!(".1"),
            serde_json::json!("not-a-date"),
            serde_json::json!(true),
        ] {
            assert!(normalize_history_since(&value).is_none(), "{value:?}");
        }
    }
}
