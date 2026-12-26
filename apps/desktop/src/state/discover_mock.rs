use siftivra_api::RemoteNodeIdentity;
use siftivra_core::reading::ReadingScope;

use super::crawler_state::CrawlerFixture;
use super::{FeedColumnFilter, FeedTypeFilter, State, Workspace, WorkspaceFeedView};
use crate::feed::{ALL_SOURCES, FeedStatus, SourceCatalog, SourceOption};

/// The original Feed context while Discover displays a temporary synthetic preview.
pub(crate) struct DiscoverMockReturn {
    crawler: Option<CrawlerFixture>,
    endpoint: Option<String>,
    node: Option<RemoteNodeIdentity>,
    directory: Option<(String, Vec<SourceOption>)>,
    directory_node: Option<RemoteNodeIdentity>,
    catalog: Option<(RemoteNodeIdentity, SourceCatalog)>,
    view: Option<WorkspaceFeedView>,
    column: FeedColumnFilter,
    source_type: FeedTypeFilter,
}

impl State {
    /// Starts a local preview only after the user selects the Discover action.
    pub(crate) fn load_discover_mock(&mut self) {
        self.load_discover_mock_with(crate::crawler_all_sources::mock_source_requests);
    }

    pub(crate) fn load_discover_mock_with(
        &mut self,
        requests: impl FnOnce() -> Result<Vec<crate::crawler_batch::CrawlerEndpointRequest>, String>,
    ) {
        if self.workspace != Workspace::Discover || self.discover_mock_return.is_some() {
            return;
        }
        let endpoints = match requests() {
            Ok(endpoints) => endpoints,
            Err(error) => {
                self.status = FeedStatus::CrawlerError(error);
                return;
            }
        };
        self.cancel_crawler_refresh();
        self.discover_mock_return = Some(DiscoverMockReturn {
            crawler: self.crawler_fixture.take(),
            endpoint: self.remote_feed_endpoint.take(),
            node: self.remote_feed_node.take(),
            directory: self.remote_source_directory.take(),
            directory_node: self.remote_source_directory_node.take(),
            catalog: self.remote_source_catalog.take(),
            view: self.discover_return_view.take(),
            column: self.feed_column_filter.clone(),
            source_type: self.feed_type_filter,
        });
        self.use_reading_scope(
            ReadingScope::new("desktop-discover-mock-v1", "local", "default")
                .expect("synthetic Discover reading scope is valid"),
        );
        // The static Discover sample is a different snapshot from the worker result.
        self.feed_items.clear();
        self.source_options.clear();
        self.selected_item = None;
        self.refreshed = false;
        self.status = FeedStatus::Idle;
        self.displayed_feed_time_range = None;
        self.install_crawler_fixture_mode(
            endpoints,
            1_797_735_600_000,
            true,
            crate::crawler_batch::DiscoveryMode::MixedHackerNews,
            Some(crate::crawler_all_sources::mock_refresh_scope()),
        );
    }

    /// Cancels the preview before restoring the original service and crawler context.
    /// The saved view restores its reading scope and selection on workspace exit.
    pub(super) fn restore_discover_mock_context(&mut self) {
        let Some(mut context) = self.discover_mock_return.take() else {
            return;
        };
        self.cancel_crawler_refresh();
        if context.view.is_none()
            && context.endpoint.is_none()
            && context.directory.is_none()
            && context.crawler.is_none()
        {
            // An uninitialized Feed has no saved view. Restore the default
            // sample before another workspace can capture the preview rows.
            self.feed_items.clear();
            self.selected_source = ALL_SOURCES.to_owned();
            self.selected_item = None;
            self.refresh_fixture();
            self.save_discover_return_view();
            context.view = self.discover_return_view.take();
        }
        self.crawler_fixture = context.crawler;
        self.remote_feed_endpoint = context.endpoint;
        self.remote_feed_node = context.node;
        self.remote_source_directory = context.directory;
        self.remote_source_directory_node = context.directory_node;
        self.remote_source_catalog = context.catalog;
        self.discover_return_view = context.view;
        self.feed_column_filter = context.column;
        self.feed_type_filter = context.source_type;
    }
}
