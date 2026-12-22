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
}
