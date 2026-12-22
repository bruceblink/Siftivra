use super::*;
use siftivra_crawler::{
    CrawlerHttpResponse, CrawlerOutcome, CrawlerSourceKind, RegistryError, SchedulerError,
    SourceEndpointPolicy, SourcePolicy, SourceRegistry, SourceRightsStatus,
};

const NOW: u64 = 1_700_000_000_000;
const RSS: &[u8] = br#"<rss version="2.0"><channel><item><guid>item-1</guid><title>One</title><link>https://example.test/one</link></item></channel></rss>"#;
const EMPTY_RSS: &[u8] = br#"<rss version="2.0"><channel/></rss>"#;

fn endpoint_url(source_id: &str) -> String {
    format!("https://{source_id}.example.test/feed")
}

fn registry() -> SourceRegistry {
    let mut source = SourcePolicy::new("source-a", "Source A");
    source
        .add_endpoint(SourceEndpointPolicy::new(
            "source-a",
            "rss",
            endpoint_url("source-a"),
            CrawlerSourceKind::Rss,
        ))
        .expect("endpoint policy is valid");
    let mut registry = SourceRegistry::default();
    registry.register(source).expect("source policy is valid");
    registry
        .transition_status("source-a", SourceRightsStatus::Reviewed)
        .expect("review transition is valid");
    registry
        .transition_status("source-a", SourceRightsStatus::Approved)
        .expect("approval transition is valid");
    registry
        .opt_in("source-a", "rss", NOW)
        .expect("endpoint opt-in is valid");
    registry
}

fn response(status: u16, body: &[u8]) -> CrawlerHttpResponse {
    CrawlerHttpResponse::status(status, endpoint_url("source-a"), body)
}

fn runtime() -> CrawlerRuntime {
    CrawlerRuntime::from_registry(registry(), "source-a", "rss", NOW)
        .expect("approved endpoint creates runtime")
}

#[test]
fn runtime_rejects_unapproved_endpoint_at_construction() {
    let mut candidate = SourceRegistry::default();
    let mut source = SourcePolicy::new("source-a", "Source A");
    source
        .add_endpoint(SourceEndpointPolicy::new(
            "source-a",
            "rss",
            endpoint_url("source-a"),
            CrawlerSourceKind::Rss,
        ))
        .expect("endpoint policy is valid");
    candidate.register(source).expect("source policy is valid");
    assert!(matches!(
        CrawlerRuntime::from_registry(candidate, "source-a", "rss", NOW),
        Err(RuntimeError::Scheduler(SchedulerError::Registry(
            RegistryError::RightsNotApproved {
                source_id,
                status: SourceRightsStatus::Candidate,
            }
        ))) if source_id == "source-a"
    ));
}

#[test]
fn run_once_cancel_keeps_previous_state() {
    let mut runtime = runtime();
    runtime.cancel_request(7);
    let outcome = runtime
        .run_once("source-a", "rss", NOW, Some(7), Some("ignored"))
        .expect("cancelled transport response is classified");
    assert_eq!(
        outcome,
        CrawlerOutcome::Unreachable {
            reason: siftivra_crawler::UnreachableReason::Cancelled,
        }
    );
    let state = runtime.state("source-a", "rss").expect("runtime state");
    assert_eq!(state.last_success_at_millis, None);
    assert_eq!(state.cursor, None);
    assert_eq!(state.last_attempt_at_millis, Some(NOW));
}

#[test]
fn finish_success_empty_not_modified_and_http_failure_preserves_contract() {
    let mut runtime = runtime();
    let lease = runtime
        .start("source-a", "rss", NOW)
        .expect("first request starts");
    let outcome = runtime
        .finish(lease, &response(200, RSS), NOW, Some("cursor-1"))
        .expect("success is accepted");
    assert!(matches!(outcome, CrawlerOutcome::Parsed { .. }));
    assert_eq!(
        runtime.state("source-a", "rss").unwrap().cursor.as_deref(),
        Some("cursor-1")
    );

    let next = NOW + 120_000;
    let lease = runtime
        .start("source-a", "rss", next)
        .expect("second request starts");
    let mut not_modified = response(304, &[]);
    not_modified.headers.etag = Some("\"v2\"".to_owned());
    let outcome = runtime
        .finish(lease, &not_modified, next, Some("ignored"))
        .expect("304 is accepted");
    assert!(matches!(outcome, CrawlerOutcome::NotModified { .. }));
    assert_eq!(
        runtime.state("source-a", "rss").unwrap().cursor.as_deref(),
        Some("cursor-1")
    );
    assert_eq!(
        runtime
            .state("source-a", "rss")
            .unwrap()
            .validators
            .etag
            .as_deref(),
        Some("\"v2\"")
    );

    let next = next + 120_000;
    let lease = runtime
        .start("source-a", "rss", next)
        .expect("third request starts");
    let outcome = runtime
        .finish(lease, &response(503, &[]), next, Some("ignored"))
        .expect("503 is classified");
    assert_eq!(
        outcome,
        CrawlerOutcome::Unreachable {
            reason: siftivra_crawler::UnreachableReason::Server { status: 503 },
        }
    );
    assert_eq!(
        runtime.state("source-a", "rss").unwrap().cursor.as_deref(),
        Some("cursor-1")
    );

    let next = next + 120_000;
    let lease = runtime
        .start("source-a", "rss", next)
        .expect("fourth request starts");
    let outcome = runtime
        .finish(lease, &response(200, EMPTY_RSS), next, None)
        .expect("empty response is accepted");
    let CrawlerOutcome::Parsed { batch } = outcome else {
        panic!("expected empty parsed batch");
    };
    assert_eq!(batch.health, siftivra_crawler::CrawlHealth::Empty);
}

#[test]
fn parser_error_does_not_replace_previous_state() {
    let mut runtime = runtime();
    let lease = runtime
        .start("source-a", "rss", NOW)
        .expect("first request starts");
    runtime
        .finish(lease, &response(200, RSS), NOW, Some("cursor-1"))
        .expect("initial response is accepted");
    let next = NOW + 120_000;
    let lease = runtime
        .start("source-a", "rss", next)
        .expect("second request starts");
    let outcome = runtime
        .finish(
            lease,
            &response(200, b"<rss><channel>"),
            next,
            Some("cursor-2"),
        )
        .expect("parser failure is classified");
    assert!(matches!(outcome, CrawlerOutcome::InvalidPayload { .. }));
    let state = runtime.state("source-a", "rss").unwrap();
    assert_eq!(state.cursor.as_deref(), Some("cursor-1"));
    assert_eq!(state.last_success_at_millis, Some(NOW));
}

#[test]
fn transport_error_releases_lease_without_advancing_state() {
    let mut runtime = runtime();
    let lease = runtime
        .start("source-a", "rss", NOW)
        .expect("first request starts");
    let mut accepted = response(200, RSS);
    accepted.headers.etag = Some("bad\nheader".to_owned());
    runtime
        .finish(lease, &accepted, NOW, Some("cursor-1"))
        .expect("fixture response is accepted");

    let next = NOW + 120_000;
    let error = runtime
        .run_once("source-a", "rss", next, None, Some("cursor-2"))
        .expect_err("invalid conditional header must stop before network I/O");
    assert_eq!(
        error,
        RuntimeError::Transport(TransportError::InvalidValidator)
    );
    let state = runtime.state("source-a", "rss").unwrap();
    assert_eq!(state.cursor.as_deref(), Some("cursor-1"));
    assert_eq!(state.last_success_at_millis, Some(NOW));
    assert_eq!(state.last_batch.as_ref().unwrap().items.len(), 1);
}

#[test]
fn revocation_makes_an_existing_lease_stale_before_writeback() {
    let mut runtime = runtime();
    let lease = runtime
        .start("source-a", "rss", NOW)
        .expect("request starts");
    runtime
        .registry_mut()
        .transition_status("source-a", SourceRightsStatus::Revoked)
        .expect("source can be revoked");
    assert!(matches!(
        runtime.finish(lease, &response(200, RSS), NOW, Some("cursor-1")),
        Err(RuntimeError::Scheduler(SchedulerError::Registry(
            RegistryError::RightsRevoked(source)
        ))) if source == "source-a"
    ));
    let state = runtime.state("source-a", "rss").unwrap();
    assert_eq!(state.last_success_at_millis, None);
    assert_eq!(state.cursor, None);
}

#[test]
fn runtime_exposes_transport_error_without_advancing_state() {
    let mut runtime = runtime();
    // A cancelled request is represented as a response. An invalid validator
    // is the structural transport error path and is handled before I/O.
    runtime.cancel_request(9);
    let outcome = runtime
        .run_once("source-a", "rss", NOW, Some(9), None)
        .expect("cancelled request is classified as a response");
    assert!(matches!(
        outcome,
        CrawlerOutcome::Unreachable {
            reason: siftivra_crawler::UnreachableReason::Cancelled
        }
    ));
    assert_eq!(runtime.state("source-a", "rss").unwrap().cursor, None);
}
