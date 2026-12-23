//! Offline all-source crawler integration for the desktop UI.
//!
//! This scene exercises every first-party parser with bounded synthetic input.
//! It is separate from the product `refreshed` scene so the approved UI-015
//! fixture and its visual baseline stay stable while crawler coverage expands.

use std::collections::BTreeSet;

use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, Scope, SourceResult};
use siftivra_crawler::{
    CrawlBatch, CrawlLimits, CrawlerOutcome, HackerNewsRequestPlan, HACKERNEWS_SOURCE_ID,
    RustBlogFeed, parse_github_commit_api, parse_github_release_api, parse_hackernews_item_responses,
    parse_hackernews_story_ids, parse_rust_blog,
};

use crate::crawler_outcome::outcome_to_feed_result;
use crate::feed::{ALL_SOURCES, FeedStatus, source_options_for_items};
use crate::remote_feed_result::RemoteFeedResult;
use crate::state::{State, Workspace};

const OBSERVED_AT_MILLIS: u64 = 1_797_735_600_000;

const HACKERNEWS_TOPSTORIES: &[u8] = br#"[301,302]"#;
const HACKERNEWS_ITEM_301: &[u8] = br#"{
  "id": 301,
  "type": "story",
  "title": "A bounded Hacker News crawler",
  "url": "https://example.test/articles/hackernews-bounded",
  "time": 1797735000
}"#;
const HACKERNEWS_ITEM_302: &[u8] = br#"{
  "id": 302,
  "type": "story",
  "title": "Rust keeps source adapters explicit",
  "url": "https://example.test/articles/rust-source-adapters",
  "time": 1797734900
}"#;

const RUST_BLOG_MAIN: &[u8] = br#"
<rss version="2.0"><channel><item>
  <guid>rust-main-1</guid><title>Rust main feed fixture</title>
  <link>https://blog.rust-lang.org/2026/12/20/main-feed.html</link>
  <pubDate>2026-12-20T03:10:00Z</pubDate>
</item></channel></rss>
"#;
const RUST_BLOG_INSIDE: &[u8] = br#"
<feed xmlns="http://www.w3.org/2005/Atom"><entry>
  <id>rust-inside-1</id><title>Inside Rust feed fixture</title>
  <link href="https://blog.rust-lang.org/inside-rust/2026/12/20/inside.html"/>
  <updated>2026-12-20T03:05:00Z</updated>
</entry></feed>
"#;

const GITHUB_RELEASES: &[u8] = br#"[
  {
    "id": 401,
    "tag_name": "v4.0.1",
    "name": "Siftivra release fixture",
    "html_url": "https://github.com/Example/Repo/releases/tag/v4.0.1",
    "published_at": "2026-12-20T03:00:00Z",
    "draft": false,
    "prerelease": false
  }
]"#;
const GITHUB_COMMITS: &[u8] = br#"[
  {
    "sha": "commit-fixture-402",
    "html_url": "https://github.com/Example/Repo/commit/commit-fixture-402",
    "commit": {
      "message": "Keep crawler source identity stable\n\nBody is not retained.",
      "author": {"name": "Fixture Author", "date": "2026-12-20T02:55:00Z"}
    }
  }
]"#;

/// Loads one bounded batch from every implemented first-party source adapter.
///
/// The function never opens a socket. Each response still crosses the same
/// parser, contract projection, validation and reducer boundaries as a future
/// approved crawler runtime.
pub(crate) fn load_all_crawler_fixture_items() -> Result<Vec<FeedItem>, String> {
    let limits = CrawlLimits::default();
    let hackernews_ids = parse_hackernews_story_ids(HACKERNEWS_TOPSTORIES, limits)
        .map_err(|error| format!("Hacker News topstories parse failed: {error}"))?;
    let request_plan = HackerNewsRequestPlan::from_story_ids(&hackernews_ids, limits.max_items)
        .map_err(|error| format!("Hacker News request plan failed: {error}"))?;
    if request_plan.item_endpoints.len() != 2 {
        return Err("Hacker News fixture request plan did not preserve two item endpoints".to_owned());
    }
    let hackernews = parse_hackernews_item_responses(
        HACKERNEWS_SOURCE_ID,
        &[HACKERNEWS_ITEM_301, HACKERNEWS_ITEM_302],
        limits,
    )
    .map_err(|error| format!("Hacker News item parse failed: {error}"))?;

    let rust_main = parse_rust_blog(&RustBlogFeed::Main, RUST_BLOG_MAIN, limits)
        .map_err(|error| format!("Rust Blog main parse failed: {error}"))?;
    let rust_inside = parse_rust_blog(&RustBlogFeed::InsideRust, RUST_BLOG_INSIDE, limits)
        .map_err(|error| format!("Inside Rust parse failed: {error}"))?;
    let github_release = parse_github_release_api("github-release", GITHUB_RELEASES, limits)
        .map_err(|error| format!("GitHub release parse failed: {error}"))?;
    let github_commit = parse_github_commit_api("github-commit", GITHUB_COMMITS, limits)
        .map_err(|error| format!("GitHub commit parse failed: {error}"))?;

    project_batches(&[
        hackernews,
        rust_main,
        rust_inside,
        github_release,
        github_commit,
    ])
}

/// Opens the all-source scene without changing the default product fixture.
pub(crate) fn all_sources_scene(state: &mut State) {
    state.cancel_remote_refresh();
    match load_all_crawler_fixture_items() {
        Ok(items) => {
            state.source_options = source_options_for_items(&items);
            state.feed_items = items;
            state.selected_source = ALL_SOURCES.to_owned();
            state.selected_item = state.feed_items.first().map(|item| item.id.clone());
            state.status = FeedStatus::Refreshed;
            state.refreshed = true;
            state.restore_feed_scroll_after_items_change();
            state.retain_selected_item();
        }
        Err(error) => {
            state.feed_items.clear();
            state.source_options.clear();
            state.selected_item = None;
            state.status = FeedStatus::Error(error);
            state.refreshed = false;
        }
    }
    state.workspace = Workspace::Feed;
}

fn project_batches(batches: &[CrawlBatch]) -> Result<Vec<FeedItem>, String> {
    let mut items = Vec::new();
    for batch in batches {
        let outcome = CrawlerOutcome::Parsed {
            batch: batch.clone(),
        };
        let RemoteFeedResult::Complete(mut source_items) =
            outcome_to_feed_result(&outcome, &[], OBSERVED_AT_MILLIS)?
        else {
            return Err("all-source crawler fixture produced a degraded result".to_owned());
        };
        items.append(&mut source_items);
    }

    let mut ids = BTreeSet::new();
    if items.iter().any(|item| !ids.insert(item.id.clone())) {
        return Err("all-source crawler fixture produced duplicate article IDs".to_owned());
    }
    let scope = Scope::from("offline-all-crawler-sources");
    let mut reducer = Reducer::default();
    if reducer.apply(scope.clone(), SourceResult::complete(items)) != ApplyOutcome::Applied {
        return Err("all-source crawler fixture reducer rejected the sources".to_owned());
    }
    reducer
        .snapshot(scope)
        .map(|snapshot| snapshot.items().to_vec())
        .ok_or_else(|| "all-source crawler fixture produced no feed snapshot".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::State;

    #[test]
    fn all_source_fixture_uses_every_rust_adapter_and_unique_ids() {
        let items = load_all_crawler_fixture_items().expect("all source fixture should load");
        assert_eq!(items.len(), 6);
        let sources = items
            .iter()
            .flat_map(|item| item.source_ids.iter().map(String::as_str))
            .collect::<BTreeSet<_>>();
        assert_eq!(
            sources,
            BTreeSet::from([
                "hackernews",
                "rust-blog",
                "rust-blog-inside-rust",
                "github-release",
                "github-commit",
            ])
        );
        let ids = items.iter().map(|item| item.id.as_str()).collect::<BTreeSet<_>>();
        assert_eq!(ids.len(), items.len());
    }

    #[test]
    fn all_source_scene_populates_source_options_and_selects_first_row() {
        let mut state = State::default();
        all_sources_scene(&mut state);
        assert_eq!(state.status, FeedStatus::Refreshed);
        assert_eq!(state.selected_source, ALL_SOURCES);
        assert_eq!(
            state.selected_item.as_deref(),
            state.feed_items.first().map(|item| item.id.as_str())
        );
        assert_eq!(state.source_options.len(), 5);
        assert!(state.source_options.iter().any(|source| source.id == "github-release"));
    }
}
