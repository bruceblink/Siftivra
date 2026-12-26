//! Exercise failure pacing through the one-shot runtime and injected GETs.

use super::*;
use siftivra_crawler::UnreachableReason;

const BASE: u64 = 120_000;

fn accepted() -> CrawlerHttpResponse {
    let mut result = response(200, RSS);
    result.headers.etag = Some("\"v1\"".into());
    result.headers.last_modified = Some("Tue, 14 Nov 2023 22:13:20 GMT".into());
    result
}

fn injected_runtime(getter: Arc<dyn CrawlerGet>) -> CrawlerRuntime {
    CrawlerRuntime::from_registry_with_getter(registry(), "source-a", "rss", NOW, getter)
        .expect("approved synthetic endpoint creates a runtime")
}

fn due(runtime: &CrawlerRuntime) -> u64 {
    runtime.next_allowed_at_millis("source-a", "rss").unwrap()
}

fn assert_wait(runtime: &mut CrawlerRuntime, getter: &FixtureGet, now: u64, calls: usize) {
    let deadline = due(runtime);
    assert!(deadline > now);
    assert_eq!(
        runtime.run_once("source-a", "rss", deadline - 1, Some(99), None),
        Err(RuntimeError::Scheduler(SchedulerError::NotDue {
            next_allowed_at_millis: deadline,
        }))
    );
    assert_eq!(getter.calls().len(), calls);
}

fn assert_delay(runtime: &CrawlerRuntime, started: u64, min: u64, max: u64) -> u64 {
    let deadline = due(runtime);
    let delay = deadline - started;
    assert!(
        (min..=max).contains(&delay),
        "delay {delay} outside {min}..={max}"
    );
    deadline
}

#[test]
fn transient_failures_preserve_snapshot_until_304_resets_the_wait() {
    let getter = Arc::new(FixtureGet::new([
        Ok(accepted()),
        Ok(response(503, &[])),
        Ok(CrawlerHttpResponse::transport_failure(
            TransportStatus::Timeout,
        )),
        Ok(CrawlerHttpResponse::transport_failure(
            TransportStatus::ConnectionFailed,
        )),
        Ok(response(304, &[])),
        Ok(response(503, &[])),
    ]));
    let mut runtime = injected_runtime(getter.clone());
    runtime
        .run_once("source-a", "rss", NOW, Some(1), Some("cursor-1"))
        .unwrap();
    let previous = runtime.state("source-a", "rss").unwrap().clone();

    let mut now = due(&runtime);
    for (index, expected) in [
        UnreachableReason::Server { status: 503 },
        UnreachableReason::Timeout,
        UnreachableReason::ConnectionFailed,
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            runtime.run_once(
                "source-a",
                "rss",
                now,
                Some(index as u64 + 2),
                Some("ignored")
            ),
            Ok(CrawlerOutcome::Unreachable { reason: expected })
        );
        let state = runtime.state("source-a", "rss").unwrap();
        assert_eq!(state.last_batch, previous.last_batch);
        assert_eq!(
            state.last_success_at_millis,
            previous.last_success_at_millis
        );
        assert_eq!(state.cursor, previous.cursor);
        assert_eq!(state.validators, previous.validators);
        let (min, max) = match index {
            0 => (BASE, BASE),
            1 => (BASE * 3 / 2, BASE * 2),
            _ => (BASE * 3, BASE * 4),
        };
        let next = assert_delay(&runtime, now, min, max);
        assert_wait(&mut runtime, &getter, now, index + 2);
        now = next;
    }

    assert_eq!(
        runtime.run_once("source-a", "rss", now, Some(5), None),
        Ok(CrawlerOutcome::NotModified {
            retained_batch: previous.last_batch.clone()
        })
    );
    now = assert_delay(&runtime, now, BASE, BASE);
    assert_eq!(
        runtime.run_once("source-a", "rss", now, Some(6), None),
        Ok(CrawlerOutcome::Unreachable {
            reason: UnreachableReason::Server { status: 503 }
        })
    );
    assert_delay(&runtime, now, BASE, BASE);
    let calls = getter.calls();
    assert_eq!(calls.len(), 6);
    assert!(
        calls[1..]
            .iter()
            .all(|call| call.validators == previous.validators)
    );
}

#[test]
fn discarded_batch_keeps_latest_failure_streak_and_successful_reset() {
    let getter = Arc::new(FixtureGet::new([
        Ok(accepted()),
        Ok(response(503, &[])),
        Ok(response(503, &[])),
        Ok(response(304, &[])),
        Ok(response(503, &[])),
    ]));
    let mut accepted_runtime = injected_runtime(getter.clone());
    accepted_runtime
        .run_once("source-a", "rss", NOW, Some(1), Some("cursor-1"))
        .unwrap();
    let previous = accepted_runtime.state("source-a", "rss").unwrap().clone();

    for index in 0..2 {
        let mut attempted = accepted_runtime.clone();
        let now = due(&accepted_runtime);
        attempted
            .run_once("source-a", "rss", now, Some(index + 2), None)
            .unwrap();
        accepted_runtime
            .retain_attempt_schedule(&attempted, "source-a", "rss")
            .unwrap();
        let (min, max) = if index == 0 {
            (BASE, BASE)
        } else {
            (BASE * 3 / 2, BASE * 2)
        };
        assert_delay(&accepted_runtime, now, min, max);
    }
    let mut recovered = accepted_runtime.clone();
    let now = due(&accepted_runtime);
    assert!(matches!(
        recovered.run_once("source-a", "rss", now, Some(4), None),
        Ok(CrawlerOutcome::NotModified {
            retained_batch: Some(_)
        })
    ));
    accepted_runtime
        .retain_attempt_schedule(&recovered, "source-a", "rss")
        .unwrap();
    assert_eq!(
        accepted_runtime.state("source-a", "rss").unwrap(),
        &previous
    );
    let now = due(&accepted_runtime);
    accepted_runtime
        .run_once("source-a", "rss", now, Some(5), None)
        .unwrap();
    assert_delay(&accepted_runtime, now, BASE, BASE);
    assert_eq!(getter.calls().len(), 5);
}

#[test]
fn server_wait_extends_backoff_without_resetting_the_failure_streak() {
    let mut limited = response(429, &[]);
    limited.headers.retry_after = Some("600".into());
    let getter = Arc::new(FixtureGet::new([
        Ok(response(503, &[])),
        Ok(limited),
        Ok(response(503, &[])),
    ]));
    let mut runtime = injected_runtime(getter.clone());
    runtime
        .run_once("source-a", "rss", NOW, Some(1), None)
        .unwrap();
    let now = assert_delay(&runtime, NOW, BASE, BASE);
    assert!(matches!(
        runtime.run_once("source-a", "rss", now, Some(2), None),
        Ok(CrawlerOutcome::RateLimited { .. })
    ));
    assert!(due(&runtime) >= now + 600_000);
    assert_wait(&mut runtime, &getter, now, 2);
    let now = due(&runtime);
    runtime
        .run_once("source-a", "rss", now, Some(3), None)
        .unwrap();
    assert_delay(&runtime, now, BASE * 3, BASE * 4);
    assert_eq!(getter.calls().len(), 3);
}
