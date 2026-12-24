use std::collections::{BTreeMap, BTreeSet};

use siftivra_contract::ApiError;
use siftivra_core::feed::FeedItem;

mod batch_failure;
mod diagnostics;

pub(crate) use batch_failure::{BatchFailure, FeedLoadError};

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
    /// Selected directory aliases for canonical IDs mentioned by the service.
    pub(crate) selected_aliases: BTreeMap<String, BTreeSet<String>>,
    pub(crate) diagnostic_page: usize,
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
            .unwrap_or_else(|| {
                if self.omitted_source_ids.is_empty() {
                    "no source detail".to_owned()
                } else {
                    "service did not provide a reason".to_owned()
                }
            });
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
        let aliases =
            self.selected_aliases
                .iter()
                .next()
                .map_or_else(String::new, |(id, aliases)| {
                    let names = aliases.iter().cloned().collect::<Vec<_>>().join(", ");
                    format!(" · selected as {names} ({id})")
                });
        let retained = if previous_feed_retained {
            " · previous Feed retained"
        } else {
            " · no previous Feed was available"
        };
        format!(
            "Remote degraded · {} partial item(s) · {error}{omitted}{aliases}{retained} · See Source diagnostics",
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
            selected_aliases: BTreeMap::new(),
            diagnostic_page: 0,
        })
    }
}
