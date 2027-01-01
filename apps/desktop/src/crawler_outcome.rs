//! Pure mapping from crawler outcomes to the desktop feed boundary.
//!
//! This module does not perform I/O. It validates a parsed crawler batch at
//! the existing contract boundary and reduces it into the same `FeedItem`
//! shape used by the Rune state. Failure outcomes carry the previous feed in a
//! structured degraded result so callers can keep old data visible.

use siftivra_contract::ApiError;
use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, Scope, SourceResult};
use siftivra_crawler::CrawlerOutcome;

use crate::feed::source_items_to_feed;
use crate::remote_feed_result::{RemoteDegradedState, RemoteErrorDetail, RemoteFeedResult};

/// Maps one crawler result into the desktop feed result boundary.
///
/// `observed_at_millis` is used only for the contract response envelope. A
/// missing article publication date remains missing until the existing
/// desktop source mapping applies its documented fallback.
pub(crate) fn outcome_to_feed_result(
    outcome: &CrawlerOutcome,
    previous_items: &[FeedItem],
    observed_at_millis: u64,
) -> Result<RemoteFeedResult, String> {
    match outcome {
        CrawlerOutcome::Parsed { batch } => parsed_batch_to_feed(batch, observed_at_millis),
        CrawlerOutcome::NotModified { .. } => {
            Ok(RemoteFeedResult::Complete(previous_items.to_vec()))
        }
        failure => Ok(retain_after_error(
            previous_items,
            crawler_error_detail(failure),
        )),
    }
}

fn parsed_batch_to_feed(
    batch: &siftivra_crawler::CrawlBatch,
    observed_at_millis: u64,
) -> Result<RemoteFeedResult, String> {
    let source = siftivra_crawler::project_source_response(batch, observed_at_millis)
        .map_err(|error| format!("crawler contract projection failed: {error}"))?;
    source
        .validate()
        .map_err(|error| format!("crawler source contract validation failed: {error:?}"))?;
    let items = source_items_to_feed(source);
    let scope = Scope::from("crawler-runtime");
    let mut reducer = Reducer::default();
    if reducer.apply(scope.clone(), SourceResult::complete(items)) != ApplyOutcome::Applied {
        return Err("crawler feed reducer rejected the validated response".to_owned());
    }
    let items = reducer
        .snapshot(scope)
        .map(|snapshot| snapshot.items().to_vec())
        .ok_or_else(|| "crawler feed reducer produced no snapshot".to_owned())?;
    Ok(RemoteFeedResult::Complete(items))
}

fn retain_after_error(previous_items: &[FeedItem], error: ApiError) -> RemoteFeedResult {
    RemoteFeedResult::Degraded(RemoteDegradedState {
        items: previous_items.to_vec(),
        errors: vec![RemoteErrorDetail::from(error)],
        omitted_source_ids: Vec::new(),
        selected_aliases: Default::default(),
        diagnostic_page: 0,
    })
}

fn crawler_error_detail(outcome: &CrawlerOutcome) -> ApiError {
    let (code, message) = match outcome {
        CrawlerOutcome::Parsed { .. } | CrawlerOutcome::NotModified { .. } => {
            unreachable!("successful crawler outcomes do not become error details")
        }
        CrawlerOutcome::AuthRequired => (
            "CRAWLER_AUTH_REQUIRED",
            "source requires authorization".to_owned(),
        ),
        CrawlerOutcome::Blocked => ("CRAWLER_BLOCKED", "source blocked the request".to_owned()),
        CrawlerOutcome::NotFound => (
            "CRAWLER_NOT_FOUND",
            "crawler endpoint was not found".to_owned(),
        ),
        CrawlerOutcome::RateLimited { retry_after } => (
            "CRAWLER_RATE_LIMITED",
            format!("source rate limited the request; retry_after={retry_after:?}"),
        ),
        CrawlerOutcome::Unreachable { reason } => (
            "CRAWLER_UNREACHABLE",
            format!("crawler source is unreachable: {reason:?}"),
        ),
        CrawlerOutcome::InvalidPayload { error } => ("CRAWLER_INVALID_PAYLOAD", error.to_string()),
        CrawlerOutcome::BodyTooLarge { actual, max } => (
            "CRAWLER_BODY_TOO_LARGE",
            format!("response body has {actual} bytes; maximum is {max}"),
        ),
        CrawlerOutcome::RedirectRejected { reason } => (
            "CRAWLER_REDIRECT_REJECTED",
            format!("redirect rejected: {reason:?}"),
        ),
        CrawlerOutcome::InvalidResponse {
            reason: siftivra_crawler::ResponseRejection::MissingCachedBatch,
        } => (
            "CRAWLER_NOT_MODIFIED_WITHOUT_SNAPSHOT",
            "No previous snapshot exists for this source".to_owned(),
        ),
        CrawlerOutcome::InvalidResponse { reason } => (
            "CRAWLER_INVALID_RESPONSE",
            format!("invalid crawler response: {reason:?}"),
        ),
        CrawlerOutcome::UnexpectedStatus { status } => (
            "CRAWLER_UNEXPECTED_STATUS",
            format!("unexpected crawler HTTP status: {status}"),
        ),
    };
    ApiError {
        code: Some(code.to_owned()),
        source_id: None,
        message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed::FeedStatus;
    use crate::state::State;
    use siftivra_crawler::{
        CrawlLimits, RedirectRejection, ResponseRejection, UnreachableReason, parse_feed,
    };

    const OBSERVED_AT: u64 = 1_797_735_600_000;
    const RSS: &[u8] = br#"<rss version="2.0"><channel><item><guid>one</guid><title>One</title><link>https://example.test/one</link></item></channel></rss>"#;
    const EMPTY_RSS: &[u8] = br#"<rss version="2.0"><channel/></rss>"#;

    fn previous_item() -> FeedItem {
        FeedItem::new(
            "previous",
            "Previous item",
            "https://example.test/previous",
            "2026-12-20T00:00:00Z",
            "previous-source",
        )
    }

    fn parsed(input: &[u8]) -> CrawlerOutcome {
        CrawlerOutcome::Parsed {
            batch: parse_feed("fixture-source", input, CrawlLimits::default())
                .expect("fixture RSS should parse"),
        }
    }

    #[test]
    fn parsed_success_and_empty_replace_the_feed() {
        let previous = vec![previous_item()];
        let success = outcome_to_feed_result(&parsed(RSS), &previous, OBSERVED_AT)
            .expect("parsed response should map");
        let RemoteFeedResult::Complete(items) = success else {
            panic!("expected complete result");
        };
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "one");
        assert!(items[0].source_ids.contains("fixture-source"));

        let empty = outcome_to_feed_result(&parsed(EMPTY_RSS), &previous, OBSERVED_AT)
            .expect("empty response should map");
        assert_eq!(empty, RemoteFeedResult::Complete(Vec::new()));
    }

    #[test]
    fn not_modified_keeps_previous_items() {
        let previous = vec![previous_item()];
        let result = outcome_to_feed_result(
            &CrawlerOutcome::NotModified {
                retained_batch: None,
            },
            &previous,
            OBSERVED_AT,
        )
        .expect("304 should map");
        assert_eq!(result, RemoteFeedResult::Complete(previous));
    }

    #[test]
    fn only_missing_cached_batch_reports_an_orphaned_304() {
        for (reason, expected) in [
            (
                ResponseRejection::MissingCachedBatch,
                "CRAWLER_NOT_MODIFIED_WITHOUT_SNAPSHOT",
            ),
            (ResponseRejection::MissingStatus, "CRAWLER_INVALID_RESPONSE"),
            (
                ResponseRejection::CursorTooLarge,
                "CRAWLER_INVALID_RESPONSE",
            ),
        ] {
            let error = crawler_error_detail(&CrawlerOutcome::InvalidResponse { reason });
            assert_eq!(error.code.as_deref(), Some(expected));
        }
    }

    #[test]
    fn failures_return_structured_degraded_results_with_old_items() {
        let previous = vec![previous_item()];
        let outcomes = [
            CrawlerOutcome::AuthRequired,
            CrawlerOutcome::Blocked,
            CrawlerOutcome::NotFound,
            CrawlerOutcome::RateLimited { retry_after: None },
            CrawlerOutcome::Unreachable {
                reason: UnreachableReason::Cancelled,
            },
            CrawlerOutcome::BodyTooLarge { actual: 5, max: 4 },
            CrawlerOutcome::RedirectRejected {
                reason: RedirectRejection::PrivateHost,
            },
            CrawlerOutcome::InvalidResponse {
                reason: ResponseRejection::MissingStatus,
            },
            CrawlerOutcome::UnexpectedStatus { status: 503 },
        ];
        for outcome in outcomes {
            let RemoteFeedResult::Degraded(degraded) =
                outcome_to_feed_result(&outcome, &previous, OBSERVED_AT)
                    .expect("failure should map")
            else {
                panic!("failure must retain the previous feed");
            };
            assert_eq!(degraded.items, previous);
            assert!(
                degraded.errors[0]
                    .code
                    .as_deref()
                    .is_some_and(|code| code.starts_with("CRAWLER_"))
            );
        }
    }

    #[test]
    fn invalid_contract_rows_fail_before_feed_mapping() {
        let mut batch = parse_feed("fixture-source", RSS, CrawlLimits::default())
            .expect("fixture RSS should parse");
        batch.items[0].item.url = "javascript:alert(1)".to_owned();
        let outcome = CrawlerOutcome::Parsed { batch };
        let error = outcome_to_feed_result(&outcome, &[previous_item()], OBSERVED_AT)
            .expect_err("unsafe URL must fail contract validation");
        assert!(error.contains("crawler source contract validation failed"));
    }

    #[test]
    fn degraded_result_applied_to_state_keeps_previous_feed() {
        let previous = vec![previous_item()];
        let mut state = State {
            feed_items: previous.clone(),
            ..State::default()
        };
        let result = outcome_to_feed_result(
            &CrawlerOutcome::Unreachable {
                reason: UnreachableReason::Server { status: 503 },
            },
            &previous,
            OBSERVED_AT,
        )
        .expect("unreachable outcome should map");
        state.apply_remote_result(Ok(result));
        assert_eq!(state.feed_items, previous);
        assert!(matches!(state.status, FeedStatus::RemoteDegraded(_)));
    }
}
