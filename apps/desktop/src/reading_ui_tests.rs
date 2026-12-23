use super::{article_row_label, reading_status_label, row_subtitle, source_names};
use crate::feed::safe_external_url;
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

#[test]
fn mixed_language_and_emoji_are_preserved_in_the_article_label() {
    let item = FeedItem::with_sources(
        "article-unicode",
        "系统设计：Rust の未来 🚀 — resilient systems",
        "https://example.test/articles/unicode",
        "2026-12-23T10:00:00+08:00",
        ["研究", "engineering"],
    );

    let label = article_row_label(&item, ReadingStatus::Read, true);

    for fragment in [
        "Selected article",
        "系统设计：Rust の未来 🚀 — resilient systems",
        "engineering",
        "研究",
        "2026-12-23T10:00:00+08:00",
        "Status: Read",
    ] {
        assert!(
            label.contains(fragment),
            "missing {fragment:?} in {label:?}"
        );
    }
}

#[test]
fn long_title_source_and_url_remain_complete_at_the_ui_boundary() {
    let title = format!("{} 长标题 🚀", "A".repeat(180));
    let source = format!("source-{}-研究", "x".repeat(80));
    let url = format!("https://example.test/articles/{}", "segment/".repeat(100));
    let item = FeedItem::new(
        "article-long-text",
        title.as_str(),
        url.as_str(),
        "2026-12-23T10:00:00Z",
        source.as_str(),
    );

    let label = article_row_label(&item, ReadingStatus::Hidden, false);

    assert!(label.contains(title.as_str()));
    assert!(label.contains(source.as_str()));
    assert!(label.ends_with("Status: Hidden"));
    assert!(!label.contains('…'));
    assert_eq!(safe_external_url(url.as_str()), Some(url.as_str()));
}

#[test]
fn row_subtitle_follows_source_family_for_reference_hierarchy() {
    let mut item = article("article-subtitle");
    assert_eq!(row_subtitle(&item), "Engineering and reliability");
    item.source_ids.clear();
    item.source_ids.insert("hackernews".to_owned());
    assert_eq!(row_subtitle(&item), "Distributed systems");
    item.source_ids.clear();
    item.source_ids.insert("rust-blog".to_owned());
    assert_eq!(row_subtitle(&item), "Language and tooling");
}
