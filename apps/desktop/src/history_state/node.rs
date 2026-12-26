//! Node-bound History requests and cache recovery.

use rune::TextEdit;
use siftivra_api::{DiscoveredNode, UreqTransport};

use crate::feed::{FeedStatus, HistorySearchResult, load_remote_history_snapshot_with_transport};
use crate::history_persistence::HistoryCacheLocation;
use crate::state::{
    REMOTE_HISTORY_REQUEST_ID, RemotePayload, RemoteRequestKind, RemoteTransportControl,
    RemoteWorkerOperation, State, Workspace, node_remote,
};

use super::HistoryCacheAttempt;

impl State {
    /// Discovery and search share a cancellable transport and worker slot.
    pub(crate) fn begin_node_history_refresh(&mut self, query: impl Into<String>) {
        self.cancel_remote_refresh();
        self.history_results_previous = self.history_results_request.is_some();
        let base_url = match crate::feed::validate_remote_base_url(&self.remote_base_url.text) {
            Ok(url) => url,
            Err(error) => {
                self.status = FeedStatus::HistoryError(error);
                return;
            }
        };
        let query = query.into();
        if query.trim().is_empty() {
            self.status = FeedStatus::HistoryError("history query must not be empty".into());
            return;
        }
        let query = query.trim().to_owned();
        self.history_query = TextEdit::new(query.clone());
        let request = match self.history_request_from_inputs(&query, &base_url) {
            Ok(request) => request,
            Err(error) => {
                self.status = FeedStatus::HistoryError(error);
                return;
            }
        };
        let Some(ticket) = self.refresh.start() else {
            self.status = FeedStatus::HistoryError("refresh sequence exhausted".into());
            return;
        };
        self.status = FeedStatus::HistoryLoading;
        let mut transport = UreqTransport::new()
            .without_redirects()
            .with_service_retry_delays(&base_url, self.service_retry_delays.clone());
        let control = RemoteTransportControl::new(transport.clone(), REMOTE_HISTORY_REQUEST_ID);
        let operation: RemoteWorkerOperation = Box::new(move || {
            let result =
                node_remote::discover(REMOTE_HISTORY_REQUEST_ID, &base_url, &mut transport).map(
                    |discovered| {
                        let node = discovered.identity().clone();
                        let result = load_remote_history_snapshot_with_transport(
                            node.endpoint(),
                            &request,
                            &mut transport,
                        )
                        .map(|mut result| {
                            if !discovered.supports_events() {
                                result.event_ids.clear();
                            }
                            result
                        });
                        (discovered, result)
                    },
                );
            RemotePayload::NodeHistory {
                base_url,
                request,
                result,
            }
        });
        self.queue_remote_worker(ticket, RemoteRequestKind::History, operation, Some(control));
    }

    pub(crate) fn apply_node_history_result(
        &mut self,
        ticket: siftivra_core::refresh::Ticket,
        base_url: String,
        request: siftivra_api::ArticleSearchRequest,
        result: Result<(DiscoveredNode, Result<HistorySearchResult, String>), String>,
    ) {
        if self.workspace != Workspace::History || !self.history_scope_matches(&base_url, &request)
        {
            self.status =
                FeedStatus::HistoryError("history request scope changed; search again".into());
            return;
        }
        let (discovered, result) = match result {
            Ok(result) => result,
            Err(error) => {
                self.status = FeedStatus::HistoryError(error);
                return;
            }
        };
        let node = discovered.identity().clone();
        match result {
            Ok(mut result) => {
                if let Some(snapshot) = &mut result.snapshot {
                    snapshot.location = HistoryCacheLocation::Node(node.clone());
                }
                self.history_cache_attempt = None;
                self.apply_history_search_result(base_url, Some(node), request, Ok(result));
            }
            Err(error) => {
                // A cached page is eligible only after this request identifies
                // the node. A late cache result still has to match this ticket.
                let attempt = HistoryCacheAttempt {
                    ticket,
                    base_url,
                    request,
                    node: Some(node),
                    supports_events: discovered.supports_events(),
                };
                self.request_history_hydration(attempt.location(), &attempt.request, ticket);
                self.history_cache_attempt = Some(attempt);
                self.status = FeedStatus::HistoryError(error);
            }
        }
    }
}
