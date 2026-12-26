use rune::TextEdit;
use siftivra_api::UreqTransport;
use siftivra_core::feed::FeedItem;
use std::collections::BTreeMap;

use crate::feed::{
    ALL_SOURCES, DEFAULT_REMOTE_SOURCE_ID, FeedStatus, REMOTE_BASE_URL_ENV, REMOTE_FEED_REQUEST_ID,
    REMOTE_SOURCES_REQUEST_ID, SourceOption, load_remote_catalog_for_request,
    source_options_for_items, validate_remote_base_url,
};
use crate::remote_feed_result::RemoteFeedResult;

use super::remote_worker::{RemoteRequestKind, RemoteWorkerOperation};
use super::{RemotePayload, RemoteTransportControl, State, Workspace};

mod node;

#[cfg(feature = "native-perf")]
mod native_light;
#[cfg(feature = "native-perf")]
pub(crate) use native_light::remote_light_scene;

#[cfg(any(test, feature = "native-perf"))]
mod s3_fixture;

#[cfg(test)]
mod early_failure_tests;
#[cfg(test)]
mod identity_tests;
#[cfg(test)]
mod new_items_tests;
#[cfg(test)]
mod s3_feed_tests;

impl State {
    /// Refreshes only a previously connected Feed at the same normalized endpoint.
    /// An edited endpoint requires a new explicit Connect action.
    pub(crate) fn refresh_connected_feed(&mut self) -> bool {
        let Some(endpoint) = self.remote_feed_endpoint.clone() else {
            if self.has_empty_remote_directory() {
                self.begin_remote_refresh();
                return true;
            }
            return false;
        };
        if validate_remote_base_url(&self.remote_base_url.text).as_deref() != Ok(endpoint.as_str())
        {
            self.cancel_remote_refresh();
            self.retain_visible_feed_on_failure();
            self.status = FeedStatus::RemoteError(
                "Service address changed; connect explicitly before refreshing".to_owned(),
            );
            return true;
        }
        self.begin_remote_refresh();
        true
    }

    pub(crate) fn begin_remote_refresh(&mut self) {
        self.begin_remote_refresh_at(super::current_time_ms() as u64);
    }

    /// Captures one clock value before the worker starts, including all batches.
    pub(crate) fn begin_remote_refresh_at(&mut self, now_ms: u64) {
        self.activate_feed_workspace_for_remote_action();
        let base_url = validate_remote_base_url(&self.remote_base_url.text);
        self.cancel_remote_refresh();
        let base_url = match base_url {
            Ok(url) => url,
            Err(error) => {
                self.retain_visible_feed_on_failure();
                self.status = FeedStatus::RemoteError(error);
                return;
            }
        };
        let Some(ticket) = self.refresh.start() else {
            self.status = FeedStatus::RemoteError("refresh sequence exhausted".into());
            return;
        };
        let mut transport = UreqTransport::new()
            .without_redirects()
            .with_service_retry_delays(&base_url, self.service_retry_delays.clone());
        let control = RemoteTransportControl::new(transport.clone(), REMOTE_FEED_REQUEST_ID);
        self.remember_remote_status_before_loading();
        self.status = FeedStatus::RemoteLoading;
        let selected_source = self.selected_source.clone();
        let time_range = self.feed_time_range;
        let source_ids = self.node_directory_source_ids();
        let known_directory = self.remote_source_directory_node.clone();
        let displayed_selection = self
            .remote_feed_node
            .clone()
            .map(|node| (node, selected_source.clone()));
        let operation: RemoteWorkerOperation = Box::new(move || {
            let result = super::node_remote::load_feed(
                REMOTE_FEED_REQUEST_ID,
                &base_url,
                known_directory,
                displayed_selection,
                source_ids,
                time_range.since_ms(now_ms),
                &mut transport,
            );
            RemotePayload::NodeFeed {
                base_url,
                selected_source,
                time_range,
                result,
            }
        });
        self.queue_remote_worker(ticket, RemoteRequestKind::Feed, operation, Some(control));
    }

    /// Only a selection from the displayed node may narrow its directory.
    fn node_directory_source_ids(&self) -> Vec<String> {
        if self.remote_source_directory_node.is_some()
            && (self.remote_feed_node.is_none()
                || self.remote_feed_node == self.remote_source_directory_node)
            && self.selected_source != ALL_SOURCES
            && self
                .remote_source_directory
                .as_ref()
                .is_some_and(|(_, sources)| {
                    sources
                        .iter()
                        .any(|source| source.id == self.selected_source)
                })
        {
            return vec![self.selected_source.clone()];
        }
        self.remote_source_directory
            .as_ref()
            .map(|(_, sources)| sources.iter().map(|source| source.id.clone()).collect())
            .unwrap_or_default()
    }

    /// An empty discovered catalog is a valid scope and needs no batch request.
    fn empty_remote_directory_for(&self, base_url: &str) -> bool {
        (self.remote_feed_endpoint.as_deref() == Some(base_url) && self.source_options.is_empty())
            || self
                .remote_source_directory
                .as_ref()
                .is_some_and(|(endpoint, sources)| endpoint == base_url && sources.is_empty())
    }

    pub(crate) fn has_empty_remote_directory(&self) -> bool {
        validate_remote_base_url(&self.remote_base_url.text)
            .is_ok_and(|endpoint| self.empty_remote_directory_for(&endpoint))
    }

    fn remote_source_ids(&self, base_url: Option<&str>) -> Vec<String> {
        if self.remote_feed_endpoint.as_deref() == base_url && base_url.is_some() {
            if self.selected_source != ALL_SOURCES {
                return vec![self.selected_source.clone()];
            }
            return self
                .source_options
                .iter()
                .map(|source| source.id.clone())
                .collect();
        }
        if self.remote_feed_endpoint.is_some() {
            return self
                .remote_source_directory
                .as_ref()
                .filter(|(endpoint, _)| Some(endpoint.as_str()) == base_url)
                .map(|(_, sources)| sources.iter().map(|source| source.id.clone()).collect())
                .unwrap_or_else(|| vec![DEFAULT_REMOTE_SOURCE_ID.to_owned()]);
        }
        if self
            .remote_source_directory
            .as_ref()
            .is_some_and(|(directory_endpoint, _)| Some(directory_endpoint.as_str()) != base_url)
        {
            return vec![DEFAULT_REMOTE_SOURCE_ID.to_owned()];
        }
        if self.selected_source != ALL_SOURCES {
            return vec![self.selected_source.clone()];
        }
        self.remote_source_directory
            .as_ref()
            .filter(|(directory_endpoint, _)| Some(directory_endpoint.as_str()) == base_url)
            .map(|(_, sources)| sources.iter().map(|source| source.id.clone()).collect())
            .unwrap_or_else(|| vec![DEFAULT_REMOTE_SOURCE_ID.to_owned()])
    }

    #[cfg(test)]
    pub(crate) fn begin_remote_refresh_with<F>(&mut self, loader: F)
    where
        F: FnOnce(&str) -> Result<Vec<FeedItem>, String> + Send + 'static,
    {
        self.activate_feed_workspace_for_remote_action();
        let base_url = validate_remote_base_url(&self.remote_base_url.text);
        self.begin_remote_refresh_with_validated_base(
            move |base_url| loader(base_url).map(RemoteFeedResult::Complete),
            None,
            base_url,
        );
    }

    #[cfg(test)]
    fn begin_remote_refresh_with_validated_base<F>(
        &mut self,
        loader: F,
        control: Option<RemoteTransportControl>,
        base_url: Result<String, String>,
    ) where
        F: FnOnce(&str) -> Result<RemoteFeedResult, String> + Send + 'static,
    {
        self.cancel_remote_refresh();
        let base_url = match base_url {
            Ok(url) => url,
            Err(error) => {
                self.remote_previous_status = None;
                self.refresh.cancel();
                self.status = FeedStatus::RemoteError(error);
                return;
            }
        };
        let Some(ticket) = self.refresh.start() else {
            self.remote_previous_status = None;
            self.status = FeedStatus::RemoteError("refresh sequence exhausted".into());
            return;
        };
        self.remember_remote_status_before_loading();
        let selected_source = self.selected_source.clone();
        let time_range = self.feed_time_range;
        self.status = FeedStatus::RemoteLoading;
        let operation: RemoteWorkerOperation = Box::new(move || {
            let result = loader(&base_url);
            RemotePayload::Feed {
                base_url,
                selected_source,
                time_range,
                result,
            }
        });
        self.queue_remote_worker(ticket, RemoteRequestKind::Feed, operation, control);
    }

    pub(crate) fn begin_source_discovery(&mut self) {
        self.activate_feed_workspace_for_remote_action();
        self.cancel_remote_refresh();
        let base_url = match validate_remote_base_url(&self.remote_base_url.text) {
            Ok(url) => url,
            Err(error) => {
                self.status = FeedStatus::RemoteSourcesError(error);
                return;
            }
        };
        let Some(ticket) = self.refresh.start() else {
            self.status = FeedStatus::RemoteSourcesError("refresh sequence exhausted".into());
            return;
        };
        let mut transport = UreqTransport::new()
            .without_redirects()
            .with_service_retry_delays(&base_url, self.service_retry_delays.clone());
        let control = RemoteTransportControl::new(transport.clone(), REMOTE_SOURCES_REQUEST_ID);
        self.remember_remote_status_before_loading();
        self.status = FeedStatus::RemoteSourcesLoading;
        let operation: RemoteWorkerOperation = Box::new(move || {
            let result =
                super::node_remote::discover(REMOTE_SOURCES_REQUEST_ID, &base_url, &mut transport)
                    .and_then(|discovered| {
                        let node = discovered.identity().clone();
                        load_remote_catalog_for_request(
                            node.endpoint(),
                            REMOTE_SOURCES_REQUEST_ID,
                            &mut transport,
                        )
                        .map(|catalog| (node, catalog))
                    });
            RemotePayload::NodeSources { base_url, result }
        });
        self.queue_remote_worker(ticket, RemoteRequestKind::Sources, operation, Some(control));
    }

    #[cfg(test)]
    pub(crate) fn begin_source_discovery_with<F>(&mut self, loader: F)
    where
        F: FnOnce(&str) -> Result<Vec<SourceOption>, String> + Send + 'static,
    {
        self.begin_source_discovery_with_control(loader, None);
    }

    #[cfg(test)]
    fn begin_source_discovery_with_control<F>(
        &mut self,
        loader: F,
        control: Option<RemoteTransportControl>,
    ) where
        F: FnOnce(&str) -> Result<Vec<SourceOption>, String> + Send + 'static,
    {
        self.activate_feed_workspace_for_remote_action();
        self.cancel_remote_refresh();
        let base_url = match validate_remote_base_url(&self.remote_base_url.text) {
            Ok(url) => url,
            Err(error) => {
                self.remote_previous_status = None;
                self.refresh.cancel();
                self.status = FeedStatus::RemoteSourcesError(error);
                return;
            }
        };
        let Some(ticket) = self.refresh.start() else {
            self.remote_previous_status = None;
            self.status = FeedStatus::RemoteSourcesError("refresh sequence exhausted".into());
            return;
        };
        self.remember_remote_status_before_loading();
        self.status = FeedStatus::RemoteSourcesLoading;
        let operation: RemoteWorkerOperation = Box::new(move || {
            let result = loader(&base_url);
            RemotePayload::Sources { base_url, result }
        });
        self.queue_remote_worker(ticket, RemoteRequestKind::Sources, operation, control);
    }

    fn activate_feed_workspace_for_remote_action(&mut self) {
        self.restore_discover_mock_context();
        self.cancel_crawler_refresh();
        if self.crawler_fixture.take().is_some() {
            // A synthetic source selection does not identify a remote source.
            self.selected_source = ALL_SOURCES.to_owned();
        }
        if matches!(self.workspace, Workspace::History | Workspace::Discover) {
            self.set_workspace(Workspace::Feed);
        }
    }

    fn remember_remote_status_before_loading(&mut self) {
        self.remote_previous_status = Some(match &self.status {
            FeedStatus::RemoteLoading | FeedStatus::RemoteSourcesLoading => self
                .remote_previous_status
                .take()
                .unwrap_or(FeedStatus::Idle),
            status => status.clone(),
        });
    }

    #[cfg(test)]
    pub(crate) fn apply_remote_result(&mut self, result: Result<RemoteFeedResult, String>) {
        let base_url = validate_remote_base_url(&self.remote_base_url.text).unwrap_or_default();
        self.apply_remote_result_in_reading_scope(result, self.reading_scope.clone(), &base_url);
    }

    #[cfg(test)]
    pub(crate) fn apply_remote_result_in_reading_scope(
        &mut self,
        result: Result<RemoteFeedResult, String>,
        reading_scope: siftivra_core::reading::ReadingScope,
        base_url: &str,
    ) {
        match result {
            Ok(RemoteFeedResult::Complete(items)) => {
                self.apply_complete_remote_feed(
                    items,
                    FeedStatus::RemoteRefreshed,
                    reading_scope,
                    base_url,
                );
            }
            Ok(RemoteFeedResult::Stale(items)) => {
                self.apply_complete_remote_feed(items, FeedStatus::Stale, reading_scope, base_url);
            }
            Ok(RemoteFeedResult::Degraded(degraded)) => {
                self.status = FeedStatus::RemoteDegraded(degraded);
            }
            Err(error) => {
                self.status = FeedStatus::RemoteError(error);
            }
        }
    }

    fn apply_complete_remote_feed(
        &mut self,
        items: Vec<FeedItem>,
        status: FeedStatus,
        reading_scope: siftivra_core::reading::ReadingScope,
        base_url: &str,
    ) {
        let same_feed = self.remote_feed_endpoint.as_deref() == Some(base_url)
            && self.reading_scope == reading_scope;
        if same_feed && self.remote_article_identity_conflicts(&items) {
            self.retain_visible_feed_on_failure();
            self.status = FeedStatus::RemoteError(
                "An article ID now points to a different address. The previous Feed was retained."
                    .to_owned(),
            );
            return;
        }
        self.retained_feed_source_fallback = false;
        let switched_feed = self.remote_feed_endpoint.is_some() && !same_feed;
        let requested_sources = self.remote_source_ids(Some(base_url));
        self.use_reading_scope(reading_scope);
        self.remote_feed_endpoint = Some(base_url.to_owned());
        self.clear_history_results();
        self.feed_items = items;
        let previous_selection = self.selected_source.clone();
        let mut source_options = self
            .remote_source_directory
            .as_ref()
            .filter(|(endpoint, _)| endpoint == base_url)
            .map(|(_, sources)| sources.clone())
            .unwrap_or_else(|| {
                if same_feed {
                    self.source_options.clone()
                } else {
                    Vec::new()
                }
            });
        for source in source_options_for_items(&self.feed_items) {
            if !source_options.iter().any(|known| known.id == source.id) {
                source_options.push(source);
            }
        }
        // An empty response still identifies the requested sources. Preserve
        // them only when neither the catalog nor returned rows identify any.
        if source_options.is_empty()
            && self.feed_items.is_empty()
            && !self
                .remote_source_directory
                .as_ref()
                .is_some_and(|(endpoint, _)| endpoint == base_url)
        {
            source_options.extend(requested_sources.into_iter().map(|id| SourceOption {
                name: id.clone(),
                id,
            }));
        }
        self.source_options = source_options;
        if self
            .remote_source_directory
            .as_ref()
            .is_none_or(|(endpoint, _)| endpoint == base_url)
        {
            self.remote_source_directory = Some((base_url.to_owned(), self.source_options.clone()));
        }
        self.selected_source = if !switched_feed
            && (previous_selection == ALL_SOURCES
                || self
                    .source_options
                    .iter()
                    .any(|source| source.id == previous_selection))
        {
            previous_selection
        } else {
            ALL_SOURCES.to_owned()
        };
        self.refreshed = false;
        self.status = status;
        self.retain_selected_item();
    }

    /// Keep the requested source selected for retry while exposing older rows.
    fn retain_visible_feed_on_failure(&mut self) {
        self.retained_feed_source_fallback = self.selected_source != ALL_SOURCES
            && !self.feed_items.is_empty()
            && !self
                .feed_items
                .iter()
                .any(|item| item.source_ids.contains(&self.selected_source));
    }

    /// Remote reducer output already contains canonical URLs. Compare only the
    /// current in-memory Feed in the same reading scope before changing state.
    fn remote_article_identity_conflicts(&self, items: &[FeedItem]) -> bool {
        let previous = self
            .feed_items
            .iter()
            .map(|item| (item.id.as_str(), item.url.as_str()))
            .collect::<BTreeMap<_, _>>();
        items.iter().any(|item| {
            previous
                .get(item.id.as_str())
                .is_some_and(|url| *url != item.url)
        })
    }

    pub(crate) fn apply_remote_sources(
        &mut self,
        base_url: String,
        result: Result<Vec<SourceOption>, String>,
    ) {
        match result {
            Ok(source_options) => {
                if self
                    .remote_feed_endpoint
                    .as_deref()
                    .is_some_and(|endpoint| endpoint != base_url)
                {
                    self.remote_source_directory = Some((base_url, source_options));
                    self.status = FeedStatus::RemoteSourcesPendingConnection;
                    return;
                }
                let previous_selection = self.selected_source.clone();
                let preserve_all_sources = previous_selection == ALL_SOURCES
                    && (self.remote_feed_endpoint.as_ref() == Some(&base_url)
                        || self
                            .remote_source_directory
                            .as_ref()
                            .is_some_and(|(endpoint, _)| endpoint == &base_url));
                self.remote_source_directory = Some((base_url, source_options.clone()));
                self.source_options = source_options;
                self.selected_source = if preserve_all_sources {
                    previous_selection.clone()
                } else if !self
                    .source_options
                    .iter()
                    .any(|source| source.id == previous_selection)
                    && self
                        .feed_items
                        .iter()
                        .any(|item| item.source_ids.contains(&previous_selection))
                {
                    // The refreshed catalog no longer contains the selected source.
                    // Keep the retained Feed visible until the next explicit refresh.
                    ALL_SOURCES.to_owned()
                } else {
                    self.source_options
                        .iter()
                        .find(|source| source.id == previous_selection)
                        .map(|source| source.id.clone())
                        .or_else(|| self.source_options.first().map(|source| source.id.clone()))
                        .unwrap_or_else(|| ALL_SOURCES.to_owned())
                };
                if self.selected_source != previous_selection {
                    self.clear_feed_new_items();
                }
                self.status = FeedStatus::RemoteSourcesRefreshed;
            }
            Err(error) => {
                self.status = FeedStatus::RemoteSourcesError(error);
            }
        }
    }

    pub(crate) fn selected_source_name(&self) -> &str {
        if self.selected_source == ALL_SOURCES {
            return "All sources";
        }
        self.source_options
            .iter()
            .find(|source| source.id == self.selected_source)
            .map(|source| source.name.as_str())
            .unwrap_or(self.selected_source.as_str())
    }

    pub(crate) fn remote_feed_scope_matches(
        &self,
        base_url: &str,
        selected_source: &str,
        time_range: super::FeedTimeRange,
    ) -> bool {
        self.remote_endpoint_matches(base_url)
            && self.selected_source == selected_source
            && self.feed_time_range == time_range
    }

    pub(crate) fn remote_endpoint_matches(&self, expected_base_url: &str) -> bool {
        validate_remote_base_url(&self.remote_base_url.text).as_deref() == Ok(expected_base_url)
    }

    #[cfg(test)]
    pub(crate) fn active_remote_transport(&self) -> Option<UreqTransport> {
        self.remote_control
            .as_ref()
            .map(RemoteTransportControl::transport)
    }
}

pub(crate) fn refresh_remote_scene(state: &mut State) {
    if let Ok(base_url) = std::env::var(REMOTE_BASE_URL_ENV) {
        state.remote_base_url = TextEdit::new(base_url);
    }
    state.begin_remote_refresh();
}

pub(crate) fn discover_remote_sources_scene(state: &mut State) {
    let _ = discover_remote_sources_with_base_url(state, std::env::var(REMOTE_BASE_URL_ENV).ok());
}

pub(crate) fn discover_remote_sources_with_base_url(
    state: &mut State,
    base_url: Option<String>,
) -> bool {
    let Some(base_url) = base_url else {
        return false;
    };
    state.remote_base_url = TextEdit::new(base_url);
    state.begin_source_discovery();
    true
}

#[cfg(test)]
mod tests;
