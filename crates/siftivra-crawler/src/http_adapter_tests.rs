use super::*;

const RSS: &[u8] = br#"<rss version="2.0"><channel><item><guid>rss-1</guid><title>One</title><link>https://example.test/one</link></item></channel></rss>"#;
const ATOM: &[u8] = br#"<feed xmlns="http://www.w3.org/2005/Atom"><entry><id>atom-1</id><title>One</title><link href="https://example.test/one"/><updated>2026-12-20T00:00:00Z</updated></entry></feed>"#;
const HN: &[u8] = br#"[{"id":42,"type":"story","title":"One","url":"https://example.test/one","time":1700000000}]"#;
const GITHUB_RELEASE: &[u8] = br#"[{"id":1,"tag_name":"v1","html_url":"https://github.com/example/repo/releases/tag/v1","published_at":"2026-12-20T00:00:00Z"}]"#;

fn endpoint(kind: CrawlerSourceKind) -> CrawlerEndpoint {
    CrawlerEndpoint::new("source", "endpoint", "https://fixture.example/feed", kind)
        .expect("fixture endpoint is valid")
}

fn apply(
    endpoint: &CrawlerEndpoint,
    response: CrawlerHttpResponse,
    state: &mut CrawlerState,
    observed_at_millis: u64,
    next_cursor: Option<&str>,
) -> CrawlerOutcome {
    apply_response(endpoint, &response, state, observed_at_millis, next_cursor)
}

#[test]
fn defaults_keep_the_network_policy_bounded() {
    let endpoint = endpoint(CrawlerSourceKind::Rss);
    assert_eq!(endpoint.request_policy.deadline, DEFAULT_REQUEST_DEADLINE);
    assert_eq!(
        endpoint.request_policy.max_response_bytes,
        DEFAULT_RESPONSE_BODY_LIMIT
    );
    assert_eq!(endpoint.request_policy.max_items, 100);
    assert_eq!(endpoint.request_policy.min_interval, DEFAULT_MIN_INTERVAL);
}

#[test]
fn selects_rss_atom_hackernews_and_github_parsers() {
    let cases = [
        (CrawlerSourceKind::Rss, RSS, FeedFormat::Rss2),
        (CrawlerSourceKind::Atom, ATOM, FeedFormat::Atom),
        (CrawlerSourceKind::HackerNews, HN, FeedFormat::HackerNewsApi),
        (
            CrawlerSourceKind::GitHubReleaseApi,
            GITHUB_RELEASE,
            FeedFormat::GitHubReleaseApi,
        ),
    ];
    for (kind, body, expected_format) in cases {
        let endpoint = endpoint(kind);
        let mut state = CrawlerState::default();
        let outcome = apply(
            &endpoint,
            CrawlerHttpResponse::ok(endpoint.url.clone(), body),
            &mut state,
            10,
            Some("cursor-1"),
        );
        let CrawlerOutcome::Parsed { batch } = outcome else {
            panic!("parser selection failed for {kind:?}");
        };
        assert_eq!(batch.format, expected_format);
        assert_eq!(batch.parser_version, kind.parser_version());
        assert_eq!(state.cursor.as_deref(), Some("cursor-1"));
        assert_eq!(state.last_success_at_millis, Some(10));
    }
}

#[test]
fn legal_empty_and_diagnostic_batches_commit_success() {
    let endpoint = endpoint(CrawlerSourceKind::Rss);
    let mut state = CrawlerState::default();
    let empty = br#"<rss><channel/></rss>"#;
    let outcome = apply(
        &endpoint,
        CrawlerHttpResponse::ok(endpoint.url.clone(), empty),
        &mut state,
        11,
        None,
    );
    let CrawlerOutcome::Parsed { batch } = outcome else {
        panic!("empty feed should parse");
    };
    assert_eq!(batch.health, CrawlHealth::Empty);
    assert_eq!(state.last_success_at_millis, Some(11));

    let duplicate = br#"<rss><channel>
        <item><guid>a</guid><title>A</title><link>https://example.test/story#one</link></item>
        <item><guid>b</guid><title>B</title><link>https://example.test/story#two</link></item>
    </channel></rss>"#;
    let outcome = apply(
        &endpoint,
        CrawlerHttpResponse::ok(endpoint.url.clone(), duplicate),
        &mut state,
        12,
        None,
    );
    let CrawlerOutcome::Parsed { batch } = outcome else {
        panic!("diagnostic feed should parse");
    };
    assert_eq!(batch.health, CrawlHealth::HealthyWithDiagnostics);
    assert_eq!(batch.items.len(), 1);
}

#[test]
fn parser_error_does_not_advance_success_or_cursor() {
    let endpoint = endpoint(CrawlerSourceKind::Rss);
    let mut state = CrawlerState::default();
    assert!(matches!(
        apply(
            &endpoint,
            CrawlerHttpResponse::ok(endpoint.url.clone(), RSS),
            &mut state,
            20,
            Some("old-cursor"),
        ),
        CrawlerOutcome::Parsed { .. }
    ));
    let old_batch = state.last_batch.clone();
    let outcome = apply(
        &endpoint,
        CrawlerHttpResponse::ok(endpoint.url.clone(), b"<rss><channel>"),
        &mut state,
        21,
        Some("new-cursor"),
    );
    assert!(matches!(outcome, CrawlerOutcome::InvalidPayload { .. }));
    assert_eq!(state.last_success_at_millis, Some(20));
    assert_eq!(state.cursor.as_deref(), Some("old-cursor"));
    assert_eq!(state.last_batch, old_batch);
    assert_eq!(state.last_attempt_at_millis, Some(21));
}

#[test]
fn not_modified_retains_batch_cursor_and_updates_validators() {
    let endpoint = endpoint(CrawlerSourceKind::Rss);
    let mut state = CrawlerState::default();
    let mut first = CrawlerHttpResponse::ok(endpoint.url.clone(), RSS);
    first.headers.etag = Some("\"v1\"".to_owned());
    first.headers.last_modified = Some("Wed, 20 Dec 2026 00:00:00 GMT".to_owned());
    assert!(matches!(
        apply(&endpoint, first, &mut state, 30, Some("cursor-1")),
        CrawlerOutcome::Parsed { .. }
    ));
    let old_batch = state.last_batch.clone();
    let mut response = CrawlerHttpResponse::status(304, endpoint.url.clone(), Vec::<u8>::new());
    response.headers.etag = Some("\"v2\"".to_owned());
    let outcome = apply(&endpoint, response, &mut state, 31, Some("cursor-2"));
    assert_eq!(
        outcome,
        CrawlerOutcome::NotModified {
            retained_batch: old_batch
        }
    );
    assert_eq!(state.last_success_at_millis, Some(30));
    assert_eq!(state.cursor.as_deref(), Some("cursor-1"));
    assert_eq!(state.validators.etag.as_deref(), Some("\"v2\""));
    assert_eq!(
        state.validators.last_modified.as_deref(),
        Some("Wed, 20 Dec 2026 00:00:00 GMT")
    );
}

#[test]
fn status_classification_preserves_previous_success() {
    let endpoint = endpoint(CrawlerSourceKind::Rss);
    let mut state = CrawlerState::default();
    assert!(matches!(
        apply(
            &endpoint,
            CrawlerHttpResponse::ok(endpoint.url.clone(), RSS),
            &mut state,
            40,
            Some("cursor-1"),
        ),
        CrawlerOutcome::Parsed { .. }
    ));
    for (status, expected) in [
        (401, CrawlerOutcome::AuthRequired),
        (403, CrawlerOutcome::Blocked),
        (404, CrawlerOutcome::NotFound),
        (
            500,
            CrawlerOutcome::Unreachable {
                reason: UnreachableReason::Server { status: 500 },
            },
        ),
    ] {
        let outcome = apply(
            &endpoint,
            CrawlerHttpResponse::status(status, endpoint.url.clone(), Vec::<u8>::new()),
            &mut state,
            41,
            Some("cursor-2"),
        );
        assert_eq!(outcome, expected);
        assert_eq!(state.last_success_at_millis, Some(40));
        assert_eq!(state.cursor.as_deref(), Some("cursor-1"));
    }
}

#[test]
fn rate_limit_retains_retry_after_seconds_and_dates() {
    let endpoint = endpoint(CrawlerSourceKind::Rss);
    let mut state = CrawlerState::default();
    let mut seconds = CrawlerHttpResponse::status(429, endpoint.url.clone(), Vec::<u8>::new());
    seconds.headers.retry_after = Some("60".to_owned());
    assert_eq!(
        apply(&endpoint, seconds, &mut state, 50, None),
        CrawlerOutcome::RateLimited {
            retry_after: Some(RetryAfter::Seconds(60))
        }
    );
    let mut date = CrawlerHttpResponse::status(429, endpoint.url.clone(), Vec::<u8>::new());
    date.headers.retry_after = Some("Wed, 20 Dec 2026 00:00:00 GMT".to_owned());
    assert_eq!(
        apply(&endpoint, date, &mut state, 51, None),
        CrawlerOutcome::RateLimited {
            retry_after: Some(RetryAfter::HttpDate(
                "Wed, 20 Dec 2026 00:00:00 GMT".to_owned()
            ))
        }
    );
}

#[test]
fn same_host_redirect_is_accepted_and_cross_host_or_private_is_rejected() {
    let endpoint = endpoint(CrawlerSourceKind::Rss);
    let mut same_host = CrawlerHttpResponse::ok(endpoint.url.clone(), RSS);
    same_host
        .redirects
        .push(RedirectHop::new(301, "https://fixture.example/next"));
    assert!(matches!(
        apply(&endpoint, same_host, &mut CrawlerState::default(), 60, None),
        CrawlerOutcome::Parsed { .. }
    ));

    let mut cross_host = CrawlerHttpResponse::ok(endpoint.url.clone(), RSS);
    cross_host
        .redirects
        .push(RedirectHop::new(301, "https://other.example/next"));
    assert!(matches!(
        apply(
            &endpoint,
            cross_host,
            &mut CrawlerState::default(),
            61,
            None
        ),
        CrawlerOutcome::RedirectRejected {
            reason: RedirectRejection::HostNotAllowed | RedirectRejection::CrossHost { .. }
        }
    ));

    let mut private = CrawlerHttpResponse::ok(endpoint.url.clone(), RSS);
    private
        .redirects
        .push(RedirectHop::new(301, "https://127.0.0.1/next"));
    assert!(matches!(
        apply(&endpoint, private, &mut CrawlerState::default(), 62, None),
        CrawlerOutcome::RedirectRejected {
            reason: RedirectRejection::PrivateHost
        }
    ));
}

#[test]
fn explicit_allowed_host_redirect_policy_can_be_reviewed() {
    let endpoint = endpoint(CrawlerSourceKind::Rss)
        .with_allowed_hosts(["fixture.example", "mirror.example"])
        .expect("allowlist contains endpoint host")
        .with_redirect_policy(RedirectPolicy::AllowedHosts);
    let mut response = CrawlerHttpResponse::ok("https://mirror.example/feed", RSS);
    response
        .redirects
        .push(RedirectHop::new(301, "https://mirror.example/feed"));
    assert!(matches!(
        apply(&endpoint, response, &mut CrawlerState::default(), 63, None),
        CrawlerOutcome::Parsed { .. }
    ));
}

#[test]
fn timeout_cancel_and_response_cap_are_explicit_failures() {
    let endpoint = endpoint(CrawlerSourceKind::Rss)
        .with_request_policy(CrawlerRequestPolicy {
            max_response_bytes: 4,
            ..CrawlerRequestPolicy::default()
        })
        .expect("small fixture cap is valid");
    let mut state = CrawlerState::default();
    assert_eq!(
        apply(
            &endpoint,
            CrawlerHttpResponse::transport_failure(TransportStatus::Timeout),
            &mut state,
            70,
            Some("cursor"),
        ),
        CrawlerOutcome::Unreachable {
            reason: UnreachableReason::Timeout
        }
    );
    assert_eq!(
        apply(
            &endpoint,
            CrawlerHttpResponse::transport_failure(TransportStatus::Cancelled),
            &mut state,
            71,
            Some("cursor"),
        ),
        CrawlerOutcome::Unreachable {
            reason: UnreachableReason::Cancelled
        }
    );
    assert_eq!(
        apply(
            &endpoint,
            CrawlerHttpResponse::ok(endpoint.url.clone(), b"12345"),
            &mut state,
            72,
            Some("cursor"),
        ),
        CrawlerOutcome::BodyTooLarge { actual: 5, max: 4 }
    );
    assert_eq!(state.last_success_at_millis, None);
    assert_eq!(state.cursor, None);
}

#[test]
fn endpoint_rejects_insecure_and_private_hosts_and_overlarge_policy() {
    assert_eq!(
        CrawlerEndpoint::new(
            "source",
            "endpoint",
            "http://fixture.example/feed",
            CrawlerSourceKind::Rss
        ),
        Err(EndpointError::InsecureTransport)
    );
    assert_eq!(
        CrawlerEndpoint::new(
            "source",
            "endpoint",
            "https://localhost/feed",
            CrawlerSourceKind::Rss
        ),
        Err(EndpointError::PrivateHost)
    );
    assert_eq!(
        endpoint(CrawlerSourceKind::Rss).with_request_policy(CrawlerRequestPolicy {
            max_response_bytes: DEFAULT_RESPONSE_BODY_LIMIT + 1,
            ..CrawlerRequestPolicy::default()
        }),
        Err(EndpointError::ResponseLimitExceeded {
            max: DEFAULT_RESPONSE_BODY_LIMIT + 1,
            hard_max: DEFAULT_RESPONSE_BODY_LIMIT,
        })
    );
}

#[test]
fn topstories_304_requires_accepted_ids_before_adopting_validators() {
    use crate::http_adapter::discovery::apply_hackernews_story_ids_response;
    let url = "https://hacker-news.firebaseio.com/v0/topstories.json";
    let endpoint = CrawlerEndpoint::new(
        "hackernews",
        "topstories",
        url,
        CrawlerSourceKind::HackerNewsTopStories,
    )
    .unwrap();
    let mut state = CrawlerState::default();
    let mut orphan = CrawlerHttpResponse::status(304, url, Vec::new());
    orphan.headers.etag = Some("orphan".into());
    let expected = Box::new(CrawlerOutcome::InvalidResponse {
        reason: ResponseRejection::MissingCachedBatch,
    });
    assert_eq!(
        apply_hackernews_story_ids_response(&endpoint, &orphan, &mut state, 1, None),
        Err(expected.clone())
    );
    assert_eq!(state.validators, ResponseValidators::default());
    let mut success = CrawlerHttpResponse::ok(url, b"[1,2]".as_slice());
    success.headers.etag = Some("v1".into());
    let previous =
        apply_hackernews_story_ids_response(&endpoint, &success, &mut state, 2, None).unwrap();
    assert_eq!(
        apply_hackernews_story_ids_response(&endpoint, &orphan, &mut state, 3, None),
        Err(expected)
    );
    assert_eq!(state.validators.etag.as_deref(), Some("v1"));
    let mut confirmed = CrawlerHttpResponse::status(304, url, Vec::new());
    confirmed.headers.etag = Some("v2".into());
    let retained =
        apply_hackernews_story_ids_response(&endpoint, &confirmed, &mut state, 4, Some(&previous))
            .unwrap();
    assert_eq!(retained, previous);
    assert_eq!(state.validators.etag.as_deref(), Some("v2"));
    assert_eq!(state.last_success_at_millis, Some(2));
}
