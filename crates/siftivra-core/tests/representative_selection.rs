use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, Scope, SourceResult};

fn item(id: &str, source_id: &str) -> FeedItem {
    FeedItem::new(
        id,
        "Same headline",
        "https://example.test/story",
        "2026-12-20T01:00:00Z",
        source_id,
    )
}

fn reduce(items: Vec<FeedItem>) -> FeedItem {
    let mut reducer = Reducer::default();
    assert_eq!(
        reducer.apply(Scope::new("scope"), SourceResult::complete(items)),
        ApplyOutcome::Applied
    );
    reducer
        .snapshot(Scope::new("scope"))
        .expect("snapshot")
        .items()
        .first()
        .cloned()
        .expect("representative item")
}

#[test]
fn duplicate_url_representative_prefers_source_before_item_id() {
    let rss_first = reduce(vec![item("a", "rss"), item("z", "hackernews")]);
    let hackernews_first = reduce(vec![item("z", "hackernews"), item("a", "rss")]);

    assert_eq!(rss_first.id, "z");
    assert_eq!(hackernews_first.id, "z");
    assert_eq!(rss_first.source_ids, hackernews_first.source_ids);
    assert_eq!(
        rss_first.representative_source_id.as_deref(),
        Some("hackernews")
    );
    assert_eq!(
        hackernews_first.representative_source_id,
        rss_first.representative_source_id
    );
}

#[test]
fn cross_batch_winner_keeps_its_source_and_all_attribution() {
    let row = |id: &str, source: &str, time: &str| {
        SourceResult::complete([FeedItem::new(
            id,
            id,
            "https://example.test/story",
            time,
            source,
        )])
    };
    let old = row("old", "a-source", "2026-12-19T01:00:00Z");
    let new = row("new", "z-source", "2026-12-20T01:00:00Z");
    let tie = row("tie", "b-source", "2026-12-20T01:00:00Z");
    for batches in [
        vec![vec![old.clone(), new.clone()], vec![tie.clone()]],
        vec![vec![tie.clone()], vec![new.clone(), old.clone()]],
    ] {
        let mut reducer = Reducer::default();
        assert_eq!(
            reducer.apply_source_batches("scope", batches),
            ApplyOutcome::Applied
        );
        let items = reducer.snapshot("scope").unwrap().items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "tie");
        assert_eq!(
            items[0].representative_source_id.as_deref(),
            Some("b-source")
        );
        assert_eq!(
            items[0]
                .source_ids
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["a-source", "b-source", "z-source"]
        );
    }
}

#[test]
fn multiple_sources_without_a_representative_remain_unknown() {
    let unknown = FeedItem::with_sources(
        "history",
        "History",
        "https://example.test/story",
        "2026-12-20T01:00:00Z",
        ["a", "z"],
    );
    let single = FeedItem::with_sources(
        "single",
        "Single",
        "https://example.test/single",
        "2026-12-20T01:00:00Z",
        ["z"],
    );
    assert_eq!(unknown.representative_source_id, None);
    assert_eq!(reduce(vec![unknown]).representative_source_id, None);
    assert_eq!(single.representative_source_id.as_deref(), Some("z"));
}

#[test]
fn reducing_an_aggregated_row_compares_its_representative_not_its_first_source() {
    let older = FeedItem::new(
        "old",
        "Old",
        "https://example.test/story",
        "2026-12-19T01:00:00Z",
        "a",
    );
    let aggregated = reduce(vec![older, item("z-row", "z")]);
    assert_eq!(aggregated.representative_source_id.as_deref(), Some("z"));
    assert_eq!(aggregated.source_ids.first().map(String::as_str), Some("a"));
    let other = item("b-row", "b");
    for rows in [
        vec![aggregated.clone(), other.clone()],
        vec![other.clone(), aggregated.clone()],
    ] {
        let winner = reduce(rows);
        assert_eq!(winner.id, "b-row");
        assert_eq!(winner.representative_source_id.as_deref(), Some("b"));
        assert_eq!(
            winner
                .source_ids
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["a", "b", "z"]
        );
    }
}

#[test]
fn unknown_representative_sorts_after_known_at_equal_time() {
    let unknown = FeedItem::with_sources(
        "a-row",
        "Same headline",
        "https://example.test/story",
        "2026-12-20T01:00:00Z",
        ["a", "z"],
    );
    let known = item("b-row", "b");
    for rows in [
        vec![unknown.clone(), known.clone()],
        vec![known.clone(), unknown.clone()],
    ] {
        let winner = reduce(rows);
        assert_eq!(winner.id, "b-row");
        assert_eq!(winner.representative_source_id.as_deref(), Some("b"));
    }
}

#[test]
fn equal_instants_use_source_order_before_timestamp_spelling() {
    let a = FeedItem::new(
        "a-row",
        "A",
        "https://example.test/story",
        "2026-12-20T02:00:00+01:00",
        "a",
    );
    let z = FeedItem::new(
        "z-row",
        "Z",
        "https://example.test/story",
        "2026-12-20T01:00:00Z",
        "z",
    );
    for rows in [vec![a.clone(), z.clone()], vec![z.clone(), a.clone()]] {
        let winner = reduce(rows);
        assert_eq!(winner.id, "a-row");
        assert_eq!(winner.representative_source_id.as_deref(), Some("a"));
    }
}

#[test]
fn unknown_representatives_use_time_then_row_identity() {
    let unknown = |id: &str| {
        FeedItem::with_sources(
            id,
            id,
            "https://example.test/story",
            "2026-12-20T01:00:00Z",
            ["a", "z"],
        )
    };
    let older = FeedItem::new(
        "known",
        "Known",
        "https://example.test/story",
        "2026-12-19T01:00:00Z",
        "b",
    );
    for rows in [
        vec![unknown("z-row"), older.clone(), unknown("a-row")],
        vec![unknown("a-row"), unknown("z-row"), older],
    ] {
        let winner = reduce(rows);
        assert_eq!(winner.id, "a-row");
        assert_eq!(winner.representative_source_id, None);
    }
}
