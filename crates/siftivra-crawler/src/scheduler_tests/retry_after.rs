use super::*;
use crate::{RetryAfter, UnreachableReason};

fn failure(source: &str, status: u16, hint: &str) -> CrawlerHttpResponse {
    let mut response = CrawlerHttpResponse::status(status, endpoint_url(source, "rss"), Vec::new());
    response.headers.retry_after = Some(hint.to_owned());
    response
}

#[test]
fn server_delay_extends_only_its_endpoint_and_preserves_accepted_state() {
    let registry = registry(&["source-a", "source-b"], &["source-a", "source-b"]);
    let mut scheduler = CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW).unwrap();
    scheduler
        .add_from_registry(&registry, "source-b", "rss", NOW)
        .unwrap();
    let lease = scheduler
        .try_start(&registry, "source-a", "rss", NOW)
        .unwrap();
    let mut success = response("source-a", RSS);
    success.headers.etag = Some("\"v1\"".into());
    scheduler
        .finish(&registry, lease, &success, NOW, Some("cursor-1"))
        .unwrap();
    let accepted = scheduler.state("source-a", "rss").unwrap().clone();
    let observed = NOW + 120_000;
    let lease = scheduler
        .try_start(&registry, "source-a", "rss", observed)
        .unwrap();
    assert!(matches!(
        scheduler.finish(
            &registry,
            lease,
            &failure("source-a", 429, "600"),
            observed,
            Some("ignored")
        ),
        Ok(CrawlerOutcome::RateLimited {
            retry_after: Some(RetryAfter::Seconds(600))
        })
    ));
    let state = scheduler.state("source-a", "rss").unwrap();
    assert_eq!(state.last_batch, accepted.last_batch);
    assert_eq!(state.cursor, accepted.cursor);
    assert_eq!(state.validators, accepted.validators);
    assert_eq!(
        state.last_success_at_millis,
        accepted.last_success_at_millis
    );
    let due = observed + 600_000;
    assert_eq!(
        scheduler.try_start(&registry, "source-a", "rss", due - 1),
        Err(SchedulerError::NotDue {
            next_allowed_at_millis: due
        })
    );
    scheduler
        .try_start(&registry, "source-b", "rss", observed)
        .unwrap();
    scheduler
        .try_start(&registry, "source-a", "rss", due)
        .unwrap();
}

#[test]
fn shorter_invalid_and_rejected_hints_cannot_change_the_minimum() {
    for hint in ["2", "tomorrow", "-5", "120, 300"] {
        let registry = registry(&["source-a"], &["source-a"]);
        let mut scheduler =
            CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW).unwrap();
        let lease = scheduler
            .try_start(&registry, "source-a", "rss", NOW)
            .unwrap();
        scheduler
            .finish(&registry, lease, &failure("source-a", 503, hint), NOW, None)
            .unwrap();
        assert_eq!(
            scheduler.next_allowed_at_millis("source-a", "rss"),
            Some(NOW + 120_000),
            "{hint}"
        );
    }
    let registry = registry(&["source-a"], &["source-a"]);
    let mut scheduler = CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW).unwrap();
    let lease = scheduler
        .try_start(&registry, "source-a", "rss", NOW)
        .unwrap();
    let mut invalid = failure("source-a", 503, "600");
    invalid.final_url = Some("https://other.example.test/feed/rss".into());
    assert!(matches!(
        scheduler.finish(&registry, lease, &invalid, NOW, None),
        Ok(CrawlerOutcome::RedirectRejected { .. })
    ));
    assert_eq!(
        scheduler.next_allowed_at_millis("source-a", "rss"),
        Some(NOW + 120_000)
    );
}

#[test]
fn http_date_and_large_seconds_survive_attempt_schedule_rollback() {
    let registry = registry(&["source-a"], &["source-a"]);
    let mut original = CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW).unwrap();
    let mut attempted = original.clone();
    let lease = attempted
        .try_start(&registry, "source-a", "rss", NOW)
        .unwrap();
    assert!(matches!(
        attempted.finish(
            &registry,
            lease,
            &failure("source-a", 503, "Tue, 14 Nov 2023 23:00:00 GMT"),
            NOW,
            None
        ),
        Ok(CrawlerOutcome::Unreachable {
            reason: UnreachableReason::Server { status: 503 }
        })
    ));
    let due = 1_700_002_800_000;
    assert_eq!(
        attempted.next_allowed_at_millis("source-a", "rss"),
        Some(due)
    );
    original
        .retain_attempt_schedule(&attempted, "source-a", "rss")
        .unwrap();
    assert_eq!(
        original
            .state("source-a", "rss")
            .unwrap()
            .last_attempt_at_millis,
        None
    );
    assert_eq!(
        original.try_start(&registry, "source-a", "rss", due - 1),
        Err(SchedulerError::NotDue {
            next_allowed_at_millis: due
        })
    );
    let lease = original
        .try_start(&registry, "source-a", "rss", due)
        .unwrap();
    original
        .finish(
            &registry,
            lease,
            &failure("source-a", 429, "999999999999999999999999999999"),
            due,
            None,
        )
        .unwrap();
    assert_eq!(
        original.next_allowed_at_millis("source-a", "rss"),
        Some(u64::MAX)
    );
}

#[test]
fn topstories_failures_reserve_the_server_delay() {
    let mut source = SourcePolicy::new("hackernews", "Hacker News");
    let url = "https://hacker-news.firebaseio.com/v0/topstories.json";
    source
        .add_endpoint(SourceEndpointPolicy::new(
            "hackernews",
            "topstories",
            url,
            CrawlerSourceKind::HackerNewsTopStories,
        ))
        .unwrap();
    let mut registry = SourceRegistry::default();
    registry.register(source).unwrap();
    registry
        .transition_status("hackernews", SourceRightsStatus::Reviewed)
        .unwrap();
    registry
        .transition_status("hackernews", SourceRightsStatus::Approved)
        .unwrap();
    registry.opt_in("hackernews", "topstories", NOW).unwrap();
    let mut scheduler =
        CrawlerScheduler::from_registry(&registry, "hackernews", "topstories", NOW).unwrap();
    let lease = scheduler
        .try_start(&registry, "hackernews", "topstories", NOW)
        .unwrap();
    let mut response = CrawlerHttpResponse::status(503, url, Vec::new());
    response.headers.retry_after = Some("900".into());
    let result = scheduler
        .finish_hackernews_story_ids(&registry, lease, &response, NOW)
        .unwrap();
    assert!(
        matches!(result, Err(outcome) if *outcome == CrawlerOutcome::Unreachable { reason: UnreachableReason::Server { status: 503 } })
    );
    assert_eq!(
        scheduler.next_allowed_at_millis("hackernews", "topstories"),
        Some(NOW + 900_000)
    );
    assert!(matches!(
        scheduler.try_start(&registry, "hackernews", "topstories", NOW + 899_999),
        Err(SchedulerError::NotDue { .. })
    ));
    scheduler
        .try_start(&registry, "hackernews", "topstories", NOW + 900_000)
        .unwrap();
}
