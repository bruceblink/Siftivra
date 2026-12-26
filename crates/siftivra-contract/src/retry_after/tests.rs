use std::time::{Duration, SystemTime, UNIX_EPOCH};

use time::{Date, Month, PrimitiveDateTime, Time};

use super::parse_retry_after;

fn at(year: i32, month: Month, day: u8, hour: u8, minute: u8, second: u8) -> SystemTime {
    let timestamp = PrimitiveDateTime::new(
        Date::from_calendar_date(year, month, day).unwrap(),
        Time::from_hms(hour, minute, second).unwrap(),
    )
    .assume_utc()
    .unix_timestamp();
    if timestamp >= 0 {
        UNIX_EPOCH + Duration::from_secs(timestamp as u64)
    } else {
        UNIX_EPOCH - Duration::from_secs(timestamp.unsigned_abs())
    }
}

#[test]
fn seconds_accept_http_whitespace_and_saturate() {
    let now = UNIX_EPOCH;
    for (value, seconds) in [
        ("0", 0),
        ("  00120\t", 120),
        ("18446744073709551615", u64::MAX),
    ] {
        assert_eq!(
            parse_retry_after(value, now),
            Some(Duration::from_secs(seconds))
        );
    }
    let large = "9".repeat(1024);
    assert_eq!(
        parse_retry_after(&large, now),
        Some(Duration::from_secs(u64::MAX))
    );
    assert_eq!(parse_retry_after(&format!("{large}x"), now), None);
}

#[test]
fn all_http_date_forms_have_the_same_wait() {
    let now = at(1994, Month::November, 6, 8, 49, 30);
    for value in [
        "Sun, 06 Nov 1994 08:49:37 GMT",
        "Sunday, 06-Nov-94 08:49:37 GMT",
        "Sun Nov  6 08:49:37 1994",
        "Sun Nov 06 08:49:37 1994",
    ] {
        assert_eq!(
            parse_retry_after(value, now),
            Some(Duration::from_secs(7)),
            "{value}"
        );
    }
    assert_eq!(
        parse_retry_after(
            "Sun, 06 Nov 1994 08:49:37 GMT",
            now + Duration::from_millis(750)
        ),
        Some(Duration::from_millis(6250))
    );
    assert_eq!(
        parse_retry_after(
            "Sun, 06 Nov 1994 08:49:37 GMT",
            now + Duration::from_secs(8)
        ),
        Some(Duration::ZERO)
    );
}

#[test]
fn obsolete_year_uses_the_fifty_year_calendar_boundary() {
    let now = at(2026, Month::November, 6, 8, 49, 37);
    let cutoff = at(2076, Month::November, 6, 8, 49, 37);
    assert_eq!(
        parse_retry_after("Friday, 06-Nov-76 08:49:37 GMT", now),
        Some(cutoff.duration_since(now).unwrap())
    );
    assert_eq!(
        parse_retry_after("Friday, 06-Nov-76 08:49:38 GMT", now),
        Some(Duration::ZERO)
    );
    let now = at(2090, Month::January, 1, 0, 0, 0);
    let target = at(2110, Month::January, 1, 0, 0, 0);
    assert_eq!(
        parse_retry_after("Saturday, 01-Jan-10 00:00:00 GMT", now),
        Some(target.duration_since(now).unwrap())
    );
}

#[test]
fn leap_second_and_pre_epoch_receipt_are_supported() {
    let now = at(1969, Month::December, 31, 23, 59, 59);
    assert_eq!(
        parse_retry_after("Wed, 31 Dec 1969 23:59:60 GMT", now),
        Some(Duration::from_secs(1))
    );
    assert_eq!(
        parse_retry_after("Thu, 01 Jan 1970 00:00:01 GMT", now),
        Some(Duration::from_secs(2))
    );
    assert_eq!(
        parse_retry_after("Wed, 31 Dec 1969 22:59:60 GMT", now),
        None
    );
}

#[test]
fn rejects_malformed_fields_and_impossible_dates() {
    for value in [
        "",
        " ",
        "-1",
        "+1",
        "1.5",
        "1, 2",
        "1\n",
        "１２",
        "Sun, 6 Nov 1994 08:49:37 GMT",
        "Sun, 06 Nov 1994 08:49:61 GMT",
        "Sun, 31 Feb 1994 08:49:37 GMT",
        "Sun, 06 Nov 1994 24:00:00 GMT",
        "Sun, 06 Nov 1994 08:49:37 UTC",
        "Sun, 06 nov 1994 08:49:37 GMT",
        "Sunday, 6-Nov-94 08:49:37 GMT",
        "Sun Nov 6 08:49:37 1994",
        "Sun Nov  06 08:49:37 1994",
        "Sun, 06 Nov 1994 08:49:37 GMT, 120",
    ] {
        assert_eq!(parse_retry_after(value, UNIX_EPOCH), None, "{value:?}");
    }
}
