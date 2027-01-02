use super::*;
use siftivra_crawler::{
    CrawlerEndpoint, CrawlerHttpResponse, CrawlerOutcome, CrawlerRequestPolicy, CrawlerSourceKind,
    RegistryError, ResponseValidators, SchedulerError, SourceEndpointPolicy, SourcePolicy,
    SourceRegistry, SourceRightsStatus,
};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

mod failure_backoff;
mod preview_handoff;
mod retry_after;

const NOW: u64 = 1_700_000_000_000;
const RSS: &[u8] = br#"<rss version="2.0"><channel><item><guid>item-1</guid><title>One</title><link>https://example.test/one</link></item></channel></rss>"#;
const EMPTY_RSS: &[u8] = br#"<rss version="2.0"><channel/></rss>"#;

fn endpoint_url(source_id: &str) -> String {
    format!("https://{source_id}.example.test/feed")
}

fn registry() -> SourceRegistry {
    registry_with_expiry(None)
}

fn registry_with_expiry(expiry: Option<u64>) -> SourceRegistry {
    let mut source = SourcePolicy::new("source-a", "Source A");
    source
        .add_endpoint(SourceEndpointPolicy::new(
            "source-a",
            "rss",
            endpoint_url("source-a"),
            CrawlerSourceKind::Rss,
        ))
        .expect("endpoint policy is valid");
    source.set_review_expires_at_millis(expiry);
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

#[derive(Clone, Debug, Eq, PartialEq)]
struct GetCall {
    request_id: Option<CrawlerRequestId>,
    url: String,
    validators: ResponseValidators,
}

#[derive(Debug)]
struct FixtureGet {
    calls: Mutex<Vec<GetCall>>,
    responses: Mutex<VecDeque<Result<CrawlerHttpResponse, TransportError>>>,
}

impl FixtureGet {
    fn new(
        responses: impl IntoIterator<Item = Result<CrawlerHttpResponse, TransportError>>,
    ) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            responses: Mutex::new(responses.into_iter().collect()),
        }
    }

    fn calls(&self) -> Vec<GetCall> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl CrawlerGet for FixtureGet {
    fn get(
        &self,
        request_id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(GetCall {
                request_id,
                url: endpoint.url.clone(),
                validators: validators.clone(),
            });
        self.responses
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
            .unwrap_or(Err(TransportError::InvalidUrl))
    }

    fn cancel(&self, _request_id: CrawlerRequestId) {}

    fn fence(&self, _request_id: CrawlerRequestId) {}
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
        CrawlerRuntime::from_registry(candidate.clone(), "source-a", "rss", NOW),
        Err(RuntimeError::Scheduler(SchedulerError::Registry(
            RegistryError::RightsNotApproved {
                source_id,
                status: SourceRightsStatus::Candidate,
            }
        ))) if source_id == "source-a"
    ));
    let getter = Arc::new(FixtureGet::new([]));
    let getter_port: Arc<dyn CrawlerGet> = getter.clone();
    assert!(matches!(
        CrawlerRuntime::from_registry_with_getter(
            candidate,
            "source-a",
            "rss",
            NOW,
            getter_port
        ),
        Err(RuntimeError::Scheduler(SchedulerError::Registry(
            RegistryError::RightsNotApproved {
                source_id,
                status: SourceRightsStatus::Candidate,
            }
        ))) if source_id == "source-a"
    ));
    assert!(getter.calls().is_empty());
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
fn injected_get_runs_the_bounded_rss_path_and_keeps_previous_state_on_failure() {
    let mut success = response(200, RSS);
    success.headers.etag = Some("\"version-1\"".to_owned());
    let getter = Arc::new(FixtureGet::new([Ok(success), Ok(response(503, &[]))]));
    let getter_port: Arc<dyn CrawlerGet> = getter.clone();
    let mut runtime =
        CrawlerRuntime::from_registry_with_getter(registry(), "source-a", "rss", NOW, getter_port)
            .expect("approved synthetic endpoint creates the injected runtime");

    let first = runtime
        .run_once("source-a", "rss", NOW, Some(41), Some("cursor-1"))
        .expect("bounded mock GET should complete");
    assert!(matches!(first, CrawlerOutcome::Parsed { .. }));
    let state = runtime.state("source-a", "rss").expect("runtime state");
    assert_eq!(state.cursor.as_deref(), Some("cursor-1"));
    assert_eq!(state.last_success_at_millis, Some(NOW));
    assert_eq!(state.last_batch.as_ref().unwrap().items.len(), 1);

    let second = runtime
        .run_once("source-a", "rss", NOW + 120_000, Some(42), Some("cursor-2"))
        .expect("HTTP failure is classified as a crawler result");
    assert_eq!(
        second,
        CrawlerOutcome::Unreachable {
            reason: siftivra_crawler::UnreachableReason::Server { status: 503 },
        }
    );
    let state = runtime.state("source-a", "rss").expect("runtime state");
    assert_eq!(state.cursor.as_deref(), Some("cursor-1"));
    assert_eq!(state.last_success_at_millis, Some(NOW));
    assert_eq!(state.last_batch.as_ref().unwrap().items.len(), 1);

    let calls = getter.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].request_id, Some(41));
    assert_eq!(calls[0].url, endpoint_url("source-a"));
    assert_eq!(calls[0].validators, ResponseValidators::default());
    assert_eq!(calls[1].request_id, Some(42));
    assert_eq!(calls[1].url, endpoint_url("source-a"));
    assert_eq!(calls[1].validators.etag.as_deref(), Some("\"version-1\""));
}

#[test]
fn injected_response_still_obeys_endpoint_body_limit() {
    let mut source = SourcePolicy::new("source-a", "Source A");
    source
        .add_endpoint(
            SourceEndpointPolicy::new(
                "source-a",
                "rss",
                endpoint_url("source-a"),
                CrawlerSourceKind::Rss,
            )
            .with_request_policy(CrawlerRequestPolicy {
                max_response_bytes: 4,
                ..CrawlerRequestPolicy::default()
            }),
        )
        .expect("limited endpoint policy is valid");
    let mut limited_registry = SourceRegistry::default();
    limited_registry
        .register(source)
        .expect("limited source policy is valid");
    limited_registry
        .transition_status("source-a", SourceRightsStatus::Reviewed)
        .expect("review transition is valid");
    limited_registry
        .transition_status("source-a", SourceRightsStatus::Approved)
        .expect("approval transition is valid");
    limited_registry
        .opt_in("source-a", "rss", NOW)
        .expect("endpoint opt-in is valid");

    let getter = Arc::new(FixtureGet::new([Ok(response(200, b"12345"))]));
    let getter_port: Arc<dyn CrawlerGet> = getter.clone();
    let mut runtime = CrawlerRuntime::from_registry_with_getter(
        limited_registry,
        "source-a",
        "rss",
        NOW,
        getter_port,
    )
    .expect("approved limited endpoint creates runtime");
    let outcome = runtime
        .run_once("source-a", "rss", NOW, None, Some("too-large"))
        .expect("oversized mock response is classified as crawler output");

    assert_eq!(outcome, CrawlerOutcome::BodyTooLarge { actual: 5, max: 4 });
    let state = runtime.state("source-a", "rss").expect("runtime state");
    assert_eq!(state.cursor, None);
    assert_eq!(state.last_success_at_millis, None);
    assert_eq!(state.last_batch, None);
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

mod loopback_refresh;

#[test]
fn native_preview_checks_rights_before_consuming_cancellation() {
    let mut sources = registry();
    sources.opt_out("source-a", "rss").unwrap();
    let transport = CrawlerTransport::new();
    transport.cancel(12);
    let mut revoked = sources.clone();
    revoked
        .transition_status("source-a", SourceRightsStatus::Revoked)
        .unwrap();
    assert!(matches!(
        transport.preview_feed_once(12, &revoked, "source-a", "rss", NOW),
        Err(RuntimeError::Scheduler(SchedulerError::Registry(
            RegistryError::RightsRevoked(_)
        )))
    ));
    assert!(matches!(
        transport.preview_feed_once(12, &sources, "source-a", "rss", NOW),
        Ok(CrawlerOutcome::Unreachable {
            reason: siftivra_crawler::UnreachableReason::Cancelled
        })
    ));
    assert!(matches!(
        sources.endpoint_for_schedule("source-a", "rss", NOW),
        Err(RegistryError::NotOptedIn { .. })
    ));
}

#[test]
fn rejected_preview_preserves_transport_error_and_subscription() {
    let sources = registry();
    let before = sources.subscription_state("source-a", "rss");
    let result = sources.try_preview_feed_once("source-a", "rss", NOW, |_, policy| {
        Err(RuntimeError::Transport(TransportError::BodyTooLarge {
            max: policy.max_response_bytes,
        }))
    });
    assert_eq!(
        result,
        Err(RuntimeError::Transport(TransportError::BodyTooLarge {
            max: CrawlerRequestPolicy::default().max_response_bytes
        }))
    );
    assert_eq!(sources.subscription_state("source-a", "rss"), before);
}

#[test]
fn confirmation_requires_parsed_feed_and_unchanged_source() {
    let mut sources = registry();
    sources.opt_out("source-a", "rss").unwrap();
    let preview = |status| {
        FeedPreview::read(&sources, "source-a", "rss", NOW, |_, _| {
            Ok(response(status, EMPTY_RSS))
        })
        .unwrap()
    };
    let mut current = sources.clone();
    assert_eq!(
        preview(403).confirm(&mut current, NOW),
        Err(ConfirmationError::NotParsed)
    );
    assert_eq!(current, sources);
    let parsed = preview(200);
    assert!(matches!(parsed.outcome(), CrawlerOutcome::Parsed { .. }));
    assert!(
        current
            .endpoint_for_schedule("source-a", "rss", NOW)
            .is_err()
    );
    parsed.confirm(&mut current, NOW).unwrap();
    current
        .endpoint_for_schedule("source-a", "rss", NOW)
        .unwrap();
    assert_eq!(
        preview(200).confirm(&mut current, NOW),
        Err(ConfirmationError::Changed)
    );
    current
        .transition_status("source-a", SourceRightsStatus::Revoked)
        .unwrap();
    let before = current.clone();
    assert_eq!(
        preview(200).confirm(&mut current, NOW),
        Err(ConfirmationError::Changed)
    );
    assert_eq!(current, before);
}

#[test]
fn confirmation_rechecks_expiry_at_the_exact_boundary() {
    let mut sources = registry_with_expiry(Some(NOW + 1));
    sources.opt_out("source-a", "rss").unwrap();
    let before = sources.clone();
    let preview = FeedPreview::read(&sources, "source-a", "rss", NOW, |_, _| {
        Ok(response(200, EMPTY_RSS))
    })
    .unwrap();
    assert_eq!(
        preview.confirm(&mut sources, NOW + 1),
        Err(ConfirmationError::Policy(RegistryError::RightsExpired(
            "source-a".into()
        )))
    );
    assert_eq!(sources, before);
}

#[test]
fn stale_preview_cannot_displace_or_confirm_another_profiles_feed() {
    let mut sources = registry();
    sources.opt_out("source-a", "rss").unwrap();
    let before = sources.clone();
    let read = || {
        FeedPreview::read(&before, "source-a", "rss", NOW, |_, _| {
            Ok(response(200, EMPTY_RSS))
        })
    };
    let mut slot = PreviewSlot::default();
    let cancelled = slot.begin().run(read);
    slot.clear();
    assert!(slot.accept(cancelled).is_none());
    let old = slot.begin().run(read);
    let stale_error = slot.begin().run(|| {
        Err(RuntimeError::Transport(TransportError::BodyTooLarge {
            max: 1,
        }))
    });
    let current = slot.begin().run(read);
    assert!(slot.accept(stale_error).is_none());
    let other = PreviewSlot::default().begin().run(read);
    assert!(slot.accept(other).is_none());
    slot.accept(current).unwrap().unwrap();
    assert!(slot.accept(old).is_none());
    assert!(matches!(
        slot.outcome(),
        Some(CrawlerOutcome::Parsed { .. })
    ));
    slot.clear();
    assert!(slot.confirm(&mut sources, NOW).is_none());
    assert_eq!(sources, before);
    let good = slot.begin().run(read);
    slot.accept(good).unwrap().unwrap();
    let failed = slot.begin().run(|| {
        Err(RuntimeError::Transport(TransportError::BodyTooLarge {
            max: 1,
        }))
    });
    assert!(slot.outcome().is_none());
    assert!(slot.accept(failed).unwrap().is_err());
    assert!(slot.confirm(&mut sources, NOW).is_none());
    assert_eq!(sources, before);
    let good = slot.begin().run(read);
    slot.accept(good).unwrap().unwrap();
    slot.confirm(&mut sources, NOW).unwrap().unwrap();
    assert!(slot.confirm(&mut sources, NOW).is_none());
    sources
        .endpoint_for_schedule("source-a", "rss", NOW)
        .unwrap();
}

#[test]
fn cleared_native_preview_finishes_without_subscribing() {
    let mut sources = registry();
    sources.opt_out("source-a", "rss").unwrap();
    let mut slot = PreviewSlot::default();
    let request = slot.begin_native(39);
    slot.clear();
    let reply = std::thread::scope(|scope| {
        scope
            .spawn(|| request.read(&sources, "source-a", "rss", NOW))
            .join()
            .unwrap()
    });
    assert!(slot.accept(reply).is_none());
    assert!(slot.confirm(&mut sources, NOW).is_none());
    assert!(matches!(
        sources.endpoint_for_schedule("source-a", "rss", NOW),
        Err(RegistryError::NotOptedIn { .. })
    ));
}
