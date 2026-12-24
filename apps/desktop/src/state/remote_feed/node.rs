use super::*;
use crate::feed::SourceCatalog;

#[cfg(test)]
mod batch_failure_tests;

impl State {
    /// A failed batch belongs to its request scope. Discard its diagnostics
    /// when that scope changes, including the status saved during a retry.
    pub(crate) fn clear_remote_batch_failure(&mut self) {
        if matches!(self.status, FeedStatus::RemoteBatchError { .. }) {
            self.status = FeedStatus::RemoteRefreshRequired;
        }
        if matches!(
            self.remote_previous_status,
            Some(FeedStatus::RemoteBatchError { .. })
        ) {
            self.remote_previous_status = Some(FeedStatus::RemoteRefreshRequired);
        }
    }

    pub(in crate::state) fn apply_node_feed(
        &mut self,
        base_url: String,
        selected_source: String,
        time_range: crate::state::FeedTimeRange,
        result: Result<
            crate::state::node_remote::NodeFeed,
            crate::state::node_remote::NodeFeedError,
        >,
    ) {
        if !self.remote_feed_scope_matches(&base_url, &selected_source, time_range) {
            self.status =
                FeedStatus::RemoteError("remote feed scope changed; refresh again".into());
            return;
        }
        let data = match result {
            Ok(data) => data,
            Err(error) => {
                self.retain_visible_feed_on_failure();
                self.status = match error {
                    crate::state::node_remote::NodeFeedError::Request(message) => {
                        FeedStatus::RemoteError(message)
                    }
                    crate::state::node_remote::NodeFeedError::Batch { node, failure } => {
                        FeedStatus::RemoteBatchError { node, failure }
                    }
                };
                return;
            }
        };
        // A partial response cannot replace the displayed directory or identity.
        if let RemoteFeedResult::Degraded(degraded) = data.result {
            self.retain_visible_feed_on_failure();
            self.status = FeedStatus::RemoteDegraded(degraded);
            return;
        }
        let complete = matches!(&data.result, RemoteFeedResult::Complete(_));
        let previous_directory = self.remote_source_directory.clone();
        let previous_directory_node = self.remote_source_directory_node.clone();
        let previous_catalog = self.remote_source_catalog.clone();
        if let Some(catalog) = data.catalog {
            self.remote_source_directory = Some((base_url.clone(), catalog.options()));
            self.remote_source_directory_node = Some(data.node.clone());
            self.remote_source_catalog = Some((data.node.clone(), catalog));
        } else if self.remote_source_directory_node.as_ref() == Some(&data.node)
            && let Some((endpoint, _)) = &mut self.remote_source_directory
        {
            *endpoint = base_url.clone();
        }
        if self.remote_feed_node.as_ref() != Some(&data.node)
            && self.remote_source_directory_node.as_ref() == Some(&data.node)
        {
            // The old selection belongs to the previous node unless it was
            // explicitly selected from this node's pending directory.
            if previous_directory_node.as_ref() != Some(&data.node) {
                self.selected_source = ALL_SOURCES.to_owned();
            }
        }
        let scope = crate::state::reading_scope::node_reading_scope(&data.node);
        let status = if self
            .remote_source_directory
            .as_ref()
            .is_some_and(|(_, sources)| sources.is_empty())
        {
            FeedStatus::RemoteNoSources
        } else {
            FeedStatus::RemoteRefreshed
        };
        match data.result {
            RemoteFeedResult::Complete(items) => {
                self.apply_complete_remote_feed(items, status, scope, &base_url)
            }
            RemoteFeedResult::Stale(items) => {
                self.apply_complete_remote_feed(items, FeedStatus::Stale, scope, &base_url)
            }
            RemoteFeedResult::Degraded(_) => unreachable!(),
        }
        if matches!(
            self.status,
            FeedStatus::RemoteRefreshed | FeedStatus::Stale | FeedStatus::RemoteNoSources
        ) {
            if self.remote_feed_node.as_ref() != Some(&data.node) {
                self.select_feed_column(crate::state::FeedColumnFilter::All);
                self.select_feed_type(crate::state::FeedTypeFilter::All);
            }
            self.displayed_source_catalog = self
                .remote_source_catalog
                .as_ref()
                .filter(|(node, _)| node == &data.node)
                .map(|(_, catalog)| catalog.clone());
            self.remote_feed_node = Some(data.node);
            self.displayed_feed_time_range = Some(time_range);
            if complete {
                self.record_feed_new_items();
            } else {
                self.clear_feed_new_items();
            }
            // Rebind only after the new catalog and filters are in place.
            self.restore_feed_scroll_after_items_change();
            self.retain_visible_feed_selection();
        } else {
            self.remote_source_directory = previous_directory;
            self.remote_source_directory_node = previous_directory_node;
            self.remote_source_catalog = previous_catalog;
        }
    }

    pub(in crate::state) fn apply_node_sources(
        &mut self,
        base_url: String,
        result: Result<(siftivra_api::RemoteNodeIdentity, SourceCatalog), String>,
    ) {
        if !self.remote_endpoint_matches(&base_url) {
            self.status = FeedStatus::RemoteSourcesError(
                "source discovery scope changed; discover again".into(),
            );
            return;
        }
        match result {
            Ok((node, catalog)) => {
                let sources = catalog.options();
                let different_node = self
                    .remote_feed_node
                    .as_ref()
                    .is_some_and(|feed| feed != &node);
                self.remote_source_catalog = Some((node.clone(), catalog));
                self.remote_source_directory_node = Some(node);
                if different_node {
                    self.remote_source_directory = Some((base_url, sources));
                    self.status = FeedStatus::RemoteSourcesPendingConnection;
                } else {
                    self.apply_remote_sources(base_url, Ok(sources));
                }
            }
            Err(error) => self.status = FeedStatus::RemoteSourcesError(error),
        }
    }
}
