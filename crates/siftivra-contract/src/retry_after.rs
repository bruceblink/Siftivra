//! Parsing of the HTTP Retry-After response field (RFC 9110, sections
//! 5.6.7 and 10.2.3). The caller supplies the response receipt time.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time};

/// Returns the requested wait, or None for a malformed field.
///
/// A date in the past means no wait. Decimal values larger than a Duration
/// can represent saturate so that a large valid value never becomes a short
/// wait. Only HTTP optional whitespace is stripped around the field.
pub fn parse_retry_after(value: &str, received_at: SystemTime) -> Option<Duration> {
    let value = value.trim_matches([' ', '\t']);
    if value.is_empty() {
        return None;
    }
    if value.bytes().all(|byte| byte.is_ascii_digit()) {
        let seconds = value.bytes().fold(0_u64, |seconds, byte| {
            seconds
                .saturating_mul(10)
                .saturating_add(u64::from(byte - b'0'))
        });
        return Some(Duration::from_secs(seconds));
    }
    // All three HTTP-date forms are at most 33 ASCII bytes. Bound the date
    // parser's work and allocations before splitting the field.
    if value.len() > 33 || !value.is_ascii() {
        return None;
    }
    let received = system_time_nanos(received_at);
    let parts = parse_http_date(value)?;
    let year = match parts.year {
        Year::Full(year) => year,
        Year::Short(year) => {
            let now = OffsetDateTime::from_unix_timestamp_nanos(received).ok()?;
            expand_year(year, &parts, now)
        }
    };
    let date =
        Date::from_calendar_date(year, Month::try_from(parts.month).ok()?, parts.day).ok()?;
    // HTTP permits a leap second at 23:59:60. Represent it as the next
    // second after 23:59:59 because Unix timestamps do not include leap seconds.
    let leap_second = parts.second == 60;
    if parts.second > 60 || (leap_second && (parts.hour != 23 || parts.minute != 59)) {
        return None;
    }
    let time = Time::from_hms(parts.hour, parts.minute, parts.second.min(59)).ok()?;
    let timestamp = PrimitiveDateTime::new(date, time)
        .assume_utc()
        .unix_timestamp_nanos()
        + if leap_second { 1_000_000_000 } else { 0 };
    let nanos = (timestamp - received).max(0) as u128;
    let seconds = nanos / 1_000_000_000;
    if seconds > u128::from(u64::MAX) {
        return Some(Duration::MAX);
    }
    Some(Duration::new(
        seconds as u64,
        (nanos % 1_000_000_000) as u32,
    ))
}

fn system_time_nanos(value: SystemTime) -> i128 {
    match value.duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_nanos() as i128,
        Err(error) => -(error.duration().as_nanos() as i128),
    }
}

#[derive(Clone, Copy)]
enum Year {
    Full(i32),
    Short(i32),
}

struct DateParts {
    year: Year,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
}

fn expand_year(year: i32, parts: &DateParts, now: OffsetDateTime) -> i32 {
    // Choose the most recent year with these digits that is at most fifty
    // calendar years ahead of the receipt time.
    let mut candidate = (now.year() + 50).div_euclid(100) * 100 + year;
    let candidate_date = (
        candidate,
        parts.month,
        parts.day,
        parts.hour,
        parts.minute,
        parts.second,
    );
    let cutoff = (
        now.year() + 50,
        now.month() as u8,
        now.day(),
        now.hour(),
        now.minute(),
        now.second(),
    );
    if candidate_date > cutoff {
        candidate -= 100;
    }
    candidate
}

fn parse_http_date(value: &str) -> Option<DateParts> {
    if let Some((weekday, rest)) = value.split_once(", ") {
        if short_weekday(weekday) {
            let [day, month, year, clock, "GMT"]: [&str; 5] =
                rest.split(' ').collect::<Vec<_>>().try_into().ok()?
            else {
                return None;
            };
            if day.len() != 2 {
                return None;
            }
            return date_parts(day, month, Year::Full(digits(year, 4)?), clock);
        }
        if !long_weekday(weekday) {
            return None;
        }
        let [date, clock, "GMT"]: [&str; 3] =
            rest.split(' ').collect::<Vec<_>>().try_into().ok()?
        else {
            return None;
        };
        let [day, month, year]: [&str; 3] = date.split('-').collect::<Vec<_>>().try_into().ok()?;
        if day.len() != 2 {
            return None;
        }
        return date_parts(day, month, Year::Short(digits(year, 2)?), clock);
    }
    let fields: Vec<_> = value.split(' ').collect();
    let (weekday, month, day, clock, year) = match fields.as_slice() {
        [weekday, month, day, clock, year] if day.len() == 2 => {
            (*weekday, *month, *day, *clock, *year)
        }
        [weekday, month, "", day, clock, year] if day.len() == 1 => {
            (*weekday, *month, *day, *clock, *year)
        }
        _ => return None,
    };
    if !short_weekday(weekday) {
        return None;
    }
    // The asctime form has a space before a one-digit day.
    date_parts(day, month, Year::Full(digits(year, 4)?), clock)
}

fn date_parts(day: &str, month: &str, year: Year, clock: &str) -> Option<DateParts> {
    let [hour, minute, second]: [&str; 3] = clock.split(':').collect::<Vec<_>>().try_into().ok()?;
    Some(DateParts {
        year,
        month: month_number(month)?,
        day: digits(day, day.len())?
            .try_into()
            .ok()
            .filter(|_| (1..=2).contains(&day.len()))?,
        hour: digits(hour, 2)?.try_into().ok()?,
        minute: digits(minute, 2)?.try_into().ok()?,
        second: digits(second, 2)?.try_into().ok()?,
    })
}

fn digits(value: &str, width: usize) -> Option<i32> {
    if value.len() != width || width == 0 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

fn short_weekday(value: &str) -> bool {
    matches!(value, "Mon" | "Tue" | "Wed" | "Thu" | "Fri" | "Sat" | "Sun")
}

fn long_weekday(value: &str) -> bool {
    matches!(
        value,
        "Monday" | "Tuesday" | "Wednesday" | "Thursday" | "Friday" | "Saturday" | "Sunday"
    )
}

fn month_number(value: &str) -> Option<u8> {
    [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .iter()
    .position(|month| *month == value)
    .map(|index| index as u8 + 1)
}

#[cfg(test)]
mod tests;
