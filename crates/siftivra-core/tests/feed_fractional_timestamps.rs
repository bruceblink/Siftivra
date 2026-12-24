use siftivra_core::feed::{FeedItem, Reducer, Scope, SourceResult};

#[test]
fn fractional_seconds_sort_by_millisecond_instant() {
    let timestamps = [
        ("whole", "1970-01-01T00:00:00Z"),
        ("one", "1970-01-01T00:00:00.1Z"),
        ("two", "1970-01-01T00:00:00.12Z"),
        ("three", "1970-01-01T00:00:00.999Z"),
        ("hundredth", "1970-01-01T00:00:00.09Z"),
        ("millisecond", "1970-01-01T00:00:00.001Z"),
        ("before-two", "1970-01-01T00:00:00.119Z"),
        ("after-three", "1970-01-01T00:00:01Z"),
    ];
    let items: Vec<_> = timestamps
        .into_iter()
        .map(|(id, time)| FeedItem::new(id, id, format!("https://example.test/{id}"), time, "rss"))
        .collect();
    let mut reducer = Reducer::default();
    reducer.apply(Scope::new("scope"), SourceResult::complete(items));
    let ids: Vec<_> = reducer
        .snapshot(Scope::new("scope"))
        .unwrap()
        .items()
        .iter()
        .map(|item| item.id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "after-three",
            "three",
            "two",
            "before-two",
            "one",
            "hundredth",
            "millisecond",
            "whole"
        ]
    );
}

#[test]
fn malformed_fractions_sort_after_valid_timestamps() {
    let timestamps = [
        ("valid", "1969-12-31T23:59:59.123456Z"),
        ("empty", "1969-12-31T23:59:59.Z"),
        ("invalid", "1969-12-31T23:59:59.12xZ"),
    ];
    let items: Vec<_> = timestamps
        .into_iter()
        .map(|(id, time)| FeedItem::new(id, id, format!("https://example.test/{id}"), time, "rss"))
        .collect();
    let mut reducer = Reducer::default();
    reducer.apply(Scope::new("scope"), SourceResult::complete(items));
    let snapshot = reducer.snapshot(Scope::new("scope")).unwrap();
    assert_eq!(snapshot.items()[0].id, "valid");
}
