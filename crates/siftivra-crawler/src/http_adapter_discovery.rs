//! Shared response checks and the topstories response boundary.

use super::{
    CrawlError, CrawlerEndpoint, CrawlerHttpResponse, CrawlerOutcome, CrawlerSourceKind,
    CrawlerState, ResponseRejection, TransportStatus, UnreachableReason, apply_response,
    endpoint_limits, merge_validators, validate_response_urls,
};

pub(super) fn validate_response_envelope(
    endpoint: &CrawlerEndpoint,
    response: &CrawlerHttpResponse,
) -> Option<CrawlerOutcome> {
    let reason = match response.transport {
        TransportStatus::Complete => None,
        TransportStatus::Timeout => Some(UnreachableReason::Timeout),
        TransportStatus::Cancelled => Some(UnreachableReason::Cancelled),
        TransportStatus::ConnectionFailed => Some(UnreachableReason::ConnectionFailed),
    };
    if let Some(reason) = reason {
        return Some(CrawlerOutcome::Unreachable { reason });
    }
    if let Err(reason) = validate_response_urls(endpoint, response) {
        return Some(CrawlerOutcome::RedirectRejected { reason });
    }
    if response.body.len() > endpoint.request_policy.max_response_bytes {
        return Some(CrawlerOutcome::BodyTooLarge {
            actual: response.body.len(),
            max: endpoint.request_policy.max_response_bytes,
        });
    }
    response
        .status
        .is_none()
        .then_some(CrawlerOutcome::InvalidResponse {
            reason: ResponseRejection::MissingStatus,
        })
}

/// Checks a topstories response and records its successful request metadata.
pub(crate) fn apply_hackernews_story_ids_response(
    endpoint: &CrawlerEndpoint,
    response: &CrawlerHttpResponse,
    state: &mut CrawlerState,
    observed_at_millis: u64,
    previous: Option<&crate::HackerNewsStoryIds>,
) -> Result<crate::HackerNewsStoryIds, Box<CrawlerOutcome>> {
    state.last_attempt_at_millis = Some(observed_at_millis);
    if endpoint.kind != CrawlerSourceKind::HackerNewsTopStories {
        return Err(Box::new(CrawlerOutcome::InvalidPayload {
            error: CrawlError::UnsupportedFormat,
        }));
    }
    if let Some(outcome) = validate_response_envelope(endpoint, response) {
        return Err(Box::new(outcome));
    }
    // Story IDs are cached by the caller, not in CrawlerState::last_batch.
    // Only a supplied accepted ID snapshot can justify new validators on 304.
    if response.status == Some(304) {
        let previous = previous.ok_or_else(|| {
            Box::new(CrawlerOutcome::InvalidResponse {
                reason: ResponseRejection::MissingCachedBatch,
            })
        })?;
        state.validators = merge_validators(&state.validators, &response.headers);
        return Ok(previous.clone());
    }
    if !response
        .status
        .is_some_and(|status| (200..300).contains(&status))
    {
        return Err(Box::new(apply_response(
            endpoint,
            response,
            state,
            observed_at_millis,
            None,
        )));
    }
    let ids = crate::parse_hackernews_story_ids(&response.body, endpoint_limits(endpoint))
        .map_err(|error| Box::new(CrawlerOutcome::InvalidPayload { error }))?;
    state.last_success_at_millis = Some(observed_at_millis);
    state.validators = response.headers.validators();
    Ok(ids)
}
