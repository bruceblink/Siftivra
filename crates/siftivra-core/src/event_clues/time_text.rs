use std::ops::Range;
use time::{Date, Month, OffsetDateTime, format_description::well_known::Rfc3339};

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
    if !next.is_empty()
        && (next.starts_with(['+', '-'])
            || (next.as_bytes()[0].is_ascii_digit() && next.contains(':')))
    {
        return None;
    }
    let value = parse_time(token)?;
    Some((start..start + token.len(), value))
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
