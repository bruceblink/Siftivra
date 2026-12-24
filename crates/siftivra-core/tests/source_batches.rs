use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, SourceResult};

fn source(index: usize) -> SourceResult {
    let id = format!("source-{index:03}");
    SourceResult::complete([FeedItem::new(
        &id,
        &id,
        format!("https://example.test/{id}"),
        "2026-12-20T01:00:00Z",
        &id,
    )])
}

fn batches(count: usize) -> Vec<Vec<SourceResult>> {
    (0..count)
        .map(source)
        .collect::<Vec<_>>()
        .chunks(100)
        .map(<[_]>::to_vec)
        .collect()
}

#[test]
fn combined_source_batches_are_bounded_and_atomic() {
    let mut reducer = Reducer::default();
    assert_eq!(
        reducer.apply_source_batches("scope", batches(512)),
        ApplyOutcome::Applied
    );
    let previous = reducer.snapshot("scope").unwrap().clone();
    assert_eq!(previous.items().len(), 512);
    for invalid in [
        batches(513),
        vec![(0..101).map(source).collect()],
        vec![Vec::new(); 7],
    ] {
        assert_eq!(
            reducer.apply_source_batches("scope", invalid),
            ApplyOutcome::Rejected
        );
        assert_eq!(reducer.snapshot("scope"), Some(&previous));
    }
    let mut incomplete = batches(101);
    incomplete[1].push(SourceResult::failure());
    assert_eq!(
        reducer.apply_source_batches("scope", incomplete),
        ApplyOutcome::Retained
    );
    assert_eq!(reducer.snapshot("scope"), Some(&previous));
}

#[test]
fn combined_batches_compare_original_rows_before_merging_sources() {
    let row = |id: &str, date: &str| {
        SourceResult::complete([FeedItem::new(
            id,
            id,
            "https://example.test/story",
            date,
            id,
        )])
    };
    let first = vec![
        row("a-old", "2026-12-19T01:00:00Z"),
        row("z-new", "2026-12-20T01:00:00Z"),
    ];
    let second = vec![row("b-new", "2026-12-20T01:00:00Z")];
    for batches in [
        vec![first.clone(), second.clone()],
        vec![second.clone(), first.clone()],
    ] {
        let mut reducer = Reducer::default();
        assert_eq!(
            reducer.apply_source_batches("scope", batches),
            ApplyOutcome::Applied
        );
        let items = reducer.snapshot("scope").unwrap().items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "b-new");
        assert_eq!(
            items[0]
                .source_ids
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["a-old", "b-new", "z-new"]
        );
    }
}
