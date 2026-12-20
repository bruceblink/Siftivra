//! Deterministic reduction of validated source responses into scoped feed snapshots.

use std::collections::{BTreeMap, BTreeSet};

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
    item.url = canonical_url(&item.url)?;
    Some(item)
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
                existing.source_ids.extend(item.source_ids.iter().cloned());
                if prefer_item(&item, existing) {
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
        right
            .published_at
            .cmp(&left.published_at)
            .then_with(|| left.url.cmp(&right.url))
            .then_with(|| left.id.cmp(&right.id))
            .then_with(|| left.title.cmp(&right.title))
    });
    items
}

fn prefer_item(candidate: &FeedItem, current: &FeedItem) -> bool {
    candidate.published_at > current.published_at
        || (candidate.published_at == current.published_at
            && (candidate.id.as_str(), candidate.title.as_str())
                < (current.id.as_str(), current.title.as_str()))
}

fn canonical_url(raw: &str) -> Option<String> {
    let value = raw.trim();
    if value.is_empty()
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
    let (host, port) = parse_authority(authority)?;
    let host = host.to_ascii_lowercase();
    let port = match port {
        Some(port) if (scheme == "http" && port == 80) || (scheme == "https" && port == 443) => {
            None
        }
        other => other,
    };
    let remainder = &remainder[authority_end..];
    let path_query = remainder
        .split_once('#')
        .map_or(remainder, |(prefix, _)| prefix);
    let normalized_path_query = path_query
        .starts_with('?')
        .then(|| format!("/{path_query}"));
    let path_query = match normalized_path_query.as_deref() {
        Some(path_query) => path_query,
        None if path_query.is_empty() => "/",
        None => path_query,
    };
    Some(match port {
        Some(port) => format!("{scheme}://{host}:{port}{path_query}"),
        None => format!("{scheme}://{host}{path_query}"),
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, title: &str, url: &str, published_at: &str, source_id: &str) -> FeedItem {
        FeedItem::new(id, title, url, published_at, source_id)
    }

    #[test]
    fn scopes_are_isolated() {
        let mut reducer = Reducer::default();
        reducer.apply(
            Scope::new("node-a"),
            SourceResult::complete(vec![item(
                "a-1",
                "A",
                "https://example.test/a",
                "2026-12-20T01:00:00Z",
                "source-a",
            )]),
        );
        reducer.apply(
            Scope::new("node-b"),
            SourceResult::complete(vec![item(
                "b-1",
                "B",
                "https://example.test/b",
                "2026-12-20T02:00:00Z",
                "source-b",
            )]),
        );

        assert_eq!(
            reducer.snapshot(Scope::new("node-a")).unwrap().items()[0].id,
            "a-1"
        );
        assert_eq!(
            reducer.snapshot(Scope::new("node-b")).unwrap().items()[0].id,
            "b-1"
        );
    }

    #[test]
    fn normalized_duplicate_urls_merge_source_ids() {
        let mut reducer = Reducer::default();
        let outcome = reducer.apply(
            Scope::new("scope"),
            SourceResult::complete(vec![
                item(
                    "first",
                    "A",
                    "HTTPS://Example.test:443/story#top",
                    "2026-12-20T01:00:00Z",
                    "rss",
                ),
                item(
                    "second",
                    "A",
                    "https://example.test/story",
                    "2026-12-20T01:00:00Z",
                    "hackernews",
                ),
            ]),
        );

        assert_eq!(outcome, ApplyOutcome::Applied);
        let snapshot = reducer.snapshot(Scope::new("scope")).unwrap();
        assert_eq!(snapshot.items().len(), 1);
        assert_eq!(snapshot.items()[0].url, "https://example.test/story");
        assert_eq!(
            snapshot.items()[0].source_ids.iter().collect::<Vec<_>>(),
            vec![&"hackernews".to_owned(), &"rss".to_owned()]
        );
    }

    #[test]
    fn sorting_is_stable_for_different_input_orders() {
        let first_order = vec![
            item(
                "older",
                "Older",
                "https://example.test/older",
                "2026-12-19T23:00:00Z",
                "rss",
            ),
            item(
                "newer-b",
                "Newer B",
                "https://example.test/b",
                "2026-12-20T01:00:00Z",
                "rss",
            ),
            item(
                "newer-a",
                "Newer A",
                "https://example.test/a",
                "2026-12-20T01:00:00Z",
                "rss",
            ),
        ];
        let mut second_order = first_order.clone();
        second_order.reverse();

        let mut first = Reducer::default();
        first.apply(Scope::new("scope"), SourceResult::complete(first_order));
        let mut second = Reducer::default();
        second.apply(Scope::new("scope"), SourceResult::complete(second_order));

        assert_eq!(
            first.snapshot(Scope::new("scope")).unwrap().items(),
            second.snapshot(Scope::new("scope")).unwrap().items()
        );
        assert_eq!(
            first
                .snapshot(Scope::new("scope"))
                .unwrap()
                .items()
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            vec!["newer-a", "newer-b", "older"]
        );
    }

    #[test]
    fn legal_empty_result_replaces_existing_snapshot() {
        let mut reducer = Reducer::default();
        let scope = Scope::new("scope");
        reducer.apply(
            scope.clone(),
            SourceResult::complete(vec![item(
                "item",
                "Item",
                "https://example.test/item",
                "2026-12-20T01:00:00Z",
                "rss",
            )]),
        );

        assert_eq!(
            reducer.apply(scope.clone(), SourceResult::empty()),
            ApplyOutcome::Applied
        );
        let snapshot = reducer.snapshot(&scope).unwrap();
        assert!(snapshot.is_empty());
    }

    #[test]
    fn partial_and_failure_retain_old_snapshot() {
        let mut reducer = Reducer::default();
        let scope = Scope::new("scope");
        reducer.apply(
            scope.clone(),
            SourceResult::complete(vec![item(
                "old",
                "Old",
                "https://example.test/old",
                "2026-12-20T01:00:00Z",
                "rss",
            )]),
        );
        let before = reducer.snapshot(&scope).unwrap().clone();

        assert_eq!(
            reducer.apply(
                scope.clone(),
                SourceResult::partial(vec![item(
                    "new",
                    "New",
                    "https://example.test/new",
                    "2026-12-20T02:00:00Z",
                    "rss",
                )]),
            ),
            ApplyOutcome::Retained
        );
        assert_eq!(reducer.snapshot(&scope).unwrap(), &before);

        assert_eq!(
            reducer.apply(scope.clone(), SourceResult::failure()),
            ApplyOutcome::Retained
        );
        assert_eq!(reducer.snapshot(&scope).unwrap(), &before);
    }

    #[test]
    fn invalid_urls_never_enter_snapshot() {
        let mut reducer = Reducer::default();
        let scope = Scope::new("scope");
        reducer.apply(
            scope.clone(),
            SourceResult::complete(vec![
                item(
                    "valid",
                    "Valid",
                    "https://example.test/valid",
                    "2026-12-20T01:00:00Z",
                    "rss",
                ),
                item(
                    "script",
                    "Script",
                    "javascript:alert(1)",
                    "2026-12-20T02:00:00Z",
                    "rss",
                ),
                item(
                    "relative",
                    "Relative",
                    "/relative",
                    "2026-12-20T03:00:00Z",
                    "rss",
                ),
            ]),
        );

        let snapshot = reducer.snapshot(&scope).unwrap();
        assert_eq!(snapshot.items().len(), 1);
        assert_eq!(snapshot.items()[0].id, "valid");
    }

    #[test]
    fn all_invalid_rows_do_not_erase_old_snapshot() {
        let mut reducer = Reducer::default();
        let scope = Scope::new("scope");
        reducer.apply(
            scope.clone(),
            SourceResult::complete(vec![item(
                "old",
                "Old",
                "https://example.test/old",
                "2026-12-20T01:00:00Z",
                "rss",
            )]),
        );
        let before = reducer.snapshot(&scope).unwrap().clone();

        assert_eq!(
            reducer.apply(
                scope.clone(),
                SourceResult::complete(vec![item(
                    "bad",
                    "Bad",
                    "not a URL",
                    "2026-12-20T02:00:00Z",
                    "rss",
                )]),
            ),
            ApplyOutcome::Rejected
        );
        assert_eq!(reducer.snapshot(&scope).unwrap(), &before);
    }
}
