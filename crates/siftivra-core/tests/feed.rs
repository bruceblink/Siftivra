use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, Scope, SourceResult};

const MAX_ID_LENGTH: usize = 160;
const MAX_TITLE_LENGTH: usize = 500;
const MAX_PUBLISHED_AT_LENGTH: usize = 128;
const MAX_SOURCE_ITEMS: usize = 30;
const MAX_BATCH_ITEMS: usize = 100;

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

#[test]
fn feed_item_fields_are_bounded_at_reducer_entry() {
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
    let long_id = "x".repeat(MAX_ID_LENGTH + 1);
    let long_title = "x".repeat(MAX_TITLE_LENGTH + 1);
    let long_published_at = "x".repeat(MAX_PUBLISHED_AT_LENGTH + 1);
    let invalid_items = vec![
        FeedItem::new(
            "",
            "Title",
            "https://example.test/item",
            "2026-12-20T02:00:00Z",
            "rss",
        ),
        FeedItem::new(
            long_id,
            "Title",
            "https://example.test/item",
            "2026-12-20T02:00:00Z",
            "rss",
        ),
        FeedItem::new(
            "id",
            "  ",
            "https://example.test/item",
            "2026-12-20T02:00:00Z",
            "rss",
        ),
        FeedItem::new(
            "id",
            long_title,
            "https://example.test/item",
            "2026-12-20T02:00:00Z",
            "rss",
        ),
        FeedItem::with_sources(
            "id",
            "Title",
            "https://example.test/item",
            "2026-12-20T02:00:00Z",
            std::iter::empty::<&str>(),
        ),
        FeedItem::with_sources(
            "id",
            "Title",
            "https://example.test/item",
            "2026-12-20T02:00:00Z",
            ["bad source"],
        ),
        FeedItem::new("id", "Title", "https://example.test/item", "", "rss"),
        FeedItem::new(
            "id",
            "Title",
            "https://example.test/item",
            long_published_at,
            "rss",
        ),
    ];

    for invalid in invalid_items {
        assert_eq!(
            reducer.apply(scope.clone(), SourceResult::complete(vec![invalid])),
            ApplyOutcome::Rejected
        );
        assert_eq!(reducer.snapshot(&scope).unwrap(), &before);
    }
}

#[test]
fn feed_item_lengths_use_utf16_units_for_latestnews_bounds() {
    let valid_url_prefix = "https://example.test/";
    let valid_url = format!(
        "{valid_url_prefix}{}",
        "😀".repeat((4096 - valid_url_prefix.encode_utf16().count()) / 2)
    );
    let valid = FeedItem::new(
        "😀".repeat(80),
        "😀".repeat(250),
        valid_url,
        "😀".repeat(64),
        "rss",
    );
    let mut reducer = Reducer::default();
    assert_eq!(
        reducer.apply(Scope::new("scope"), SourceResult::complete(vec![valid])),
        ApplyOutcome::Applied
    );

    let invalid_items = [
        FeedItem::new(
            "😀".repeat(81),
            "Title",
            "https://example.test/item",
            "2026-12-20T02:00:00Z",
            "rss",
        ),
        FeedItem::new(
            "id",
            "😀".repeat(251),
            "https://example.test/item",
            "2026-12-20T02:00:00Z",
            "rss",
        ),
        FeedItem::new(
            "id",
            "Title",
            "https://example.test/item",
            "😀".repeat(65),
            "rss",
        ),
        FeedItem::new(
            "id",
            "Title",
            format!(
                "{valid_url_prefix}{}😀",
                "😀".repeat((4096 - valid_url_prefix.encode_utf16().count()) / 2)
            ),
            "2026-12-20T02:00:00Z",
            "rss",
        ),
    ];
    for invalid in invalid_items {
        let mut reducer = Reducer::default();
        assert_eq!(
            reducer.apply(Scope::new("scope"), SourceResult::complete(vec![invalid])),
            ApplyOutcome::Rejected
        );
    }
}

#[test]
fn canonical_url_removes_tracking_prefixes_fragment_and_non_root_slash() {
    let mut reducer = Reducer::default();
    reducer.apply(
        Scope::new("scope"),
        SourceResult::complete(vec![item(
            "id",
            "Title",
            "HTTPS://WWW.Example.test/story/?utm_source=rss&spm=foo&from=feed&ref=home&source=app&share=1&fbclid=fb&gclid=gl&igshid=ig&yclid=yc&lang=en#comments",
            "2026-12-20T01:00:00Z",
            "rss",
        )]),
    );
    let snapshot = reducer.snapshot(Scope::new("scope")).unwrap();
    assert_eq!(
        snapshot.items()[0].url,
        "https://example.test/story?lang=en"
    );

    let mut reducer = Reducer::default();
    reducer.apply(
        Scope::new("scope"),
        SourceResult::complete(vec![item(
            "id",
            "Title",
            "https://m.example.test/?gclid=tracking#top",
            "2026-12-20T01:00:00Z",
            "rss",
        )]),
    );
    let snapshot = reducer.snapshot(Scope::new("scope")).unwrap();
    assert_eq!(snapshot.items()[0].url, "https://example.test/");
}

#[test]
fn equivalent_host_and_query_urls_merge_into_one_stable_key() {
    let mut reducer = Reducer::default();
    let outcome = reducer.apply(
        Scope::new("scope"),
        SourceResult::complete(vec![
            item(
                "first",
                "A",
                "https://www.example.test/story/?utm_medium=rss&lang=en#top",
                "2026-12-20T01:00:00Z",
                "rss",
            ),
            item(
                "second",
                "A",
                "https://m.example.test/story?lang=en&fbclid=tracking",
                "2026-12-20T01:00:00Z",
                "hackernews",
            ),
        ]),
    );

    assert_eq!(outcome, ApplyOutcome::Applied);
    let snapshot = reducer.snapshot(Scope::new("scope")).unwrap();
    assert_eq!(snapshot.items().len(), 1);
    assert_eq!(
        snapshot.items()[0].url,
        "https://example.test/story?lang=en"
    );
    assert_eq!(
        snapshot.items()[0].source_ids.iter().collect::<Vec<_>>(),
        vec![&"hackernews".to_owned(), &"rss".to_owned()]
    );
}

#[test]
fn parsed_timestamps_sort_by_instant_and_unknown_values_use_lexical_order() {
    let mut reducer = Reducer::default();
    reducer.apply(
        Scope::new("scope"),
        SourceResult::complete(vec![
            item(
                "offset-newer",
                "Offset newer",
                "https://example.test/offset-newer",
                "2026-12-20T01:00:00-05:00",
                "rss",
            ),
            item(
                "utc-older",
                "UTC older",
                "https://example.test/utc-older",
                "2026-12-20T05:30:00Z",
                "rss",
            ),
            item(
                "unknown-b",
                "Unknown B",
                "https://example.test/unknown-b",
                "not-a-date-b",
                "rss",
            ),
            item(
                "unknown-a",
                "Unknown A",
                "https://example.test/unknown-a",
                "not-a-date-a",
                "rss",
            ),
        ]),
    );

    let ids: Vec<_> = reducer
        .snapshot(Scope::new("scope"))
        .unwrap()
        .items()
        .iter()
        .map(|item| item.id.as_str())
        .collect();
    assert_eq!(ids, ["offset-newer", "utc-older", "unknown-b", "unknown-a"]);
}

#[test]
fn source_result_over_limit_is_rejected_and_retains_old_snapshot() {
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
    let items = (0..=MAX_SOURCE_ITEMS)
        .map(|index| {
            item(
                &format!("item-{index}"),
                "Item",
                &format!("https://example.test/item-{index}"),
                "2026-12-20T02:00:00Z",
                "rss",
            )
        })
        .collect::<Vec<_>>();

    assert_eq!(
        reducer.apply(scope.clone(), SourceResult::complete(items)),
        ApplyOutcome::Rejected
    );
    assert_eq!(reducer.snapshot(&scope).unwrap(), &before);
}

#[test]
fn batch_over_limit_is_rejected_and_retains_old_snapshot() {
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
    let first = (0..MAX_SOURCE_ITEMS)
        .map(|index| {
            item(
                &format!("first-{index}"),
                "First",
                &format!("https://example.test/first-{index}"),
                "2026-12-20T02:00:00Z",
                "rss",
            )
        })
        .collect::<Vec<_>>();
    let second = (0..(MAX_BATCH_ITEMS - MAX_SOURCE_ITEMS + 1))
        .map(|index| {
            item(
                &format!("second-{index}"),
                "Second",
                &format!("https://example.test/second-{index}"),
                "2026-12-20T03:00:00Z",
                "rss",
            )
        })
        .collect::<Vec<_>>();

    assert_eq!(
        reducer.apply_batch(
            scope.clone(),
            [
                SourceResult::complete(first),
                SourceResult::complete(second)
            ]
        ),
        ApplyOutcome::Rejected
    );
    assert_eq!(reducer.snapshot(&scope).unwrap(), &before);
}
