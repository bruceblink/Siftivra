//! Synthetic SourceRegistry to UI opt-in boundary.
//!
//! This scene proves the approved and explicitly opted-in policy path with a
//! local fixture. It never starts a transport or performs network I/O.

use siftivra_crawler::{
    CrawlerSourceKind, SourceEndpointPolicy, SourcePolicy, SourceRegistry, SourceRightsStatus,
};

use crate::crawler_all_sources::load_all_crawler_fixture_items;
use crate::crawler_catalog::synthetic_approved_opted_in_sources;
use crate::feed::{ALL_SOURCES, FeedStatus, source_options_for_items};
use crate::state::{State, Workspace};

const SYNTHETIC_NOW_MILLIS: u64 = 1_700_000_000_000;

fn approved_opted_in_endpoint() -> Result<(), String> {
    let mut source = SourcePolicy::new("synthetic-github", "Synthetic GitHub");
    source
        .add_endpoint(SourceEndpointPolicy::new(
            "synthetic-github",
            "release-fixture",
            "https://fixture.example/releases.xml",
            CrawlerSourceKind::Rss,
        ))
        .map_err(|error| format!("synthetic endpoint policy failed: {error}"))?;

    let mut registry = SourceRegistry::default();
    registry
        .register(source)
        .map_err(|error| format!("synthetic source registration failed: {error}"))?;
    registry
        .transition_status("synthetic-github", SourceRightsStatus::Reviewed)
        .map_err(|error| format!("synthetic review transition failed: {error}"))?;
    registry
        .transition_status("synthetic-github", SourceRightsStatus::Approved)
        .map_err(|error| format!("synthetic approval transition failed: {error}"))?;
    registry
        .opt_in("synthetic-github", "release-fixture", SYNTHETIC_NOW_MILLIS)
        .map_err(|error| format!("synthetic opt-in failed: {error}"))?;
    registry
        .endpoint_for_schedule(
            "synthetic-github",
            "release-fixture",
            SYNTHETIC_NOW_MILLIS,
        )
        .map(|_| ())
        .map_err(|error| format!("synthetic scheduling boundary failed: {error}"))
}

pub(crate) fn crawler_opt_in_fixture_scene(state: &mut State) {
    state.cancel_remote_refresh();
    let result = approved_opted_in_endpoint().and_then(|_| load_all_crawler_fixture_items());
    match result {
        Ok(items) => {
            state.crawler_catalog = synthetic_approved_opted_in_sources();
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

#[cfg(test)]
mod tests {
    use super::*;
    use siftivra_crawler::RegistryError;

    #[test]
    fn approved_endpoint_requires_review_and_exact_opt_in_before_schedule() {
        let mut source = SourcePolicy::new("synthetic-github", "Synthetic GitHub");
        source
            .add_endpoint(SourceEndpointPolicy::new(
                "synthetic-github",
                "release-fixture",
                "https://fixture.example/releases.xml",
                CrawlerSourceKind::Rss,
            ))
            .expect("synthetic endpoint policy is valid");
        let mut registry = SourceRegistry::default();
        registry.register(source).expect("synthetic source is valid");

        assert!(matches!(
            registry.endpoint_for_schedule(
                "synthetic-github",
                "release-fixture",
                SYNTHETIC_NOW_MILLIS,
            ),
            Err(RegistryError::RightsNotApproved { .. })
        ));
        registry
            .transition_status("synthetic-github", SourceRightsStatus::Reviewed)
            .expect("review transition is valid");
        registry
            .transition_status("synthetic-github", SourceRightsStatus::Approved)
            .expect("approval transition is valid");
        assert!(matches!(
            registry.endpoint_for_schedule(
                "synthetic-github",
                "release-fixture",
                SYNTHETIC_NOW_MILLIS,
            ),
            Err(RegistryError::NotOptedIn { .. })
        ));
        registry
            .opt_in("synthetic-github", "release-fixture", SYNTHETIC_NOW_MILLIS)
            .expect("explicit opt-in is valid");
        let endpoint = registry
            .endpoint_for_schedule(
                "synthetic-github",
                "release-fixture",
                SYNTHETIC_NOW_MILLIS,
            )
            .expect("approved opted-in endpoint is schedulable");
        assert_eq!(endpoint.source_id, "synthetic-github");
        assert_eq!(endpoint.endpoint_id, "release-fixture");
    }

    #[test]
    fn synthetic_scene_uses_fixture_feed_and_approved_catalog_label() {
        let mut state = State::default();
        crawler_opt_in_fixture_scene(&mut state);

        assert_eq!(state.status, FeedStatus::Refreshed);
        assert_eq!(state.feed_items.len(), 6);
        assert_eq!(state.selected_source, ALL_SOURCES);
        assert_eq!(state.crawler_catalog.len(), 1);
        assert_eq!(state.crawler_catalog[0].status, "Approved");
        assert_eq!(state.crawler_catalog[0].scope, "synthetic-test-fixture");
        assert_eq!(state.workspace, Workspace::Feed);
    }
}
