use siftivra_contract::ApiError;
use siftivra_core::feed::FeedItem;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RemoteErrorDetail {
    pub(crate) code: Option<String>,
    pub(crate) source_id: Option<String>,
    pub(crate) message: String,
}

impl From<ApiError> for RemoteErrorDetail {
    fn from(error: ApiError) -> Self {
        Self {
            code: error.code,
            source_id: error.source_id,
            message: error.message,
        }
    }
}

impl RemoteErrorDetail {
    pub(crate) fn summary(&self) -> String {
        let source = self.source_id.as_deref().unwrap_or("remote service");
        match self.code.as_deref() {
            Some(code) => format!("{source} [{code}]: {}", self.message),
            None => format!("{source}: {}", self.message),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RemoteDegradedState {
    pub(crate) items: Vec<FeedItem>,
    pub(crate) errors: Vec<RemoteErrorDetail>,
    pub(crate) omitted_source_ids: Vec<String>,
}

impl RemoteDegradedState {
    pub(crate) fn label(&self) -> String {
        self.label_with_previous_feed_retained(true)
    }

    pub(crate) fn label_with_previous_feed_retained(&self, previous_feed_retained: bool) -> String {
        let error = self
            .errors
            .first()
            .map(RemoteErrorDetail::summary)
            .unwrap_or_else(|| "no source detail".to_owned());
        let additional_errors = self.errors.len().saturating_sub(1);
        let error = if additional_errors == 0 {
            error
        } else {
            format!("{error} (+{additional_errors} more)")
        };
        let omitted = if self.omitted_source_ids.is_empty() {
            String::new()
        } else {
            format!(" · {} source(s) omitted", self.omitted_source_ids.len())
        };
        let retained = if previous_feed_retained {
            " · previous Feed retained"
        } else {
            " · no previous Feed was available"
        };
        format!(
            "Remote degraded · {} partial item(s) · {error}{omitted}{retained}",
            self.items.len()
        )
    }

    pub(crate) fn legacy_error(&self) -> String {
        let detail = self
            .errors
            .first()
            .map(|error| {
                error
                    .source_id
                    .as_deref()
                    .map(|source_id| format!("{source_id}: {}", error.message))
                    .unwrap_or_else(|| error.message.clone())
            })
            .unwrap_or_else(|| "no source detail".to_owned());
        format!("remote response partial: {detail}")
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum RemoteFeedResult {
    Complete(Vec<FeedItem>),
    Stale(Vec<FeedItem>),
    Degraded(RemoteDegradedState),
}

impl RemoteFeedResult {
    pub(crate) fn from_parts(
        partial: bool,
        stale: bool,
        omitted_source_ids: Vec<String>,
        items: Vec<FeedItem>,
        errors: Vec<ApiError>,
    ) -> Self {
        if !partial && errors.is_empty() {
            if stale && !items.is_empty() {
                return Self::Stale(items);
            }
            return Self::Complete(items);
        }
        Self::Degraded(RemoteDegradedState {
            items,
            errors: errors.into_iter().map(Into::into).collect(),
            omitted_source_ids,
        })
    }
}
