//! Deterministic reduction of validated source responses into scoped feed snapshots.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

const MAX_ID_LENGTH: usize = 160;
const MAX_TITLE_LENGTH: usize = 500;
const MAX_PUBLISHED_AT_LENGTH: usize = 128;
const MAX_URL_LENGTH: usize = 4_096;
const MAX_SOURCE_ITEMS: usize = 30;
const MAX_BATCH_ITEMS: usize = 100;

/// A logical feed scope. A snapshot is never read or replaced through another scope.
#[derive(Clone, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Scope(String);

impl Scope {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Scope {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for Scope {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl From<&Scope> for Scope {
    fn from(value: &Scope) -> Self {
        value.clone()
    }
}

/// One feed row before or after reduction. `source_ids` is kept sorted and unique.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub published_at: String,
    pub source_ids: BTreeSet<String>,
}

impl FeedItem {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        url: impl Into<String>,
        published_at: impl Into<String>,
        source_id: impl Into<String>,
    ) -> Self {
        let source_id = source_id.into();
        let mut source_ids = BTreeSet::new();
        if !source_id.is_empty() {
            source_ids.insert(source_id);
        }
        Self {
            id: id.into(),
            title: title.into(),
            url: url.into(),
            published_at: published_at.into(),
            source_ids,
        }
    }

    pub fn with_sources<I, S>(
        id: impl Into<String>,
        title: impl Into<String>,
        url: impl Into<String>,
        published_at: impl Into<String>,
        source_ids: I,
    ) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            id: id.into(),
            title: title.into(),
            url: url.into(),
            published_at: published_at.into(),
            source_ids: source_ids
                .into_iter()
                .map(Into::into)
                .filter(|source_id| !source_id.is_empty())
                .collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SourceStatus {
    Complete,
    Empty,
    Partial,
    Failure,
}

/// A source response. `Partial` and `Failure` are diagnostic states only; they
/// cannot replace the last complete snapshot for the same scope.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceResult {
    pub status: SourceStatus,
    pub items: Vec<FeedItem>,
}

impl SourceResult {
    pub fn new(status: SourceStatus, items: impl IntoIterator<Item = FeedItem>) -> Self {
        Self {
            status,
            items: items.into_iter().collect(),
        }
    }

    pub fn complete(items: impl IntoIterator<Item = FeedItem>) -> Self {
        Self::new(SourceStatus::Complete, items)
    }

    pub fn success(items: impl IntoIterator<Item = FeedItem>) -> Self {
        Self::complete(items)
    }

    pub fn empty() -> Self {
        Self::new(SourceStatus::Empty, std::iter::empty())
    }

    pub fn partial(items: impl IntoIterator<Item = FeedItem>) -> Self {
        Self::new(SourceStatus::Partial, items)
    }

    pub fn failure() -> Self {
        Self::new(SourceStatus::Failure, std::iter::empty())
    }
}

/// The immutable view produced by a complete result for one scope.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    pub scope: Scope,
    pub items: Vec<FeedItem>,
}

impl Snapshot {
    pub fn items(&self) -> &[FeedItem] {
        &self.items
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ApplyOutcome {
    Applied,
    Retained,
    Rejected,
}

/// Pure in-memory reducer keyed by feed scope.
#[derive(Debug, Default)]
pub struct Reducer {
    snapshots: BTreeMap<Scope, Snapshot>,
}

impl Reducer {
    pub fn apply<S>(&mut self, scope: S, result: SourceResult) -> ApplyOutcome
    where
        S: Into<Scope>,
    {
        self.apply_batch(scope, std::iter::once(result))
    }

    pub fn apply_batch<S, I>(&mut self, scope: S, results: I) -> ApplyOutcome
    where
        S: Into<Scope>,
        I: IntoIterator<Item = SourceResult>,
    {
        let scope = scope.into();
        let results: Vec<SourceResult> = results.into_iter().collect();
        let total_items = results
            .iter()
            .map(|result| result.items.len())
            .sum::<usize>();
        if total_items > MAX_BATCH_ITEMS
            || results
                .iter()
                .any(|result| result.items.len() > MAX_SOURCE_ITEMS)
        {
            return ApplyOutcome::Rejected;
        }
        if results.is_empty()
            || results.iter().any(|result| {
                matches!(result.status, SourceStatus::Partial | SourceStatus::Failure)
            })
        {
            return ApplyOutcome::Retained;
        }

        let mut items = Vec::new();
        let mut invalid_count = 0;
        for result in results {
            if matches!(result.status, SourceStatus::Empty) {
                if !result.items.is_empty() {
                    return ApplyOutcome::Rejected;
                }
                continue;
            }
            for item in result.items {
                match canonicalize_item(item) {
                    Some(item) => items.push(item),
                    None => invalid_count += 1,
                }
            }
        }
        if items.is_empty() && invalid_count > 0 {
            return ApplyOutcome::Rejected;
        }

        let snapshot = Snapshot {
            scope: scope.clone(),
            items: reduce_items(items),
        };
        self.snapshots.insert(scope, snapshot);
        ApplyOutcome::Applied
    }

    pub fn snapshot<S>(&self, scope: S) -> Option<&Snapshot>
    where
        S: Into<Scope>,
    {
        self.snapshots.get(&scope.into())
    }

    pub fn clear<S>(&mut self, scope: S) -> bool
    where
        S: Into<Scope>,
    {
        self.snapshots.remove(&scope.into()).is_some()
    }
}

fn canonicalize_item(mut item: FeedItem) -> Option<FeedItem> {
    if !valid_identifier(&item.id)
        || !valid_title(&item.title)
        || item.source_ids.is_empty()
        || item
            .source_ids
            .iter()
            .any(|source_id| !valid_identifier(source_id))
        || !valid_published_at(&item.published_at)
    {
        return None;
    }
    item.url = canonical_url(&item.url)?;
    Some(item)
}

fn valid_identifier(value: &str) -> bool {
    !value.is_empty()
        && value == value.trim()
        && value.encode_utf16().count() <= MAX_ID_LENGTH
        && value
            .chars()
            .all(|ch| !ch.is_control() && !ch.is_whitespace())
}

fn valid_title(value: &str) -> bool {
    !value.trim().is_empty()
        && value.encode_utf16().count() <= MAX_TITLE_LENGTH
        && value.chars().all(|ch| !ch.is_control())
}

fn valid_published_at(value: &str) -> bool {
    !value.trim().is_empty()
        && value.encode_utf16().count() <= MAX_PUBLISHED_AT_LENGTH
        && value.chars().all(|ch| !ch.is_control())
}

fn reduce_items(items: Vec<FeedItem>) -> Vec<FeedItem> {
    let mut by_url = BTreeMap::<String, FeedItem>::new();
    for item in items {
        let url = item.url.clone();
        match by_url.entry(url) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(item);
            }
            std::collections::btree_map::Entry::Occupied(mut entry) => {
                let existing = entry.get_mut();
                let should_replace = prefer_item(&item, existing);
                existing.source_ids.extend(item.source_ids.iter().cloned());
                if should_replace {
                    let source_ids = std::mem::take(&mut existing.source_ids);
                    let mut replacement = item;
                    replacement.source_ids.extend(source_ids);
                    *existing = replacement;
                }
            }
        }
    }

    let mut items: Vec<_> = by_url.into_values().collect();
    items.sort_by(|left, right| {
        compare_published_at(&left.published_at, &right.published_at)
            .then_with(|| left.url.cmp(&right.url))
            .then_with(|| left.id.cmp(&right.id))
            .then_with(|| left.title.cmp(&right.title))
    });
    items
}

fn prefer_item(candidate: &FeedItem, current: &FeedItem) -> bool {
    let candidate_source = candidate
        .source_ids
        .iter()
        .next()
        .map(String::as_str)
        .unwrap_or_default();
    let current_source = current
        .source_ids
        .iter()
        .next()
        .map(String::as_str)
        .unwrap_or_default();
    compare_published_at(&candidate.published_at, &current.published_at)
        .then_with(|| candidate_source.cmp(current_source))
        .then_with(|| candidate.id.cmp(&current.id))
        .then_with(|| candidate.title.cmp(&current.title))
        .then_with(|| candidate.url.cmp(&current.url))
        == Ordering::Less
}

fn canonical_url(raw: &str) -> Option<String> {
    let value = raw.trim();
    if value.is_empty()
        || value.encode_utf16().count() > MAX_URL_LENGTH
        || value
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return None;
    }
    let (scheme, remainder) = value.split_once("://")?;
    let scheme = if scheme.eq_ignore_ascii_case("http") {
        "http"
    } else if scheme.eq_ignore_ascii_case("https") {
        "https"
    } else {
        return None;
    };
    if remainder.is_empty() || remainder.contains('\\') {
        return None;
    }
    let authority_end = remainder.find(['/', '?', '#']).unwrap_or(remainder.len());
    let authority = &remainder[..authority_end];
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let (raw_host, port) = parse_authority(authority)?;
    let mut host = raw_host.to_ascii_lowercase();
    while let Some(stripped) = host
        .strip_prefix("www.")
        .or_else(|| host.strip_prefix("m."))
    {
        host = stripped.to_owned();
    }
    if host.is_empty() {
        return None;
    }
    let port = match port {
        Some(port) if (scheme == "http" && port == 80) || (scheme == "https" && port == 443) => {
            None
        }
        other => other,
    };
    let remainder = &remainder[authority_end..];
    let remainder = remainder
        .split_once('#')
        .map_or(remainder, |(prefix, _)| prefix);
    let (raw_path, raw_query) = remainder.split_once('?').unwrap_or((remainder, ""));
    let mut path = if raw_path.is_empty() { "/" } else { raw_path };
    while path.len() > 1 && path.ends_with('/') {
        path = &path[..path.len() - 1];
    }
    let query = canonical_query(raw_query);
    let path_query = if query.is_empty() {
        path.to_owned()
    } else {
        format!("{path}?{query}")
    };
    Some(match port {
        Some(port) => format!("{scheme}://{host}:{port}{path_query}"),
        None => format!("{scheme}://{host}{path_query}"),
    })
}

fn canonical_query(raw_query: &str) -> String {
    raw_query
        .split('&')
        .filter(|part| {
            let key = part.split_once('=').map_or(*part, |(key, _)| key);
            !is_tracking_query_key(key)
        })
        .collect::<Vec<_>>()
        .join("&")
}

fn is_tracking_query_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    key.starts_with("utm_")
        || matches!(
            key.as_str(),
            "spm" | "from" | "ref" | "source" | "share" | "fbclid" | "gclid" | "igshid" | "yclid"
        )
}

/// Compare timestamps for newest-first ordering. RFC 3339 values and numeric
/// Unix timestamps are compared by instant. Other validated strings use a
/// descending lexical order so that ordering remains deterministic.
fn compare_published_at(left: &str, right: &str) -> Ordering {
    match (parse_published_at(left), parse_published_at(right)) {
        (Some(left_timestamp), Some(right_timestamp)) => right_timestamp
            .cmp(&left_timestamp)
            .then_with(|| left.cmp(right)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => right.cmp(left),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct ParsedTimestamp {
    millis: i128,
}

fn parse_published_at(value: &str) -> Option<ParsedTimestamp> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    if let Some(epoch) = parse_integer(value) {
        let magnitude = epoch.checked_abs()?;
        let millis = if magnitude >= 100_000_000_000 {
            epoch
        } else {
            epoch.checked_mul(1_000)?
        };
        return Some(ParsedTimestamp { millis });
    }
    parse_rfc3339(value).map(|millis| ParsedTimestamp { millis })
}

fn parse_integer(value: &str) -> Option<i128> {
    let bytes = value.as_bytes();
    let start = usize::from(matches!(bytes.first(), Some(b'+') | Some(b'-')));
    if start == bytes.len() || !bytes[start..].iter().all(u8::is_ascii_digit) {
        return None;
    }
    value.parse().ok()
}

fn parse_rfc3339(value: &str) -> Option<i128> {
    let (date, clock_and_zone) = value
        .split_once('T')
        .or_else(|| value.split_once('t'))
        .or_else(|| value.split_once(' '))?;
    let [year, month, day] = parse_date(date)?;
    let (clock, offset_minutes) = parse_zone(clock_and_zone)?;
    let [hour, minute, second, millis] = parse_clock(clock)?;
    let days = days_from_civil(year, month, day)?;
    let local_millis = days
        .checked_mul(86_400_000)?
        .checked_add(i128::from(hour) * 3_600_000)?
        .checked_add(i128::from(minute) * 60_000)?
        .checked_add(i128::from(second) * 1_000)?
        .checked_add(i128::from(millis))?;
    local_millis.checked_sub(i128::from(offset_minutes) * 60_000)
}

fn parse_date(value: &str) -> Option<[i128; 3]> {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year = parse_digits(&bytes[..4])?;
    let month = parse_digits(&bytes[5..7])?;
    let day = parse_digits(&bytes[8..])?;
    (month != 0 && month <= 12 && day != 0 && day <= days_in_month(year, month))
        .then_some([year, month, day])
}

fn parse_zone(value: &str) -> Option<(&str, i32)> {
    if let Some(clock) = value.strip_suffix(['Z', 'z']) {
        return Some((clock, 0));
    }
    let sign_index = value.rfind(['+', '-'])?;
    let (clock, zone) = value.split_at(sign_index);
    let sign = if zone.starts_with('+') { 1 } else { -1 };
    let zone = &zone[1..];
    if zone.len() != 5 || zone.as_bytes()[2] != b':' {
        return None;
    }
    let hours = parse_digits(&zone.as_bytes()[..2])?;
    let minutes = parse_digits(&zone.as_bytes()[3..])?;
    (hours <= 23 && minutes <= 59).then_some((clock, sign * (hours * 60 + minutes) as i32))
}

fn parse_clock(value: &str) -> Option<[u32; 4]> {
    let (hour, minute_and_second) = value.split_once(':')?;
    let (minute, second_and_fraction) = minute_and_second.split_once(':')?;
    let (second, fraction) = second_and_fraction
        .split_once('.')
        .map_or((second_and_fraction, ""), |(second, fraction)| {
            (second, fraction)
        });
    let hour = u32::try_from(parse_digits(hour.as_bytes())?).ok()?;
    let minute = u32::try_from(parse_digits(minute.as_bytes())?).ok()?;
    let second = u32::try_from(parse_digits(second.as_bytes())?).ok()?;
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    if !fraction.is_empty() && !fraction.as_bytes().iter().all(u8::is_ascii_digit) {
        return None;
    }
    let millis = match fraction.as_bytes() {
        [] => 0,
        [hundredths] => hundredths - b'0',
        [tenths, hundredths] => (tenths - b'0') * 10 + hundredths - b'0',
        [seconds, tenths, hundredths, ..] => {
            (seconds - b'0') * 100 + (tenths - b'0') * 10 + hundredths - b'0'
        }
    };
    Some([hour, minute, second, u32::from(millis)])
}

fn parse_digits(value: &[u8]) -> Option<i128> {
    if value.is_empty() || !value.iter().all(u8::is_ascii_digit) {
        return None;
    }
    value.iter().try_fold(0_i128, |value, digit| {
        value.checked_mul(10)?.checked_add(i128::from(digit - b'0'))
    })
}

fn days_in_month(year: i128, month: i128) -> i128 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn days_from_civil(year: i128, month: i128, day: i128) -> Option<i128> {
    let adjusted_year = year - i128::from(month <= 2);
    let era = if adjusted_year >= 0 {
        adjusted_year / 400
    } else {
        (adjusted_year - 399) / 400
    };
    let year_of_era = adjusted_year - era * 400;
    let month_prime = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era.checked_mul(146_097)?
        .checked_add(day_of_era)?
        .checked_sub(719_468)
}

fn parse_authority(authority: &str) -> Option<(&str, Option<u16>)> {
    if authority.starts_with('[') {
        let close = authority.find(']')?;
        let host = &authority[..=close];
        let suffix = &authority[close + 1..];
        let port = if suffix.is_empty() {
            None
        } else {
            Some(suffix.strip_prefix(':')?.parse().ok()?)
        };
        return Some((host, port));
    }
    if authority.matches(':').count() > 1 {
        return None;
    }
    let (host, port) = if let Some((host, port)) = authority.rsplit_once(':') {
        (host, Some(port.parse().ok()?))
    } else {
        (authority, None)
    };
    (!host.is_empty()).then_some((host, port))
}
