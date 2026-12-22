//! Local crawler-to-UI fixture integration.
//!
//! The desktop default scene uses these bounded synthetic responses to exercise
//! the same parser, contract projection, contract validation and core reducer
//! boundaries that a reviewed source will use later. No socket, credential or
//! LatestNews data directory is involved.

use siftivra_contract::SourceResponse;
use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, Scope, SourceResult};
use siftivra_crawler::{
    CrawlBatch, CrawlLimits, parse_feed, parse_hackernews, project_source_responses,
};

use crate::feed::source_items_to_feed;

const OBSERVED_AT_MILLIS: u64 = 1_797_735_600_000;

const RSS_FIXTURE: &[u8] = br#"
<rss version="2.0">
  <channel>
    <title>Rust Blog fixture</title>
    <item>
      <guid>fixture-filter-composition</guid>
      <title>Traits make filters composable</title>
      <link>https://example.test/articles/filter-composition</link>
      <pubDate>2026-12-20T02:20:00Z</pubDate>
    </item>
    <item>
      <guid>fixture-gui-reading</guid>
      <title>A small GUI for offline reading</title>
      <link>https://example.test/articles/gui-reading</link>
      <pubDate>2026-12-20T02:10:00Z</pubDate>
    </item>
  </channel>
</rss>
"#;

const HACKERNEWS_FIXTURE: &[u8] = br#"
[
  {
    "id": 1,
    "type": "story",
    "title": "How Rust makes offline apps reliable",
    "url": "https://example.test/articles/rust-offline",
    "time": 1797734700
  },
  {
    "id": 2,
    "type": "story",
    "title": "Cargo lockfiles keep fixture tests deterministic",
    "url": "https://example.test/articles/cargo-lock",
    "time": 1797733800
  }
]
"#;

/// Loads the default desktop feed through the crawler and contract boundaries.
pub(crate) fn load_crawler_fixture_items() -> Result<Vec<FeedItem>, String> {
    load_crawler_items_from_inputs(RSS_FIXTURE, HACKERNEWS_FIXTURE)
}

fn load_crawler_items_from_inputs(rss: &[u8], hackernews: &[u8]) -> Result<Vec<FeedItem>, String> {
    let batches = parse_batches(rss, hackernews)?;
    project_batches(&batches)
}

fn parse_batches(rss: &[u8], hackernews: &[u8]) -> Result<Vec<CrawlBatch>, String> {
    let limits = CrawlLimits::default();
    let rss = parse_feed("rust-blog", rss, limits)
        .map_err(|error| format!("RSS crawler parse failed: {error}"))?;
    let hackernews = parse_hackernews("hackernews", hackernews, limits)
        .map_err(|error| format!("Hacker News crawler parse failed: {error}"))?;
    Ok(vec![rss, hackernews])
}

fn project_batches(batches: &[CrawlBatch]) -> Result<Vec<FeedItem>, String> {
    let sources = project_source_responses(batches, OBSERVED_AT_MILLIS)
        .map_err(|error| format!("crawler contract projection failed: {error}"))?;
    validate_sources(&sources)?;

    let items = sources
        .into_iter()
        .flat_map(source_items_to_feed)
        .collect::<Vec<_>>();
    let scope = Scope::from("offline-crawler-fixture");
    let mut reducer = Reducer::default();
    if reducer.apply(scope.clone(), SourceResult::complete(items)) != ApplyOutcome::Applied {
        return Err("crawler fixture feed reducer rejected the projected sources".to_owned());
    }
    reducer
        .snapshot(scope)
        .map(|snapshot| snapshot.items().to_vec())
        .ok_or_else(|| "crawler fixture feed reducer produced no snapshot".to_owned())
}

fn validate_sources(sources: &[SourceResponse]) -> Result<(), String> {
    for source in sources {
        source
            .validate()
            .map_err(|error| format!("crawler source contract validation failed: {error:?}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use siftivra_core::feed::FeedItem;
    use siftivra_crawler::{CrawlHealth, CrawlStatus};

    use super::*;
    use crate::feed::{FeedStatus, apply_fixture_result};

    fn previous_item() -> FeedItem {
        FeedItem::new(
            "previous",
            "Previous feed item",
            "https://example.test/previous",
            "2026-12-20T00:00:00Z",
            "fixture",
        )
    }

    #[test]
    fn crawler_fixture_projects_four_rows_into_the_feed() {
        let items = load_crawler_fixture_items().expect("crawler fixture should load");

        assert_eq!(items.len(), 4);
        assert_eq!(items[0].id, "1");
        assert!(items[0].source_ids.contains("hackernews"));
        assert!(items.iter().any(|item| {
            item.id == "fixture-filter-composition" && item.source_ids.contains("rust-blog")
        }));
    }

    #[test]
    fn legacy_latestnews_fixture_remains_a_valid_test_constant() {
        serde_json::from_slice::<serde_json::Value>(crate::feed::FIXTURE_BATCH_JSON)
            .expect("legacy fixture JSON should remain available for remote tests");
    }

    #[test]
    fn empty_or_undated_rows_do_not_receive_observation_time() {
        let input = br#"<rss><channel><item><guid>undated</guid><title>Undated</title><link>https://example.test/undated</link></item></channel></rss>"#;
        let batch = parse_feed("rust-blog", input, CrawlLimits::default())
            .expect("undated RSS row should parse");
        assert_eq!(batch.status, CrawlStatus::Complete);
        assert_eq!(batch.health, CrawlHealth::Healthy);
        assert_eq!(batch.items[0].item.pub_date, None);

        let sources = project_source_responses(
            &[
                batch,
                parse_hackernews("hackernews", b"null", CrawlLimits::default())
                    .expect("null Hacker News response is empty"),
            ],
            OBSERVED_AT_MILLIS,
        )
        .expect("undated source should project");
        sources[0]
            .validate()
            .expect("undated projected source should validate");
        assert_eq!(sources[0].items[0].pub_date, None);
    }

    #[test]
    fn malformed_rss_and_json_keep_the_previous_feed() {
        for (rss, hackernews, expected) in [
            (
                b"<rss><channel>".as_slice(),
                HACKERNEWS_FIXTURE,
                "RSS crawler parse failed",
            ),
            (
                RSS_FIXTURE,
                b"{bad json}".as_slice(),
                "Hacker News crawler parse failed",
            ),
        ] {
            let error = load_crawler_items_from_inputs(rss, hackernews)
                .expect_err("malformed crawler fixture must fail");
            assert!(error.contains(expected));
            let previous = vec![previous_item()];
            let (items, status) = apply_fixture_result(&previous, Err(error.clone()));
            assert_eq!(items, previous);
            assert_eq!(status, FeedStatus::Error(error));
        }
    }

    #[test]
    fn contract_rejection_does_not_enter_the_feed() {
        let mut batch = parse_feed("rust-blog", RSS_FIXTURE, CrawlLimits::default())
            .expect("RSS fixture should parse");
        batch.items[0].item.url = "javascript:alert(1)".to_owned();
        let error = project_batches(&[
            batch,
            parse_hackernews("hackernews", HACKERNEWS_FIXTURE, CrawlLimits::default())
                .expect("Hacker News fixture should parse"),
        ])
        .expect_err("unsafe URL must fail contract validation");
        assert!(error.contains("crawler source contract validation failed"));
    }
}
