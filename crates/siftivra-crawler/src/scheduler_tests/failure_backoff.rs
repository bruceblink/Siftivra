//! Check endpoint failure delays using caller-supplied times.

use super::*;
use crate::TransportStatus;

fn status(source: &str, code: u16) -> CrawlerHttpResponse {
    CrawlerHttpResponse::status(code, endpoint_url(source, "rss"), Vec::new())
}

fn finish(
    scheduler: &mut CrawlerScheduler,
    registry: &SourceRegistry,
    source: &str,
    now: u64,
    response: &CrawlerHttpResponse,
) -> CrawlerOutcome {
    let lease = scheduler.try_start(registry, source, "rss", now).unwrap();
    scheduler
        .finish(registry, lease, response, now, None)
        .unwrap()
}

fn due(scheduler: &CrawlerScheduler, source: &str) -> u64 {
    scheduler.next_allowed_at_millis(source, "rss").unwrap()
}

fn assert_delay(scheduler: &CrawlerScheduler, source: &str, now: u64, min: u64, max: u64) {
    let next = due(scheduler, source);
    assert!(
        (min..=max).contains(&(next - now)),
        "delay {} outside {min}..={max}",
        next - now
    );
}

#[test]
fn transient_failures_increase_to_a_capped_jittered_delay() {
    let registry = registry(&["source-a", "source-b"], &["source-a", "source-b"]);
    let mut scheduler = CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW).unwrap();
    scheduler
        .add_from_registry(&registry, "source-b", "rss", NOW)
        .unwrap();
    let mut now = NOW;
    let failures = [
        status("source-a", 503),
        status("source-a", 429),
        CrawlerHttpResponse::transport_failure(TransportStatus::Timeout),
        CrawlerHttpResponse::transport_failure(TransportStatus::ConnectionFailed),
        status("source-a", 500),
        status("source-a", 502),
    ];
    for (index, response) in failures.iter().enumerate() {
        finish(&mut scheduler, &registry, "source-a", now, response);
        let nominal = (120_000_u64 << index).min(1_800_000);
        let min = if index == 0 {
            120_000
        } else {
            (nominal * 3 / 4).max(120_000)
        };
        assert_delay(&scheduler, "source-a", now, min, nominal);
        let next = due(&scheduler, "source-a");
        assert_eq!(
            scheduler.try_start(&registry, "source-a", "rss", next - 1),
            Err(SchedulerError::NotDue {
                next_allowed_at_millis: next
            })
        );
        now = next;
    }
    finish(
        &mut scheduler,
        &registry,
        "source-b",
        NOW,
        &status("source-b", 503),
    );
    assert_eq!(due(&scheduler, "source-b"), NOW + 120_000);
}

#[test]
fn valid_results_reset_the_streak_and_other_outcomes_preserve_it() {
    let registry = registry(&["source-a"], &["source-a"]);
    let mut scheduler = CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW).unwrap();
    finish(
        &mut scheduler,
        &registry,
        "source-a",
        NOW,
        &response("source-a", RSS),
    );
    let mut now = due(&scheduler, "source-a");
    finish(
        &mut scheduler,
        &registry,
        "source-a",
        now,
        &status("source-a", 503),
    );
    now = due(&scheduler, "source-a");
    for neutral in [
        status("source-a", 403),
        response("source-a", b"<rss><channel>"),
        CrawlerHttpResponse::transport_failure(TransportStatus::Cancelled),
    ] {
        finish(&mut scheduler, &registry, "source-a", now, &neutral);
        now = due(&scheduler, "source-a");
    }
    finish(
        &mut scheduler,
        &registry,
        "source-a",
        now,
        &status("source-a", 503),
    );
    assert_delay(&scheduler, "source-a", now, 180_000, 240_000);
    now = due(&scheduler, "source-a");
    finish(
        &mut scheduler,
        &registry,
        "source-a",
        now,
        &status("source-a", 304),
    );
    now = due(&scheduler, "source-a");
    finish(
        &mut scheduler,
        &registry,
        "source-a",
        now,
        &status("source-a", 503),
    );
    assert_delay(&scheduler, "source-a", now, 120_000, 120_000);
    now = due(&scheduler, "source-a");
    finish(
        &mut scheduler,
        &registry,
        "source-a",
        now,
        &response("source-a", EMPTY_RSS),
    );
    now = due(&scheduler, "source-a");
    finish(
        &mut scheduler,
        &registry,
        "source-a",
        now,
        &status("source-a", 503),
    );
    assert_delay(&scheduler, "source-a", now, 120_000, 120_000);
}

#[test]
fn a_304_without_a_snapshot_does_not_reset_the_streak() {
    let registry = registry(&["source-a"], &["source-a"]);
    let mut scheduler = CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW).unwrap();
    finish(
        &mut scheduler,
        &registry,
        "source-a",
        NOW,
        &status("source-a", 503),
    );
    let mut now = due(&scheduler, "source-a");
    finish(
        &mut scheduler,
        &registry,
        "source-a",
        now,
        &status("source-a", 304),
    );
    now = due(&scheduler, "source-a");
    finish(
        &mut scheduler,
        &registry,
        "source-a",
        now,
        &status("source-a", 503),
    );
    assert_delay(&scheduler, "source-a", now, 180_000, 240_000);
}

#[test]
fn retry_after_extends_the_jittered_delay_and_does_not_replace_it() {
    let registry = registry(&["source-a"], &["source-a"]);
    let mut scheduler = CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW).unwrap();
    finish(
        &mut scheduler,
        &registry,
        "source-a",
        NOW,
        &status("source-a", 503),
    );
    let mut now = due(&scheduler, "source-a");
    let mut limited = status("source-a", 429);
    limited.headers.retry_after = Some("900".into());
    finish(&mut scheduler, &registry, "source-a", now, &limited);
    assert_eq!(due(&scheduler, "source-a"), now + 900_000);
    now = due(&scheduler, "source-a");
    let mut short_hint = status("source-a", 503);
    short_hint.headers.retry_after = Some("1".into());
    finish(&mut scheduler, &registry, "source-a", now, &short_hint);
    assert_delay(&scheduler, "source-a", now, 360_000, 480_000);
}

#[test]
fn schedule_retention_imports_newer_streak_and_reset_without_replacing_data() {
    let registry = registry(&["source-a"], &["source-a"]);
    let mut current = CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW).unwrap();
    finish(
        &mut current,
        &registry,
        "source-a",
        NOW,
        &response("source-a", RSS),
    );
    let accepted = current.state("source-a", "rss").unwrap().clone();
    let mut attempted = current.clone();
    let now = due(&attempted, "source-a");
    finish(
        &mut attempted,
        &registry,
        "source-a",
        now,
        &status("source-a", 503),
    );
    let older = attempted.clone();
    let now = due(&attempted, "source-a");
    finish(
        &mut attempted,
        &registry,
        "source-a",
        now,
        &status("source-a", 503),
    );
    current
        .retain_attempt_schedule(&attempted, "source-a", "rss")
        .unwrap();
    assert_eq!(current.state("source-a", "rss").unwrap(), &accepted);
    let now = due(&current, "source-a");
    finish(
        &mut current,
        &registry,
        "source-a",
        now,
        &status("source-a", 503),
    );
    assert_delay(&current, "source-a", now, 360_000, 480_000);

    let now = due(&current, "source-a");
    finish(
        &mut current,
        &registry,
        "source-a",
        now,
        &status("source-a", 304),
    );
    current
        .retain_attempt_schedule(&older, "source-a", "rss")
        .unwrap();
    let now = due(&current, "source-a");
    finish(
        &mut current,
        &registry,
        "source-a",
        now,
        &status("source-a", 503),
    );
    assert_delay(&current, "source-a", now, 120_000, 120_000);
}

#[test]
fn cloned_schedulers_choose_the_same_jitter_for_the_same_attempt() {
    let registry = registry(&["source-a"], &["source-a"]);
    let mut scheduler = CrawlerScheduler::from_registry(&registry, "source-a", "rss", NOW).unwrap();
    finish(
        &mut scheduler,
        &registry,
        "source-a",
        NOW,
        &status("source-a", 503),
    );
    let mut clone = scheduler.clone();
    let now = due(&scheduler, "source-a");
    finish(
        &mut scheduler,
        &registry,
        "source-a",
        now,
        &status("source-a", 503),
    );
    finish(
        &mut clone,
        &registry,
        "source-a",
        now,
        &status("source-a", 503),
    );
    assert_eq!(due(&scheduler, "source-a"), due(&clone, "source-a"));
}

#[test]
fn jitter_uses_the_sample_and_keeps_custom_intervals_above_the_cap() {
    use std::time::Duration;

    use crate::backoff::FailureBackoff;

    let base = Duration::from_secs(120);
    let mut initial = FailureBackoff::default();
    assert_eq!(initial.fail(base, 0), base);
    let mut lower = initial;
    let mut upper = initial;
    assert_eq!(lower.fail(base, 0), Duration::from_secs(180));
    assert_eq!(upper.fail(base, 60_000), Duration::from_secs(240));

    let custom = Duration::from_secs(3_600);
    for sample in [0, u64::MAX] {
        let mut backoff = FailureBackoff::default();
        for _ in 0..8 {
            assert_eq!(backoff.fail(custom, sample), custom);
        }
    }
}

#[test]
fn validated_topstories_and_cached_304_reset_the_streak() {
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
    let success = CrawlerHttpResponse::ok(url, b"[1, 2]".as_slice());
    let failure = CrawlerHttpResponse::status(503, url, Vec::new());
    let not_modified = CrawlerHttpResponse::status(304, url, Vec::new());
    let mut now = NOW;
    let mut previous = None;

    for response in [&failure, &success, &failure, &not_modified, &failure] {
        let lease = scheduler
            .try_start(&registry, "hackernews", "topstories", now)
            .unwrap();
        let result = scheduler
            .finish_hackernews_story_ids_with_snapshot(
                &registry,
                lease,
                response,
                now,
                previous.as_ref(),
            )
            .unwrap();
        if let Ok(ids) = result {
            assert_eq!(ids.ids, [1, 2]);
            previous = Some(ids);
        }
        let next = scheduler
            .next_allowed_at_millis("hackernews", "topstories")
            .unwrap();
        assert_eq!(next, now + 120_000);
        now = next;
    }
}
