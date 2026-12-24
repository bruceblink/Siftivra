use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, SourceResult};

fn item(source: &str, index: usize) -> FeedItem {
    FeedItem::new(
        format!("{source}-{index}"),
        format!("{source} article {index}"),
        format!("https://example.test/{source}/{index}"),
        "2026-12-20T01:00:00Z",
        source,
    )
}

fn source_batch(sources: usize, items: usize) -> Vec<SourceResult> {
    (0..sources)
        .map(|index| {
            let source = format!("source-{index:03}");
            SourceResult::complete((0..items).map(|item_index| item(&source, item_index)))
        })
        .collect()
}

#[test]
fn source_batch_accepts_full_bounded_capacity_and_rejects_overflow_atomically() {
    let mut reducer = Reducer::default();
    assert_eq!(
        reducer.apply_source_batch("scope", source_batch(100, 30)),
        ApplyOutcome::Applied
    );
    let snapshot = reducer.snapshot("scope").unwrap().clone();
    assert_eq!(snapshot.items.len(), 3_000);
    for batch in [source_batch(101, 0), source_batch(1, 31)] {
        assert_eq!(
            reducer.apply_source_batch("scope", batch),
            ApplyOutcome::Rejected
        );
        assert_eq!(reducer.snapshot("scope"), Some(&snapshot));
    }
    assert_eq!(
        reducer.apply_batch("legacy", source_batch(4, 30)),
        ApplyOutcome::Rejected
    );
    assert!(reducer.snapshot("legacy").is_none());
}

#[test]
fn source_batch_merges_canonical_urls_and_is_independent_of_source_order() {
    let first = SourceResult::complete([FeedItem::new(
        "a",
        "First",
        "HTTPS://Example.test:443/story#top",
        "2026-12-20T01:00:00Z",
        "a",
    )]);
    let second = SourceResult::complete([FeedItem::new(
        "b",
        "Second",
        "https://example.test/story",
        "2026-12-20T01:00:00Z",
        "b",
    )]);
    let mut forward = Reducer::default();
    let mut reverse = Reducer::default();
    assert_eq!(
        forward.apply_source_batch("scope", [first.clone(), second.clone()]),
        ApplyOutcome::Applied
    );
    assert_eq!(
        reverse.apply_source_batch("scope", [second, first]),
        ApplyOutcome::Applied
    );
    let items = forward.snapshot("scope").unwrap().items();
    assert_eq!(items, reverse.snapshot("scope").unwrap().items());
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].id, "a");
    assert_eq!(
        items[0]
            .source_ids
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["a", "b"]
    );
}

#[test]
fn source_batch_preserves_empty_and_failure_semantics() {
    let mut reducer = Reducer::default();
    assert_eq!(
        reducer.apply_source_batch("scope", source_batch(2, 20)),
        ApplyOutcome::Applied
    );
    let previous = reducer.snapshot("scope").unwrap().clone();
    for batch in [
        vec![],
        vec![SourceResult::empty(), SourceResult::failure()],
        vec![SourceResult::partial([item("a", 1)])],
    ] {
        assert_eq!(
            reducer.apply_source_batch("scope", batch),
            ApplyOutcome::Retained
        );
        assert_eq!(reducer.snapshot("scope"), Some(&previous));
    }
    assert_eq!(
        reducer.apply_source_batch("scope", [SourceResult::empty()]),
        ApplyOutcome::Applied
    );
    assert!(reducer.snapshot("scope").unwrap().is_empty());
}

#[test]
fn representative_uses_original_source_before_attribution_is_merged() {
    let rows = [
        FeedItem::new(
            "z",
            "Z",
            "https://example.test/story",
            "2026-12-20T02:00:00Z",
            "z",
        ),
        FeedItem::new(
            "a",
            "A",
            "https://example.test/story#old",
            "2026-12-20T01:00:00Z",
            "a",
        ),
        FeedItem::new(
            "b",
            "B",
            "https://www.example.test/story",
            "2026-12-20T02:00:00Z",
            "b",
        ),
    ];
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let mut reducer = Reducer::default();
        let batch = order.map(|index| SourceResult::complete([rows[index].clone()]));
        assert_eq!(
            reducer.apply_source_batch("scope", batch),
            ApplyOutcome::Applied
        );
        let items = reducer.snapshot("scope").unwrap().items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "b");
        assert_eq!(
            items[0]
                .source_ids
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["a", "b", "z"]
        );
    }
}
