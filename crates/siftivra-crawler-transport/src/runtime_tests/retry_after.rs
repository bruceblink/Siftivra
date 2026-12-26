//! End-to-end scheduling checks using an injected read-only transport.

use super::*;
use std::time::{Duration, Instant};

fn throttled(status: u16, retry_after: &str) -> CrawlerHttpResponse {
    let mut response = response(status, &[]);
    response.headers.retry_after = Some(retry_after.to_owned());
    response
}

fn accepted() -> CrawlerHttpResponse {
    let mut response = response(200, RSS);
    response.headers.etag = Some("\"version-1\"".to_owned());
    response.headers.last_modified = Some("Tue, 14 Nov 2023 22:13:20 GMT".to_owned());
    response
}

fn injected_runtime(getter: Arc<dyn CrawlerGet>) -> CrawlerRuntime {
    CrawlerRuntime::from_registry_with_getter(registry(), "source-a", "rss", NOW, getter)
        .expect("approved synthetic endpoint creates a runtime")
}

fn assert_retry_cycle(status: u16, hint: &str, date_deadline: Option<u64>) {
    let getter = Arc::new(FixtureGet::new([
        Ok(accepted()),
        Ok(throttled(status, hint)),
        Ok(response(304, &[])),
    ]));
    let mut runtime = injected_runtime(getter.clone());
    let first = runtime
        .run_once("source-a", "rss", NOW, Some(1), Some("cursor-1"))
        .expect("initial request succeeds");
    assert!(matches!(first, CrawlerOutcome::Parsed { .. }));
    let previous = runtime.state("source-a", "rss").unwrap().clone();

    let attempted_at = NOW + 120_000;
    let outcome = runtime
        .run_once("source-a", "rss", attempted_at, Some(2), Some("cursor-2"))
        .expect("throttled response is classified");
    match status {
        429 => assert!(matches!(outcome, CrawlerOutcome::RateLimited { .. })),
        503 => assert!(matches!(
            outcome,
            CrawlerOutcome::Unreachable {
                reason: siftivra_crawler::UnreachableReason::Server { status: 503 }
            }
        )),
        _ => unreachable!(),
    }

    let state = runtime.state("source-a", "rss").unwrap();
    assert_eq!(state.last_batch, previous.last_batch);
    assert_eq!(
        state.last_success_at_millis,
        previous.last_success_at_millis
    );
    assert_eq!(state.cursor, previous.cursor);
    assert_eq!(state.validators, previous.validators);
    let due = runtime.next_allowed_at_millis("source-a", "rss").unwrap();
    if let Some(expected) = date_deadline {
        assert_eq!(due, expected);
    } else {
        assert!(due >= attempted_at + 600_000);
    }
    assert_eq!(
        runtime.run_once("source-a", "rss", due - 1, Some(3), None),
        Err(RuntimeError::Scheduler(SchedulerError::NotDue {
            next_allowed_at_millis: due,
        }))
    );
    assert_eq!(getter.calls().len(), 2);

    let restored = runtime
        .run_once("source-a", "rss", due, Some(4), None)
        .expect("manual retry at the boundary succeeds");
    assert_eq!(
        restored,
        CrawlerOutcome::NotModified {
            retained_batch: previous.last_batch.clone(),
        }
    );
    let calls = getter.calls();
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[1].validators, previous.validators);
    assert_eq!(calls[2].validators, previous.validators);
    assert_eq!(calls[2].request_id, Some(4));
    assert_eq!(
        runtime.state("source-a", "rss").unwrap().cursor,
        previous.cursor
    );
}

#[test]
fn seconds_delay_blocks_requests_and_preserves_conditional_state() {
    assert_retry_cycle(429, "600", None);
}

#[test]
fn http_date_blocks_requests_until_the_specified_time() {
    assert_retry_cycle(503, "Tue, 14 Nov 2023 22:23:20 GMT", Some(NOW + 600_000));
}

#[derive(Debug)]
struct DelayedGet(Arc<FixtureGet>);

impl CrawlerGet for DelayedGet {
    fn get(
        &self,
        request_id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        if request_id == Some(2) {
            std::thread::sleep(Duration::from_millis(30));
        }
        self.0.get(request_id, endpoint, validators)
    }

    fn cancel(&self, request_id: CrawlerRequestId) {
        self.0.cancel(request_id);
    }

    fn fence(&self, request_id: CrawlerRequestId) {
        self.0.fence(request_id);
    }
}

#[test]
fn relative_wait_starts_after_the_transport_returns() {
    let getter = Arc::new(FixtureGet::new([Ok(throttled(503, "600"))]));
    let mut runtime = injected_runtime(Arc::new(DelayedGet(getter.clone())));
    let elapsed_start = Instant::now();
    runtime
        .run_once("source-a", "rss", NOW, Some(2), None)
        .expect("throttled response is classified");
    assert!(elapsed_start.elapsed() >= Duration::from_millis(30));
    let due = runtime.next_allowed_at_millis("source-a", "rss").unwrap();
    assert!(due >= NOW + 600_030);
    assert_eq!(getter.calls().len(), 1);
}

#[test]
fn receipt_timestamp_rounds_up_and_saturates() {
    assert_eq!(runtime::receipt_time(NOW, Duration::ZERO), NOW);
    assert_eq!(runtime::receipt_time(NOW, Duration::from_nanos(1)), NOW + 1);
    assert_eq!(
        runtime::receipt_time(NOW, Duration::from_millis(2)),
        NOW + 2
    );
    assert_eq!(
        runtime::receipt_time(u64::MAX - 1, Duration::from_secs(1)),
        u64::MAX
    );
    assert_eq!(runtime::receipt_time(NOW, Duration::MAX), u64::MAX);
}

#[test]
fn native_retry_header_requires_one_bounded_value() {
    let mut response = ureq::http::Response::builder()
        .status(429)
        .header("Retry-After", "600")
        .body(ureq::Body::builder().data(Vec::new()))
        .unwrap();
    assert_eq!(
        unique_bounded_header(&response, "retry-after").as_deref(),
        Some("600")
    );
    response
        .headers_mut()
        .append("retry-after", "120".parse().unwrap());
    assert_eq!(unique_bounded_header(&response, "retry-after"), None);
    response.headers_mut().remove("retry-after");
    assert_eq!(unique_bounded_header(&response, "retry-after"), None);
    response.headers_mut().insert(
        "retry-after",
        "1".repeat(MAX_HEADER_VALUE_UTF16 + 1).parse().unwrap(),
    );
    assert_eq!(unique_bounded_header(&response, "retry-after"), None);
}
