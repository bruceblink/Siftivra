use std::ops::Range;
use time::{Date, Month, OffsetDateTime, Time, UtcOffset, format_description::well_known::Rfc3339};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeRole {
    Occurrence,
    Publication,
    Revision,
    StatisticalPeriod,
}

#[derive(Clone, Debug)]
pub struct TimeCue {
    pub role: TimeRole,
    pub text: String,
}

/// Civil values retain their precision. Instants compare by UTC time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimeValue {
    Instant(OffsetDateTime),
    Day(Date),
    Month(i32, u8),
    Year(i32),
}

pub(super) fn after_cue(text: &str, end: usize) -> Option<(Range<usize>, TimeValue)> {
    let tail = &text[end..];
    let rest =
        tail.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, ':' | '：' | '='));
    let start = text.len() - rest.len();
    let len = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '+' | ':' | '.' | '/'))
        .map(char::len_utf8)
        .sum::<usize>();
    let token = rest[..len].strip_suffix('.').unwrap_or(&rest[..len]);
    if token.is_empty() {
        return None;
    }
    if !rest[..len].ends_with('.')
        && rest[len..]
            .chars()
            .next()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
    {
        return None;
    }
    // A separated clock or offset must not be silently reduced to a day.
    let following = rest[len..].trim_start();
    let next = following.split_whitespace().next().unwrap_or_default();
    if next.as_bytes().first().is_some_and(u8::is_ascii_digit) && next.contains(':') {
        let (consumed, value) = structured_time(token, following)?;
        let end = text.len() - following.len() + consumed;
        return Some((start..end, value));
    }
    if next.starts_with(['+', '-']) {
        return None;
    }
    let value = parse_time(token)?;
    Some((start..start + token.len(), value))
}

// Accept only a full year-first date, a separated clock, and an explicit zone.
// Return the consumed byte count within `following` to retain the original span.
fn structured_time(date: &str, following: &str) -> Option<(usize, TimeValue)> {
    if date.len() != 10 || !date.is_ascii() {
        return None;
    }
    let normalized = if date.as_bytes()[4] == b'/' && date.as_bytes()[7] == b'/' {
        date.replace('/', "-")
    } else {
        date.to_owned()
    };
    let TimeValue::Day(day) = parse_time(&normalized)? else {
        return None;
    };
    let clock_end = following
        .find(char::is_whitespace)
        .unwrap_or(following.len());
    let clock_token = &following[..clock_end];
    let (clock, zone, consumed) = if let Some(i) = clock_token.find(['+', '-']) {
        let zone = trim_field_separator(&clock_token[i..]);
        (&clock_token[..i], zone, i + zone.len())
    } else {
        let zone_start = following[clock_end..].trim_start();
        let zone_len = zone_start
            .find(char::is_whitespace)
            .unwrap_or(zone_start.len());
        let raw_zone = &zone_start[..zone_len];
        let zone = trim_field_separator(raw_zone);
        (
            clock_token,
            zone,
            following.len() - zone_start.len() + zone.len(),
        )
    };
    let zone = parse_zone(zone)?;
    let clock = parse_clock(clock)?;
    Some((
        consumed,
        TimeValue::Instant(day.with_time(clock).assume_offset(zone)),
    ))
}

// Remove one terminal separator only. Embedded punctuation remains invalid.
fn trim_field_separator(text: &str) -> &str {
    text.strip_suffix(['.', ',', ';', '。', '，', '；'])
        .unwrap_or(text)
}

fn parse_zone(zone: &str) -> Option<UtcOffset> {
    if matches!(zone, "UT" | "UTC" | "GMT") {
        return Some(UtcOffset::UTC);
    }
    let bytes = zone.as_bytes();
    if bytes.len() != 6
        || !matches!(bytes[0], b'+' | b'-')
        || bytes[3] != b':'
        || !bytes[1..3]
            .iter()
            .chain(&bytes[4..6])
            .all(u8::is_ascii_digit)
    {
        return None;
    }
    let sign = if bytes[0] == b'-' { -1 } else { 1 };
    let hours = zone[1..3].parse::<i8>().ok()?;
    let minutes = zone[4..6].parse::<i8>().ok()?;
    if hours > 23 || minutes > 59 {
        return None;
    }
    UtcOffset::from_hms(sign * hours, sign * minutes, 0).ok()
}

fn parse_clock(clock: &str) -> Option<Time> {
    if clock.len() > 18 || !clock.is_ascii() {
        return None;
    }
    let (base, fraction) = match clock.split_once('.') {
        Some((base, fraction)) => (base, Some(fraction)),
        None => (clock, None),
    };
    let parts: Vec<_> = base.split(':').collect();
    // An Instant has second precision. A minute-only clock cannot establish
    // an exact instant and must remain unknown.
    if parts.len() != 3
        || parts
            .iter()
            .any(|s| s.len() != 2 || !s.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let nanos = match fraction {
        Some(f) if (1..=9).contains(&f.len()) && f.bytes().all(|b| b.is_ascii_digit()) => {
            f.parse::<u32>().ok()? * 10u32.pow(9 - f.len() as u32)
        }
        Some(_) => return None,
        None => 0,
    };
    Time::from_hms_nano(
        parts[0].parse().ok()?,
        parts[1].parse().ok()?,
        parts[2].parse().ok()?,
        nanos,
    )
    .ok()
}

fn parse_time(token: &str) -> Option<TimeValue> {
    if token.contains('T') {
        return OffsetDateTime::parse(token, &Rfc3339)
            .ok()
            .map(TimeValue::Instant);
    }
    if !matches!(token.len(), 4 | 7 | 10) || !token.is_ascii() {
        return None;
    }
    let bytes = token.as_bytes();
    if !bytes[..4].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let year = token[..4].parse::<i32>().ok()?;
    if year == 0 {
        return None;
    }
    if token.len() == 4 {
        return Some(TimeValue::Year(year));
    }
    if bytes[4] != b'-' || !bytes[5..7].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let month = token[5..7].parse::<u8>().ok()?;
    let month_value = Month::try_from(month).ok()?;
    if token.len() == 7 {
        return Some(TimeValue::Month(year, month));
    }
    if bytes[7] != b'-' || !bytes[8..10].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let day = token[8..10].parse::<u8>().ok()?;
    Date::from_calendar_date(year, month_value, day)
        .ok()
        .map(TimeValue::Day)
}
