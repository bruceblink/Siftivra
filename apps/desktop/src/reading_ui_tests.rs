use super::{article_row_label, reading_status_label, source_names};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

fn article(id: &str) -> FeedItem {
    FeedItem::new(
        id,
        "Designing resilient systems",
        "https://example.test/articles/resilient",
        "2026-12-23T10:00:00Z",
        "engineering",
    )
}

#[test]
fn row_label_contains_stable_article_metadata_and_selection_state() {
    let item = article("article-42");

    assert_eq!(
        article_row_label(&item, ReadingStatus::Unread, false),
        "Article Designing resilient systems · Source: engineering · Time: 2026-12-23T10:00:00Z · Status: Unread"
    );
    assert_eq!(
        article_row_label(&item, ReadingStatus::Saved, true),
        "Selected article Designing resilient systems · Source: engineering · Time: 2026-12-23T10:00:00Z · Status: Saved"
    );
}

#[test]
fn row_source_and_status_labels_are_deterministic_for_multiple_sources() {
    let mut item = article("article-43");
    item.source_ids.insert("rust-blog".to_owned());

    assert_eq!(source_names(&item), "engineering, rust-blog");
    assert_eq!(reading_status_label(ReadingStatus::Hidden), "Hidden");
}
