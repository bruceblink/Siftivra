use siftivra_core::feed::FeedItem;
use siftivra_core::refresh::Ticket;

use crate::feed::{HistorySearchResult, history_request};
use crate::state::State;

impl State {
    pub(crate) fn begin_history_refresh_with<F>(&mut self, query: impl Into<String>, loader: F)
    where
        F: FnOnce(&str, &str) -> Result<Vec<FeedItem>, String> + Send + 'static,
    {
        self.begin_history_refresh_with_payload(
            query,
            move |url, request| loader(url, &request.query).map(HistorySearchResult::session_only),
            None,
        );
    }

    pub(crate) fn begin_history_refresh_with_snapshot<F>(
        &mut self,
        query: impl Into<String>,
        loader: F,
    ) where
        F: FnOnce(&str, &str) -> Result<HistorySearchResult, String> + Send + 'static,
    {
        self.begin_history_refresh_with_payload(
            query,
            move |url, request| loader(url, &request.query),
            None,
        );
    }

    pub(crate) fn apply_history_result(
        &mut self,
        base_url: String,
        query: String,
        result: Result<HistorySearchResult, String>,
    ) {
        self.apply_history_search_result(base_url, None, history_request(&query), result);
    }

    pub(crate) fn apply_history_request_result(
        &mut self,
        ticket: Ticket,
        base_url: String,
        query: String,
        result: Result<HistorySearchResult, String>,
    ) {
        self.apply_history_search_request_result(ticket, base_url, history_request(&query), result);
    }
}
