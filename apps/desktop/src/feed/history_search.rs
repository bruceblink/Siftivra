use siftivra_api::{
    ArticleSearchRequest, DecodeError, HistoryClient, HistoryClientError, ResponseError,
    TransportError, UreqTransport,
};
use siftivra_contract::{ArticleSearchResponse, ArticleSearchStatus, HistoryValidationError};
use siftivra_core::feed::Scope;

#[cfg(test)]
use siftivra_core::feed::FeedItem;

use crate::feed::{HistorySearchResult, HistorySnapshotWrite, reduce_items};
use crate::history_event::history_items_with_events;
use crate::state::REMOTE_HISTORY_REQUEST_ID;

#[cfg(test)]
pub(crate) fn load_remote_history(base_url: &str, query: &str) -> Result<Vec<FeedItem>, String> {
    load_remote_history_snapshot(base_url, query).map(|result| result.items)
}

pub(crate) fn history_request(query: &str) -> ArticleSearchRequest {
    ArticleSearchRequest {
        query: query.trim().to_owned(),
        source_id: None,
        since: None,
        limit: 20,
    }
}

/// Loads an explicitly requested History page. Mixed rows remain visible with
/// a diagnostic, while their incomplete response is excluded from the cache.
#[cfg(test)]
pub(crate) fn load_remote_history_snapshot(
    base_url: &str,
    query: &str,
) -> Result<HistorySearchResult, String> {
    let mut transport = UreqTransport::new();
    load_remote_history_snapshot_with_transport(base_url, &history_request(query), &mut transport)
}

pub(crate) fn load_remote_history_snapshot_with_transport(
    base_url: &str,
    request: &ArticleSearchRequest,
    transport: &mut UreqTransport,
) -> Result<HistorySearchResult, String> {
    let mut client = HistoryClient::new(base_url, transport.clone())
        .map_err(|error| format!("history client setup failed: {error}"))?;
    let page = client
        .search_page(REMOTE_HISTORY_REQUEST_ID, request)
        .map_err(history_search_error)?;
    let dropped_rows = page.dropped_item_count;
    let response = page.response;
    let snapshot = if dropped_rows == 0 {
        Some(
            serde_json::to_vec(&response)
                .map_err(|_| "history response serialization failed".to_owned())?,
        )
    } else {
        None
    };
    let fetched_at_ms = response.meta.generated_at as i64;
    let (items, event_ids) = history_items_with_events(response.data.items);
    reduce_items(Scope::from("remote-history"), items, "remote history").map(|items| {
        HistorySearchResult {
            event_ids,
            search_mode: Some(response.data.search_mode),
            snapshot: snapshot.map(|payload| HistorySnapshotWrite {
                location: base_url.trim_end_matches('/').into(),
                request: request.clone(),
                payload,
                fetched_at_ms,
            }),
            items,
            dropped_rows,
        }
    })
}

fn history_search_error(error: HistoryClientError) -> String {
    match error {
        HistoryClientError::Decode(DecodeError::HistoryContractViolation {
            error: HistoryValidationError::SearchUnavailable,
            ..
        }) => "history index is unavailable (search mode: unavailable)".to_owned(),
        HistoryClientError::Transport(TransportError::Response(
            retry @ ResponseError::RetryAfter { .. },
        )) => format!("history request deferred: {retry}"),
        error => format!("history request failed: {error}"),
    }
}

pub(crate) fn history_result_from_payload(
    request: &ArticleSearchRequest,
    payload: &[u8],
) -> Result<HistorySearchResult, String> {
    let response = serde_json::from_slice::<ArticleSearchResponse>(payload)
        .map_err(|_| "persisted history payload is invalid JSON".to_owned())?;
    response
        .validate(request)
        .map_err(|_| "persisted history payload failed contract validation".to_owned())?;
    if response.data.status == ArticleSearchStatus::Unavailable {
        return Err("persisted history index is unavailable".into());
    }
    let (items, event_ids) = history_items_with_events(response.data.items);
    reduce_items(
        Scope::from("remote-history"),
        items,
        "persisted remote history",
    )
    .map(|items| HistorySearchResult {
        items,
        search_mode: Some(response.data.search_mode),
        event_ids,
        snapshot: None,
        dropped_rows: 0,
    })
}
