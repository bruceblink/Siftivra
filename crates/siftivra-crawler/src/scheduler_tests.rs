use super::*;

mod evidence;
mod failure_backoff;
mod retry_after;

const NOW: u64 = 1_700_000_000_000;
const RSS: &[u8] = br#"<rss version="2.0"><channel><item><guid>item-1</guid><title>One</title><link>https://example.test/one</link></item></channel></rss>"#;
const EMPTY_RSS: &[u8] = br#"<rss version="2.0"><channel/></rss>"#;

fn endpoint_url(source_id: &str, endpoint_id: &str) -> String {
    format!("https://{source_id}.example.test/feed/{endpoint_id}")
}

fn endpoint_policy(source_id: &str, endpoint_id: &str) -> SourceEndpointPolicy {
    SourceEndpointPolicy::new(
        source_id,
        endpoint_id,
        endpoint_url(source_id, endpoint_id),
        CrawlerSourceKind::Rss,
    )
}

fn registry(source_ids: &[&str], opt_in: &[&str]) -> SourceRegistry {
    let mut registry = SourceRegistry::default();
    for source_id in source_ids {
        let mut source = SourcePolicy::new(*source_id, format!("Source {source_id}"));
        source
            .add_endpoint(endpoint_policy(source_id, "rss"))
            .expect("endpoint policy is valid");
        registry.register(source).expect("source policy is valid");
        registry
            .transition_status(source_id, SourceRightsStatus::Reviewed)
            .expect("review transition is valid");
        registry
            .transition_status(source_id, SourceRightsStatus::Approved)
            .expect("approval transition is valid");
    }
    for source_id in opt_in {
        registry
            .opt_in(source_id, "rss", NOW)
            .expect("endpoint opt-in is valid");
    }
    registry
}

fn response(source_id: &str, body: &[u8]) -> CrawlerHttpResponse {
    CrawlerHttpResponse::ok(endpoint_url(source_id, "rss"), body)
}

#[test]
fn first_start_success_and_min_interval_are_bounded() {
    let registry = registry(&["source-a"], &["source-a"]);
    let mut scheduler = CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW)
        .expect("opted-in endpoint enters scheduler");

    let lease = scheduler
        .try_start(&registry, "source-a", "rss", NOW)
        .expect("first request is due");
    assert_eq!(lease.endpoint().source_id, "source-a");
    assert_eq!(lease.cursor(), None);
    let outcome = scheduler
        .finish(
            &registry,
            lease,
            &response("source-a", RSS),
            NOW,
            Some("cursor-1"),
        )
        .expect("finish accepts response");
    assert!(matches!(outcome, CrawlerOutcome::Parsed { .. }));
    assert_eq!(
        scheduler
            .state("source-a", "rss")
            .unwrap()
            .cursor
            .as_deref(),
        Some("cursor-1")
    );
    let next = NOW + 120_000;
    assert_eq!(
        scheduler.next_allowed_at_millis("source-a", "rss"),
        Some(next)
    );
    assert_eq!(
        scheduler.try_start(&registry, "source-a", "rss", next - 1),
        Err(SchedulerError::NotDue {
            next_allowed_at_millis: next
        })
    );
    scheduler
        .try_start(&registry, "source-a", "rss", next)
        .expect("endpoint is due at the reserved boundary");
}

#[test]
fn one_in_flight_request_and_cancel_release_are_enforced() {
    let registry = registry(&["source-a"], &["source-a"]);
    let mut scheduler = CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW)
        .expect("opted-in endpoint enters scheduler");
    let lease = scheduler
        .try_start(&registry, "source-a", "rss", NOW)
        .expect("first request is due");
    assert_eq!(
        scheduler.try_start(&registry, "source-a", "rss", NOW),
        Err(SchedulerError::InFlight)
    );
    scheduler
        .cancel(lease.clone(), NOW)
        .expect("cancel releases in-flight state");
    assert_eq!(
        scheduler.finish(
            &registry,
            lease,
            &response("source-a", RSS),
            NOW,
            Some("late")
        ),
        Err(SchedulerError::StaleLease)
    );
    assert_eq!(
        scheduler.try_start(&registry, "source-a", "rss", NOW),
        Err(SchedulerError::NotDue {
            next_allowed_at_millis: NOW + 120_000
        })
    );
}

#[test]
fn empty_and_not_modified_keep_the_state_contract() {
    let registry = registry(&["source-a"], &["source-a"]);
    let mut scheduler = CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW)
        .expect("opted-in endpoint enters scheduler");
    let lease = scheduler
        .try_start(&registry, "source-a", "rss", NOW)
        .expect("first request is due");
    let first = scheduler
        .finish(
            &registry,
            lease,
            &response("source-a", RSS),
            NOW,
            Some("cursor-1"),
        )
        .expect("first response is accepted");
    assert!(matches!(first, CrawlerOutcome::Parsed { .. }));
    let next = NOW + 120_000;
    let lease = scheduler
        .try_start(&registry, "source-a", "rss", next)
        .expect("second request is due");
    let mut not_modified =
        CrawlerHttpResponse::status(304, endpoint_url("source-a", "rss"), Vec::new());
    not_modified.headers.etag = Some("\"v2\"".to_owned());
    let outcome = scheduler
        .finish(&registry, lease, &not_modified, next, Some("ignored"))
        .expect("304 is accepted");
    assert!(matches!(outcome, CrawlerOutcome::NotModified { .. }));
    let state = scheduler.state("source-a", "rss").unwrap();
    assert_eq!(state.cursor.as_deref(), Some("cursor-1"));
    assert_eq!(state.last_success_at_millis, Some(NOW));
    assert_eq!(state.validators.etag.as_deref(), Some("\"v2\""));

    let next = next + 120_000;
    let lease = scheduler
        .try_start(&registry, "source-a", "rss", next)
        .expect("third request is due");
    let outcome = scheduler
        .finish(
            &registry,
            lease,
            &response("source-a", EMPTY_RSS),
            next,
            None,
        )
        .expect("empty feed is a successful result");
    let CrawlerOutcome::Parsed { batch } = outcome else {
        panic!("expected parsed empty batch");
    };
    assert_eq!(batch.health, CrawlHealth::Empty);
    assert!(
        scheduler
            .state("source-a", "rss")
            .unwrap()
            .last_batch
            .is_some()
    );
}

#[test]
fn failures_preserve_cursor_and_previous_batch() {
    let registry = registry(&["source-a"], &["source-a"]);
    let mut scheduler = CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW)
        .expect("opted-in endpoint enters scheduler");
    let lease = scheduler
        .try_start(&registry, "source-a", "rss", NOW)
        .expect("first request is due");
    scheduler
        .finish(
            &registry,
            lease,
            &response("source-a", RSS),
            NOW,
            Some("cursor-1"),
        )
        .expect("initial response is accepted");
    let old_batch = scheduler
        .state("source-a", "rss")
        .unwrap()
        .last_batch
        .clone();
    let next = NOW + 120_000;
    let lease = scheduler
        .try_start(&registry, "source-a", "rss", next)
        .expect("second request is due");
    let service_error =
        CrawlerHttpResponse::status(503, endpoint_url("source-a", "rss"), Vec::new());
    let outcome = scheduler
        .finish(&registry, lease, &service_error, next, Some("cursor-2"))
        .expect("HTTP failure is classified");
    assert_eq!(
        outcome,
        CrawlerOutcome::Unreachable {
            reason: UnreachableReason::Server { status: 503 }
        }
    );
    let state = scheduler.state("source-a", "rss").unwrap();
    assert_eq!(state.cursor.as_deref(), Some("cursor-1"));
    assert_eq!(state.last_batch, old_batch);
    assert_eq!(state.last_success_at_millis, Some(NOW));

    let next = next + 120_000;
    let lease = scheduler
        .try_start(&registry, "source-a", "rss", next)
        .expect("failure still reserves a bounded next interval");
    let outcome = scheduler
        .finish(
            &registry,
            lease,
            &response("source-a", b"<rss><channel>"),
            next,
            Some("cursor-3"),
        )
        .expect("malformed payload is classified");
    assert!(matches!(outcome, CrawlerOutcome::InvalidPayload { .. }));
    let state = scheduler.state("source-a", "rss").unwrap();
    assert_eq!(state.cursor.as_deref(), Some("cursor-1"));
    assert_eq!(state.last_batch, old_batch);
}

#[test]
fn sources_are_isolated_and_unopted_endpoints_are_rejected() {
    let registry = registry(&["source-a", "source-b"], &["source-a"]);
    let mut scheduler = CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW)
        .expect("first opted-in endpoint enters scheduler");
    assert!(matches!(
        scheduler.add_from_registry(&registry, "source-b", "rss", NOW),
        Err(SchedulerError::Registry(RegistryError::NotOptedIn { .. }))
    ));
    assert_eq!(
        scheduler.try_start(&registry, "source-b", "rss", NOW),
        Err(SchedulerError::Registry(RegistryError::NotOptedIn {
            source_id: "source-b".to_owned(),
            endpoint_id: "rss".to_owned()
        }))
    );
    scheduler
        .try_start(&registry, "source-a", "rss", NOW)
        .expect("source-a remains independently schedulable");
}

#[test]
fn revoked_endpoint_is_revalidated_before_start_and_writeback() {
    let mut registry = registry(&["source-a"], &["source-a"]);
    let mut scheduler = CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW)
        .expect("opted-in endpoint enters scheduler");
    let lease = scheduler
        .try_start(&registry, "source-a", "rss", NOW)
        .expect("request starts before revocation");

    registry
        .transition_status("source-a", SourceRightsStatus::Revoked)
        .expect("approved source can be revoked");
    assert!(matches!(
        scheduler.finish(&registry, lease, &response("source-a", RSS), NOW, Some("late")),
        Err(SchedulerError::Registry(RegistryError::RightsRevoked(source)))
            if source == "source-a"
    ));
    assert_eq!(
        scheduler
            .state("source-a", "rss")
            .unwrap()
            .last_success_at_millis,
        None
    );
    assert!(matches!(
        scheduler.try_start(&registry, "source-a", "rss", NOW + 120_000),
        Err(SchedulerError::Registry(RegistryError::RightsRevoked(source)))
            if source == "source-a"
    ));
}
