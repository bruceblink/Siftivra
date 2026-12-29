use serde_json::{Value, json};
use siftivra_core::vnext::feed::{FeedAnchor, FeedApplication, FeedApply};

use super::*;
use crate::{FixtureResponse, FixtureTransport, HttpTransport, build_source_batch_request};

mod observation_metadata;
mod read_metadata;

const SINCE: u64 = 1_797_000_000_000;

fn query(namespace: &str, sources: &[&str]) -> FeedQuery {
    feed_query(
        FeedScope::new(namespace, "account", "profile").unwrap(),
        sources.iter().map(|s| (*s).to_owned()),
        Some(SINCE),
        20,
    )
}

fn row(id: &str, url: &str) -> Value {
    json!({"id": id, "title": "Synthetic article", "url": url, "pubDate": SINCE + 1000})
}

fn body(ticket: &FeedTicket, rows: Vec<Vec<Value>>) -> Value {
    let query = ticket.query();
    let count: usize = rows.iter().map(Vec::len).sum();
    let data: Vec<_> = query.sources.iter().zip(rows).map(|(id, items)| {
        json!({"id": id, "status": "success", "updatedTime": SINCE, "items": items})
    }).collect();
    json!({
        "data": data,
        "meta": {
            "generatedAt": SINCE, "requestedSourceCount": query.sources.len(),
            "resolvedSourceCount": query.sources.len(), "partial": false,
            "omittedSourceIds": [], "itemCount": count, "unfilteredItemCount": count,
            "filters": {"sourceIds": query.sources, "columns": [], "types": [],
                        "since": query.since_ms, "limit": query.limit}
        },
        "errors": []
    })
}

fn response(ticket: &FeedTicket, body: Value, status: u16) -> HttpResponse {
    let request = build_source_batch_request(
        RequestId::new(ticket.generation()),
        crate::FIXTURE_BASE_URL,
        &batch_request(ticket),
    )
    .unwrap();
    let mut fixture = FixtureTransport::new().route(
        request.method,
        request.url.clone(),
        FixtureResponse::new(status, serde_json::to_vec(&body).unwrap()),
    );
    fixture.send(request).unwrap()
}

#[test]
fn complete_partitions_group_by_url_and_keep_each_observation() {
    let mut app = FeedApplication::default();
    let ticket = app.start(query("node-a", &["a", "b"])).unwrap();
    let wire = body(
        &ticket,
        vec![
            vec![
                row("same-id", "https://example.test/shared"),
                row("other", "https://example.test/z"),
            ],
            vec![
                row("different-id", "https://EXAMPLE.test:443/shared"),
                row("same-id", "https://example.test/a"),
            ],
        ],
    );
    let result = decode_feed(&ticket, &response(&ticket, wire, 200));
    assert_eq!(app.apply(&ticket, result), FeedApply::Applied);
    let articles = app.articles();
    assert_eq!(articles.len(), 3);
    assert_eq!(articles[0].canonical_url.as_str(), "https://example.test/a");
    assert_eq!(
        articles[1].canonical_url.as_str(),
        "https://example.test/shared"
    );
    assert_eq!(articles[1].observations.len(), 2);
    assert_eq!(articles[1].observations[0].source_id, "a");
    assert_eq!(articles[1].observations[1].remote_id, "different-id");
    assert_ne!(articles[0].identity, articles[1].identity);
}

#[test]
fn source_echo_and_row_permutations_preserve_equal_time_observations() {
    let mut app = FeedApplication::default();
    let query = query("node-a", &["a", "b"]);
    let ticket = app.start(query.clone()).unwrap();
    let mut alternate = row("b-shared", "https://EXAMPLE.test:443/shared");
    alternate["title"] = json!("Alternate source headline");
    let wire = body(
        &ticket,
        vec![
            vec![
                row("a-shared", "https://example.test/shared"),
                row("z", "https://example.test/z"),
            ],
            vec![alternate, row("a", "https://example.test/a")],
        ],
    );
    let result = decode_feed(&ticket, &response(&ticket, wire.clone(), 200));
    assert_eq!(app.apply(&ticket, result), FeedApply::Applied);
    let expected = app.articles().to_vec();
    let updates = app.view("").source_updates().unwrap().clone();
    assert_eq!(expected.len(), 3);
    assert_eq!(expected[0].canonical_url.as_str(), "https://example.test/a");
    assert_eq!(
        expected[1].canonical_url.as_str(),
        "https://example.test/shared"
    );
    assert_eq!(expected[2].canonical_url.as_str(), "https://example.test/z");
    let shared = &expected[1].observations;
    assert_eq!(shared.len(), 2);
    assert_eq!(shared[0].source_id, "a");
    assert_eq!(shared[1].source_id, "b");
    assert_eq!(shared[1].title, "Alternate source headline");

    // Exercise every non-identity combination of source order, echoed source
    // order and row order within each source. The whole article snapshot and
    // source updates must remain equal, including the displayed observation.
    for mask in 1..16 {
        let next = app.start(query.clone()).unwrap();
        let mut permuted = wire.clone();
        let partitions = permuted["data"].as_array_mut().unwrap();
        for (index, source) in partitions.iter_mut().enumerate() {
            if mask & (1 << index) != 0 {
                source["items"].as_array_mut().unwrap().reverse();
            }
        }
        if mask & 4 != 0 {
            partitions.reverse();
        }
        if mask & 8 != 0 {
            permuted["meta"]["filters"]["sourceIds"]
                .as_array_mut()
                .unwrap()
                .reverse();
        }
        let result = decode_feed(&next, &response(&next, permuted, 200));
        assert_eq!(app.apply(&next, result), FeedApply::Applied, "mask: {mask}");
        assert_eq!(app.articles(), expected, "mask: {mask}");
        assert_eq!(
            app.view("").source_updates(),
            Some(&updates),
            "mask: {mask}"
        );
    }
}

#[test]
fn fixture_observations_drive_search_and_selection_in_the_view() {
    use siftivra_core::vnext::feed::FeedViewStatus;

    let mut app = FeedApplication::default();
    let query = query("node-a", &["alpha", "beta"]);
    let ticket = app.start(query.clone()).unwrap();
    let mut alternate = row("beta-id", "https://example.test/shared");
    alternate["title"] = json!("Alternate source headline");
    let wire = body(
        &ticket,
        vec![
            vec![row("alpha-id", "https://example.test/shared")],
            vec![alternate],
        ],
    );
    let result = decode_feed(&ticket, &response(&ticket, wire, 200));
    assert_eq!(app.apply(&ticket, result), FeedApply::Applied);
    assert_eq!(app.view("alternate").articles().count(), 1);
    let identity = app.view("beta").articles().next().unwrap().identity;
    assert!(app.select_visible("alternate", identity));
    assert_eq!(
        app.view("alternate").selected().unwrap().observations.len(),
        2
    );

    let refresh = app.start(query).unwrap();
    let result = decode_feed(
        &refresh,
        &response(&refresh, body(&refresh, vec![vec![], vec![]]), 200),
    );
    assert_eq!(app.apply(&refresh, result), FeedApply::Applied);
    assert_eq!(
        app.view("alternate").status(),
        FeedViewStatus::Ready { empty: true }
    );
    assert!(app.view("alternate").selected().is_none());
}

#[test]
fn validated_source_diagnostics_survive_retry_and_never_cross_scope() {
    use siftivra_core::vnext::feed::{SourceDiagnostic, SourceFailureReason};

    let mut app = FeedApplication::default();
    let scope = query("node-a", &["a", "b", "c"]);
    let first = app.start(scope.clone()).unwrap();
    let wire = body(
        &first,
        vec![vec![row("1", "https://example.test/a")], vec![], vec![]],
    );
    assert_eq!(
        app.apply(&first, decode_feed(&first, &response(&first, wire, 200))),
        FeedApply::Applied
    );

    let partial = app.start(scope.clone()).unwrap();
    let mut wire = body(
        &partial,
        vec![vec![row("1", "https://example.test/a")], vec![], vec![]],
    );
    wire["data"].as_array_mut().unwrap().pop();
    wire["meta"]["resolvedSourceCount"] = json!(2);
    wire["meta"]["partial"] = json!(true);
    wire["meta"]["omittedSourceIds"] = json!(["c"]);
    wire["data"][1]["status"] = json!("stale-cache");
    wire["errors"] = json!([
        {"sourceId":"c", "code":"SECRET https://secret.test", "message":"private token"},
        {"sourceId":"c", "code":"SOURCE_NOT_FOUND", "message":"private token"},
        {"sourceId":"c", "code":"FUTURE_ERROR", "message":"private token"},
        {"code":"GLOBAL", "message":"private token"}
    ]);
    let result = decode_feed(&partial, &response(&partial, wire.clone(), 200));
    assert_eq!(
        app.apply(&partial, result),
        FeedApply::Retained(FeedFailure::Partial)
    );
    let expected = vec![
        SourceDiagnostic {
            source_id: "b".into(),
            reason: SourceFailureReason::StaleCache,
            omitted: false,
        },
        SourceDiagnostic {
            source_id: "c".into(),
            reason: SourceFailureReason::Unavailable,
            omitted: true,
        },
    ];
    assert_eq!(app.view("").diagnostics(), expected);
    assert_eq!(app.articles().len(), 1);
    let debug = format!("{:?}", app.view("").diagnostics());
    assert!(
        !debug.contains("private token")
            && !debug.contains("SECRET")
            && !debug.contains("https://")
    );

    let retry = app.start(scope).unwrap();
    app.cancel();
    assert_eq!(app.view("").diagnostics(), expected);
    assert_eq!(
        app.apply(&retry, decode_feed(&retry, &response(&retry, wire, 200))),
        FeedApply::Rejected
    );
    let changed = app.start(query("node-b", &["a"])).unwrap();
    assert!(app.view("").diagnostics().is_empty());
    assert_eq!(
        app.apply(&changed, Err(FeedFailure::Http(503).into())),
        FeedApply::Retained(FeedFailure::Http(503))
    );
    assert!(app.view("").diagnostics().is_empty());
    assert!(app.articles().is_empty());
}

#[test]
fn invalid_payload_cannot_supply_source_diagnostics() {
    let mut app = FeedApplication::default();
    let ticket = app.start(query("node", &["a"])).unwrap();
    let mut wire = body(&ticket, vec![vec![row("1", "https://example.test/a")]]);
    wire["data"][0]["status"] = json!("degraded-cache");
    wire["meta"]["filters"]["limit"] = json!(19);
    assert_eq!(
        app.apply(&ticket, decode_feed(&ticket, &response(&ticket, wire, 200))),
        FeedApply::Retained(FeedFailure::InvalidResponse)
    );
    assert!(app.view("").diagnostics().is_empty());
}

#[test]
fn stale_and_degraded_sources_are_typed_and_do_not_replace_a_complete_feed() {
    use siftivra_core::vnext::feed::{SourceDiagnostic, SourceFailureReason};

    let mut app = FeedApplication::default();
    let scope = query("node", &["a", "b"]);
    let first = app.start(scope.clone()).unwrap();
    let wire = body(
        &first,
        vec![vec![row("1", "https://example.test/a")], vec![]],
    );
    assert_eq!(
        app.apply(&first, decode_feed(&first, &response(&first, wire, 200))),
        FeedApply::Applied
    );

    let retry = app.start(scope).unwrap();
    let mut wire = body(&retry, vec![vec![], vec![]]);
    wire["data"][0]["status"] = json!("degraded-cache");
    wire["data"][1]["status"] = json!("stale-cache");
    assert_eq!(
        app.apply(&retry, decode_feed(&retry, &response(&retry, wire, 200))),
        FeedApply::Retained(FeedFailure::Stale)
    );
    assert_eq!(
        app.view("").diagnostics(),
        [
            SourceDiagnostic {
                source_id: "a".into(),
                reason: SourceFailureReason::DegradedCache,
                omitted: false
            },
            SourceDiagnostic {
                source_id: "b".into(),
                reason: SourceFailureReason::StaleCache,
                omitted: false
            },
        ]
    );
    assert_eq!(app.articles().len(), 1);
}

#[test]
fn unknown_source_codes_remain_generic_and_http_has_no_source() {
    use siftivra_core::vnext::feed::{SourceDiagnostic, SourceFailureReason};

    let mut app = FeedApplication::default();
    let scope = query("node", &["a"]);
    let ticket = app.start(scope.clone()).unwrap();
    let mut wire = body(&ticket, vec![vec![]]);
    wire["meta"]["partial"] = json!(true);
    wire["errors"] = json!([{"sourceId":"a", "code":"FUTURE_SECRET", "message":"private"}]);
    assert_eq!(
        app.apply(&ticket, decode_feed(&ticket, &response(&ticket, wire, 200))),
        FeedApply::Retained(FeedFailure::Partial)
    );
    assert_eq!(
        app.view("").diagnostics(),
        [SourceDiagnostic {
            source_id: "a".into(),
            reason: SourceFailureReason::SourceError,
            omitted: false,
        }]
    );
    let retry = app.start(scope).unwrap();
    assert_eq!(
        app.apply(
            &retry,
            decode_feed(&retry, &response(&retry, json!({}), 503))
        ),
        FeedApply::Retained(FeedFailure::Http(503))
    );
    assert!(app.view("").diagnostics().is_empty());
}

#[test]
fn failures_retain_exact_scope_and_empty_clears() {
    let mut app = FeedApplication::default();
    let q = query("node-a", &["a", "b"]);
    let ticket = app.start(q.clone()).unwrap();
    let wire = body(
        &ticket,
        vec![vec![row("1", "https://example.test/a")], vec![]],
    );
    let result = decode_feed(&ticket, &response(&ticket, wire, 200));
    assert_eq!(app.apply(&ticket, result), FeedApply::Applied);
    let id = app.articles()[0].identity;
    app.selection = Some(id);
    app.anchor = Some(FeedAnchor {
        article: id,
        offset_px: 12,
    });

    let ticket = app.start(q.clone()).unwrap();
    let result = decode_feed(&ticket, &response(&ticket, json!({}), 503));
    assert_eq!(
        app.apply(&ticket, result),
        FeedApply::Retained(FeedFailure::Http(503))
    );
    assert_eq!(app.articles().len(), 1);
    let ticket = app.start(q.clone()).unwrap();
    let mut partial = body(&ticket, vec![vec![], vec![]]);
    partial["meta"]["partial"] = json!(true);
    let result = decode_feed(&ticket, &response(&ticket, partial, 200));
    assert_eq!(
        app.apply(&ticket, result),
        FeedApply::Retained(FeedFailure::Partial)
    );
    let ticket = app.start(q.clone()).unwrap();
    let mut invalid = body(&ticket, vec![vec![], vec![]]);
    invalid["meta"]["filters"]["limit"] = json!(19);
    let result = decode_feed(&ticket, &response(&ticket, invalid, 200));
    assert_eq!(
        app.apply(&ticket, result),
        FeedApply::Retained(FeedFailure::InvalidResponse)
    );
    assert_eq!(app.selection, Some(id));
    let ticket = app.start(q).unwrap();
    let result = decode_feed(
        &ticket,
        &response(&ticket, body(&ticket, vec![vec![], vec![]]), 200),
    );
    assert_eq!(app.apply(&ticket, result), FeedApply::Applied);
    assert!(app.articles().is_empty());
    assert_eq!(app.anchor, None);
    assert_eq!(app.selection, None);
}

#[test]
fn generation_namespace_and_source_changes_fence_responses() {
    let mut app = FeedApplication::default();
    let first = app.start(query("node-a", &["a"])).unwrap();
    let wire = body(&first, vec![vec![row("1", "https://example.test/a")]]);
    assert_eq!(
        app.apply(
            &first,
            decode_feed(&first, &response(&first, wire.clone(), 200))
        ),
        FeedApply::Applied
    );
    let id = app.articles()[0].identity;
    app.selection = Some(id);
    app.anchor = Some(FeedAnchor {
        article: id,
        offset_px: 3,
    });
    let old = app.start(query("node-a", &["a"])).unwrap();
    let changed = app.start(query("node-a", &["a", "b"])).unwrap();
    assert_eq!(app.apply(&old, Ok(vec![])), FeedApply::Rejected);
    let wire = body(
        &changed,
        vec![vec![row("1", "https://example.test/a")], vec![]],
    );
    assert_eq!(
        app.apply(
            &changed,
            decode_feed(&changed, &response(&changed, wire, 200))
        ),
        FeedApply::Applied
    );
    assert_eq!(app.selection, Some(id));
    assert_eq!(app.anchor.unwrap().offset_px, 3);
    let other = app.start(query("node-b", &["a"])).unwrap();
    assert!(app.articles().is_empty());
    assert_eq!(app.selection, None);
    assert_eq!(app.apply(&changed, Ok(vec![])), FeedApply::Rejected);
    let mut wrong_id = response(&other, body(&other, vec![vec![]]), 200);
    wrong_id.request_id = RequestId::new(old.generation());
    assert_eq!(
        decode_feed(&other, &wrong_id),
        Err(FeedFailure::InvalidResponse.into())
    );
}

#[test]
fn aliases_and_early_milliseconds_round_trip() {
    let mut app = FeedApplication::default();
    let q = feed_query(
        FeedScope::new("node", "account", "profile").unwrap(),
        ["github".into(), "github-trending-today".into()],
        Some(12_345),
        10,
    );
    assert_eq!(q.sources.len(), 1);
    assert!(q.sources.contains("github-trending-today"));
    let ticket = app.start(q).unwrap();
    assert_eq!(
        normalize_history_since(&batch_request(&ticket).since.unwrap()).unwrap(),
        json!(12_345)
    );
    let mut wire = body(&ticket, vec![vec![]]);
    wire["meta"]["filters"]["since"] = json!(12_345);
    assert!(decode_feed(&ticket, &response(&ticket, wire, 200)).is_ok());
}

#[test]
fn source_and_time_echo_are_required_and_failures_do_not_cross_queries() {
    let mut app = FeedApplication::default();
    let original = query("node", &["a"]);
    let ticket = app.start(original.clone()).unwrap();
    let wire = body(&ticket, vec![vec![row("1", "https://example.test/a")]]);
    assert_eq!(
        app.apply(&ticket, decode_feed(&ticket, &response(&ticket, wire, 200))),
        FeedApply::Applied
    );
    for field in ["sourceIds", "since"] {
        let ticket = app.start(original.clone()).unwrap();
        let mut wire = body(&ticket, vec![vec![]]);
        wire["meta"]["filters"][field] = if field == "sourceIds" {
            json!(["b"])
        } else {
            json!(SINCE + 1)
        };
        assert_eq!(
            app.apply(&ticket, decode_feed(&ticket, &response(&ticket, wire, 200))),
            FeedApply::Retained(FeedFailure::InvalidResponse)
        );
        assert_eq!(app.articles().len(), 1);
    }
    let other = app.start(query("node", &["b"])).unwrap();
    assert_eq!(
        app.apply(&other, Err(FeedFailure::Http(503).into())),
        FeedApply::Retained(FeedFailure::Http(503))
    );
    assert!(app.articles().is_empty());
    let retry = app.start(original).unwrap();
    assert_eq!(app.articles().len(), 1);
    app.cancel();
    assert_eq!(app.apply(&retry, Ok(vec![])), FeedApply::Rejected);
}

#[test]
fn extra_date_orders_rows_and_tickets_belong_to_their_application() {
    let mut first = FeedApplication::default();
    let mut second = FeedApplication::default();
    let ticket = first.start(query("node", &["a"])).unwrap();
    let other = second.start(query("node", &["a"])).unwrap();
    assert_eq!(first.apply(&other, Ok(vec![])), FeedApply::Rejected);
    let mut earlier = row("1", "https://example.test/a");
    earlier.as_object_mut().unwrap().remove("pubDate");
    earlier["extra"] = json!({"date": SINCE + 1});
    let wire = body(
        &ticket,
        vec![vec![earlier, row("2", "https://example.test/z")]],
    );
    assert_eq!(
        first.apply(&ticket, decode_feed(&ticket, &response(&ticket, wire, 200))),
        FeedApply::Applied
    );
    assert_eq!(
        first.articles()[0].canonical_url.as_str(),
        "https://example.test/z"
    );
    assert_eq!(
        first.articles()[1].observations[0].published_at_ms,
        Some(SINCE + 1)
    );
}

#[test]
fn invalid_explicit_query_does_not_start() {
    let mut app = FeedApplication::default();
    assert!(app.start(query("node", &[])).is_none());
    let mut q = query("node", &["a"]);
    q.limit = 31;
    assert!(app.start(q).is_none());
}

#[test]
fn request_builder_preserves_millisecond_boundaries() {
    let mut app = FeedApplication::default();
    for ms in [1, 12_345, 99_999_999_999, 100_000_000_000, SINCE] {
        let ticket = app
            .start(feed_query(
                FeedScope::new("node", "account", "profile").unwrap(),
                ["a".into()],
                Some(ms),
                20,
            ))
            .unwrap();
        let request = build_source_batch_request(
            RequestId::new(ticket.generation()),
            crate::FIXTURE_BASE_URL,
            &batch_request(&ticket),
        )
        .unwrap();
        let payload: Value = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(normalize_history_since(&payload["since"]), Some(json!(ms)));
        assert_eq!(payload["sources"], json!(["a"]));
        assert_eq!(payload["limit"], json!(20));
    }
}
