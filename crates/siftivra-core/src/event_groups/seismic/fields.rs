//! Parse the two supported structured bulletin formats. The caller has already
//! verified visibility, authorization and complete-passage boundaries. A
//! successful parse identifies the reporting agency and its own measurement.
use super::{Agency, Origin};
use crate::event_groups::PassageId;
use std::collections::BTreeMap;
use time::format_description::well_known::Rfc3339;
use time::{Date, Month, OffsetDateTime, Time, UtcOffset};

const USGS_URL: &str = "https://earthquake.usgs.gov/earthquakes/eventpage/";
const CANADA_URL: &str = "https://earthquakescanada.nrcan.gc.ca/recent/";
const MAX_FIELDS: usize = 32;

pub(super) fn parse(passage: &PassageId, body: &str) -> Option<Origin> {
    if body.len() > crate::local_filter::MAX_TEXT_BYTES || body.contains(['\r', '\n']) {
        return None;
    }
    let url = passage.url.as_str();
    if let Some(id) = url.strip_prefix(USGS_URL) {
        return parse_usgs(passage, body, id);
    }
    let archive = url.strip_prefix(CANADA_URL)?;
    parse_canada(passage, body, archive)
}

// Preserve empty values in unrelated catalogue fields. Duplicate names and
// malformed field boundaries make the entire record ambiguous.
fn fields<'a>(body: &'a str, separator: &str) -> Option<BTreeMap<&'a str, &'a str>> {
    let mut result: BTreeMap<&str, &str> = BTreeMap::new();
    for (index, field) in body.split(separator).enumerate() {
        if index >= MAX_FIELDS {
            return None;
        }
        let (key, value) = field.split_once(':')?;
        let key = key.trim();
        if key.is_empty()
            || key.len() > 64
            || !key
                .chars()
                .all(|c| c.is_alphabetic() || c == ' ' || c == '_')
            || result
                .keys()
                .any(|previous| previous.eq_ignore_ascii_case(key))
        {
            return None;
        }
        result.insert(key, value.trim());
    }
    Some(result)
}

fn parse_usgs(passage: &PassageId, body: &str, id: &str) -> Option<Origin> {
    // A canonical event page has exactly one case-sensitive ASCII identifier.
    if !(4..=32).contains(&id.len())
        || !id.starts_with("us")
        || !id.bytes().all(|b| b.is_ascii_alphanumeric())
        || !id[2..].bytes().any(|b| b.is_ascii_digit())
    {
        return None;
    }
    let fields = fields(body, ";")?;
    if fields.get("id")? != &id
        || fields.get("type")? != &"earthquake"
        || fields.get("status")? != &"reviewed"
        || fields.get("net")? != &"us"
        || fields.get("locationSource")? != &"us"
        || fields.get("magSource")? != &"us"
    {
        return None;
    }
    let occurred = rfc3339_utc(fields.get("time")?)?;
    let latitude_deg = decimal(fields.get("latitude")?, 90.0, true)?;
    let longitude_deg = decimal(fields.get("longitude")?, 180.0, true)?;
    Some(Origin {
        passage: passage.clone(),
        agency: Agency::Usgs,
        event_id: id.to_owned(),
        occurred,
        latitude_deg,
        longitude_deg,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Language {
    English,
    French,
}

fn parse_canada(passage: &PassageId, body: &str, archive: &str) -> Option<Origin> {
    let mut path = archive.split('/');
    let year = path.next()?;
    let key = path.next()?;
    let language = match path.next()? {
        "index-en.php" => Language::English,
        "index-fr.php" => Language::French,
        _ => return None,
    };
    if path.next().is_some() || year.len() != 4 || key.len() != 13 {
        return None;
    }
    let fields = fields(body, "|")?;
    if fields.iter().any(|(key, value)| {
        key.eq_ignore_ascii_case("type")
            && !matches!(value.to_lowercase().as_str(), "earthquake" | "séisme")
    }) {
        return None;
    }
    let (time_key, other_time_key, zone) = match language {
        Language::English => ("UT date and time", "Date et heure TU", "UT"),
        Language::French => ("Date et heure TU", "UT date and time", "TU"),
    };
    if fields.contains_key(other_time_key) {
        return None;
    }
    let occurred = canada_utc(fields.get(time_key)?, zone)?;
    // The archive key uses the UTC date and minute, including across local
    // midnight. Matching the complete path excludes aliases and extra suffixes.
    let expected_year = format!("{:04}", occurred.year());
    let expected_key = format!(
        "{:04}{:02}{:02}.{:02}{:02}",
        occurred.year(),
        u8::from(occurred.month()),
        occurred.day(),
        occurred.hour(),
        occurred.minute()
    );
    if year != expected_year || key != expected_key {
        return None;
    }
    let latitude_deg = directed(fields.get("Latitude")?, language, true)?;
    let longitude_deg = directed(fields.get("Longitude")?, language, false)?;
    Some(Origin {
        passage: passage.clone(),
        agency: Agency::EarthquakesCanada,
        event_id: key.to_owned(),
        occurred,
        latitude_deg,
        longitude_deg,
    })
}

// Require explicit seconds and a known RFC 3339 offset. Catalogue update
// times never substitute for the occurrence field. Reject leap seconds and
// unknown offsets rather than silently normalizing them.
fn rfc3339_utc(value: &str) -> Option<OffsetDateTime> {
    if !value.is_ascii() || !(20..=35).contains(&value.len()) || value.ends_with("-00:00") {
        return None;
    }
    let bytes = value.as_bytes();
    if bytes.get(10) != Some(&b'T') || bytes.get(17..19)? == b"60" {
        return None;
    }
    let suffix = &value[19..];
    let zone = if let Some(fraction) = suffix.strip_prefix('.') {
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if !(1..=9).contains(&digits) {
            return None;
        }
        &fraction[digits..]
    } else {
        suffix
    };
    if !valid_zone(zone) {
        return None;
    }
    let parsed = OffsetDateTime::parse(value, &Rfc3339).ok()?;
    // Avoid conversion beyond the representable date range.
    if !(1..9999).contains(&parsed.year()) {
        return None;
    }
    Some(parsed.to_offset(UtcOffset::UTC))
}

fn valid_zone(zone: &str) -> bool {
    if zone == "Z" {
        return true;
    }
    let bytes = zone.as_bytes();
    bytes.len() == 6
        && matches!(bytes[0], b'+' | b'-')
        && bytes[3] == b':'
        && digits(&bytes[1..3]).is_some_and(|hour| hour <= 23)
        && digits(&bytes[4..6]).is_some_and(|minute| minute <= 59)
}

fn canada_utc(value: &str, zone: &str) -> Option<OffsetDateTime> {
    if !value.is_ascii() {
        return None;
    }
    let (date, clock) = value.split_once(' ')?;
    let (clock, actual_zone) = clock.split_once(' ')?;
    if actual_zone != zone || date.len() != 10 || clock.len() != 8 {
        return None;
    }
    let date = date.as_bytes();
    let clock = clock.as_bytes();
    if date[4] != b'-' || date[7] != b'-' || clock[2] != b':' || clock[5] != b':' {
        return None;
    }
    let year = i32::from(digits(&date[..4])?);
    if year == 0 {
        return None;
    }
    let month = Month::try_from(u8::try_from(digits(&date[5..7])?).ok()?).ok()?;
    let day = u8::try_from(digits(&date[8..])?).ok()?;
    let hour = u8::try_from(digits(&clock[..2])?).ok()?;
    let minute = u8::try_from(digits(&clock[3..5])?).ok()?;
    let second = u8::try_from(digits(&clock[6..])?).ok()?;
    let date = Date::from_calendar_date(year, month, day).ok()?;
    let time = Time::from_hms(hour, minute, second).ok()?;
    Some(date.with_time(time).assume_utc())
}

fn digits(bytes: &[u8]) -> Option<u16> {
    bytes.iter().try_fold(0u16, |value, &byte| {
        if !byte.is_ascii_digit() {
            return None;
        }
        value.checked_mul(10)?.checked_add(u16::from(byte - b'0'))
    })
}

fn decimal(value: &str, limit: f64, signed: bool) -> Option<f64> {
    if value.is_empty() || value.len() > 32 || !value.is_ascii() {
        return None;
    }
    let magnitude = if signed {
        value.strip_prefix('-').unwrap_or(value)
    } else {
        value
    };
    let mut parts = magnitude.split('.');
    if !parts.next()?.bytes().all(|b| b.is_ascii_digit())
        || magnitude.starts_with('.')
        || parts
            .next()
            .is_some_and(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
        || parts.next().is_some()
    {
        return None;
    }
    let value = value.parse::<f64>().ok()?;
    (value.is_finite() && value.abs() <= limit).then_some(value)
}

fn directed(value: &str, language: Language, latitude: bool) -> Option<f64> {
    let (magnitude, direction) = value.split_once(' ')?;
    let positive = match (language, latitude) {
        (Language::English, true) => (["N", "North"], ["S", "South"]),
        (Language::English, false) => (["E", "East"], ["W", "West"]),
        (Language::French, true) => (["N", "Nord"], ["S", "Sud"]),
        (Language::French, false) => (["E", "Est"], ["O", "Ouest"]),
    };
    let magnitude = decimal(magnitude, if latitude { 90.0 } else { 180.0 }, false)?;
    if positive.0.iter().any(|d| d.eq_ignore_ascii_case(direction)) {
        Some(magnitude)
    } else if positive.1.iter().any(|d| d.eq_ignore_ascii_case(direction)) {
        Some(-magnitude)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event_groups::PassageId;
    use crate::vnext::CanonicalArticleUrl;

    fn passage(url: &str) -> PassageId {
        PassageId {
            source: 17,
            url: CanonicalArticleUrl::parse(url).unwrap(),
            version: 3,
            start: 0,
            end: 1,
        }
    }

    const US_URL: &str = "https://earthquake.usgs.gov/earthquakes/eventpage/usABC123";
    const US_BODY: &str = "updated: 2031-04-03T05:06:07Z; time: 2031-04-01T02:03:04.125Z; latitude: 42.5; longitude: -120.25; type: earthquake; net: us; locationSource: us; magSource: us; id: usABC123; status: reviewed";
    const CA_EN: &str =
        "https://earthquakescanada.nrcan.gc.ca/recent/2031/20310401.0203/index-en.php";
    const CA_FR: &str =
        "https://earthquakescanada.nrcan.gc.ca/recent/2031/20310401.0203/index-fr.php";
    const EN_BODY: &str = "Local date: 2031-03-31 | Latitude: 42.5 North | Longitude: 120.25 West | UT date and time: 2031-04-01 02:03:04 UT";
    const FR_BODY: &str = "Date locale : 2031-03-31 | Latitude : 42.5 nord | Longitude : 120.25 ouest | Date et heure TU : 2031-04-01 02:03:04 TU";

    #[test]
    fn origins_use_occurrence_and_preserve_passage_identity() {
        let p = passage(US_URL);
        let origin = parse(&p, US_BODY).unwrap();
        assert_eq!(origin.passage, p);
        assert_eq!(origin.event_id, "usABC123");
        assert_eq!(origin.occurred.nanosecond(), 125_000_000);
        assert_eq!(origin.occurred.date().to_string(), "2031-04-01");
        assert_eq!(origin.latitude_deg, 42.5);
        assert_eq!(origin.longitude_deg, -120.25);
    }

    #[test]
    fn canada_languages_share_archive_key_and_utc_occurrence() {
        let en = parse(&passage(CA_EN), EN_BODY).unwrap();
        let fr = parse(&passage(CA_FR), FR_BODY).unwrap();
        assert_eq!(en.event_id, "20310401.0203");
        assert_eq!(en.event_id, fr.event_id);
        assert_eq!(en.occurred, fr.occurred);
        assert_eq!(en.latitude_deg, fr.latitude_deg);
        assert_eq!(en.longitude_deg, fr.longitude_deg);
        assert_ne!(en.passage.url, fr.passage.url);
        assert_eq!(en.agency, Agency::EarthquakesCanada);
        assert!(parse(&passage(CA_FR), &format!("{FR_BODY} | Type : séisme")).is_some());
    }

    #[test]
    fn usgs_rejects_wrong_roles_duplicate_fields_and_bad_values() {
        let p = passage(US_URL);
        for body in [
            US_BODY.replace("time: 2031-04-01T02:03:04.125Z; ", ""),
            US_BODY.replace("locationSource: us", "locationSource: xx"),
            US_BODY.replace("magSource: us", "magSource: xx"),
            US_BODY.replace("net: us", "net: xx"),
            US_BODY.replace("status: reviewed", "status: automatic"),
            US_BODY.replace("type: earthquake", "type: quarry blast"),
            US_BODY.replace("id: usABC123", "id: usabc123"),
            format!("{US_BODY}; time: 2031-04-01T02:03:04Z"),
            US_BODY.replace("42.5", "NaN"),
            US_BODY.replace("-120.25", "-181"),
            US_BODY.replace("04.125Z", "60Z"),
            US_BODY.replace("04.125Z", "04"),
            US_BODY.replace("04.125Z", "04+24:00"),
            US_BODY.replace("04.125Z", "04+01:60"),
            US_BODY.replace("04.125Z", "04-00:00"),
            format!("{US_BODY}; Time: 2031-04-01T02:03:04Z"),
        ] {
            assert!(parse(&p, &body).is_none(), "{body}");
        }
    }

    #[test]
    fn canada_rejects_ambiguous_or_incomplete_fields() {
        let p = passage(CA_EN);
        for body in [
            EN_BODY.replace("02:03:04 UT", "02:03 UT"),
            EN_BODY.replace("02:03:04 UT", "02:03:04"),
            EN_BODY.replace("02:03:04 UT", "02:03:04 TU"),
            EN_BODY.replace("42.5 North", "42.5"),
            EN_BODY.replace("42.5 North", "91 North"),
            EN_BODY.replace("120.25 West", "-120.25 West"),
            EN_BODY.replace("2031-04-01 02:03:04", "2031-04-01 02:04:04"),
            format!("{EN_BODY} | Latitude: 42.5 North"),
            format!("{EN_BODY} | Date et heure TU: 2031-04-01 02:03:04 TU"),
            format!("{EN_BODY} | Type: explosion"),
        ] {
            assert!(parse(&p, &body).is_none(), "{body}");
        }
        assert!(parse(&passage(CA_FR), EN_BODY).is_none());
    }

    #[test]
    fn urls_require_exact_official_hosts_paths_and_matching_keys() {
        for url in [
            "http://earthquake.usgs.gov/earthquakes/eventpage/usABC123",
            "https://earthquake.usgs.gov.example.test/earthquakes/eventpage/usABC123",
            "https://earthquake.usgs.gov/earthquakes/eventpage/usABC123?x=1",
            "https://earthquake.usgs.gov/earthquakes/eventpage/usABC123#x",
            "https://earthquake.usgs.gov/earthquakes/eventpage/usabc123",
            "https://earthquake.usgs.gov/earthquakes/eventpage/usABC123/extra",
        ] {
            assert!(parse(&passage(url), US_BODY).is_none(), "{url}");
        }
        for url in [
            "https://earthquakescanada.nrcan.gc.ca.example.test/recent/2031/20310401.0203/index-en.php",
            "https://earthquakescanada.nrcan.gc.ca/recent/2030/20310401.0203/index-en.php",
            "https://earthquakescanada.nrcan.gc.ca/recent/2031/20310401.0204/index-en.php",
            "https://earthquakescanada.nrcan.gc.ca/recent/2031/20310401.0203/index-en.php?x=1",
        ] {
            assert!(parse(&passage(url), EN_BODY).is_none(), "{url}");
        }
        let no_digit = passage("https://earthquake.usgs.gov/earthquakes/eventpage/usABCDE");
        assert!(parse(&no_digit, &US_BODY.replace("usABC123", "usABCDE")).is_none());
    }

    #[test]
    fn explicit_offset_is_normalized_to_utc() {
        let p = passage(US_URL);
        let utc = parse(&p, US_BODY).unwrap();
        let offset = parse(&p, &US_BODY.replace("02:03:04.125Z", "03:03:04.125+01:00")).unwrap();
        assert_eq!(utc.occurred, offset.occurred);
        assert_eq!(offset.occurred.offset(), UtcOffset::UTC);
    }
}
