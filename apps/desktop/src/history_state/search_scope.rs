use rune::TextEdit;
use siftivra_api::{ArticleSearchRequest, RequestId, build_article_search_request};

use crate::feed::history_request;
use crate::state::State;

/// Editable History filters. A request captures their values when Search is pressed.
pub(crate) struct HistoryFilters {
    pub(crate) source: TextEdit,
    pub(crate) since: TextEdit,
    pub(crate) limit: TextEdit,
}

impl Default for HistoryFilters {
    fn default() -> Self {
        Self {
            source: TextEdit::new(""),
            since: TextEdit::new(""),
            limit: TextEdit::new("20"),
        }
    }
}

impl HistoryFilters {
    pub(crate) fn focused(&self) -> bool {
        self.source.focused || self.since.focused || self.limit.focused
    }

    fn request(&self, query: &str, base_url: &str) -> Result<ArticleSearchRequest, String> {
        let source = self.source.text.trim();
        let since = self.since.text.trim();
        let limit = self
            .limit
            .text
            .trim()
            .parse::<usize>()
            .map_err(|_| "History limit must be an integer from 1 to 100".to_owned())?;
        let mut request = history_request(query);
        request.source_id = (!source.is_empty()).then(|| source.to_owned());
        request.since = (!since.is_empty()).then(|| serde_json::Value::String(since.to_owned()));
        request.limit = limit;
        // Use the same validation as the HTTP builder before starting any worker.
        build_article_search_request(RequestId::new(3), base_url, &request)
            .map_err(|error| format!("Invalid history search: {error}"))?;
        Ok(request)
    }
}

impl State {
    pub(crate) fn history_request_from_inputs(
        &self,
        query: &str,
        base_url: &str,
    ) -> Result<ArticleSearchRequest, String> {
        self.history_filters.request(query, base_url)
    }

    /// Checks the complete current input and endpoint against the displayed request.
    pub(crate) fn history_scope_matches(
        &self,
        base_url: &str,
        request: &ArticleSearchRequest,
    ) -> bool {
        crate::feed::validate_remote_base_url(&self.remote_base_url.text).as_deref() == Ok(base_url)
            && self
                .history_request_from_inputs(&self.history_query.text, base_url)
                .as_ref()
                == Ok(request)
    }
}
