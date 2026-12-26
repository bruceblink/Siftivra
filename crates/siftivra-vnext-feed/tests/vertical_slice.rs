use serde_json::{Value, json};
use siftivra_api::{FixtureResponse, FixtureTransport, HttpResponse, HttpTransport, RequestId};
use siftivra_core::vnext::{ArticleIdentity, CanonicalArticleUrl};
use siftivra_vnext_feed::{
    ApplyOutcome, FeedFailure, FeedModel, FeedScope, FeedStatus, FeedTicket, RemoteId,
    ScopeIdentity, ScrollAnchor,
    latestnews::{build_request, decode_response, explicit_scope, transport_unavailable},
};

const FIXTURE: &str = include_str!("fixtures/explicit-feed.json");
const SINCE: u64 = 1_700_000_000_000;

fn identity() -> ScopeIdentity {
    ScopeIdentity::new("node-a", "synthetic-account", "profile-a", "latestnews").unwrap()
}

fn scope() -> FeedScope {
    explicit_scope(
        "https://fixture.test",
        identity(),
        vec!["beta".into(), "alpha".into()],
        Some(&json!(SINCE)),
        20,
    )
    .unwrap()
}

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

fn response(ticket: &FeedTicket, status: u16, value: &Value) -> HttpResponse {
    let request = build_request(ticket).unwrap();
    // Route the real shared request builder's URL; FixtureTransport only has
    // in-memory routes, so no HTTP socket or external network is involved.
    let mut transport = FixtureTransport::new().route(
        request.method,
        request.url.clone(),
        FixtureResponse::new(status, serde_json::to_vec(value).unwrap()),
    );
    transport.send(request).unwrap()
}

fn apply(model: &mut FeedModel, ticket: &FeedTicket, status: u16, value: &Value) -> ApplyOutcome {
    let response = response(ticket, status, value);
    model.apply(decode_response(ticket, &response).unwrap())
}

fn id(url: &str) -> ArticleIdentity {
    CanonicalArticleUrl::parse(url).unwrap().identity()
}

fn complete_model() -> FeedModel {
    let mut model = FeedModel::default();
    let ticket = model.start(scope()).unwrap();
    assert_eq!(
        apply(&mut model, &ticket, 200, &fixture()),
        ApplyOutcome::Replaced
    );
    model
}

fn empty_batch() -> Value {
    let mut input = fixture();
    for source in input["data"].as_array_mut().unwrap() {
        source["items"] = json!([]);
        source["status"] = json!("empty");
    }
    input["meta"]["itemCount"] = json!(0);
    input["meta"]["unfilteredItemCount"] = json!(0);
    input
}

fn partial_batch() -> Value {
    let mut input = fixture();
    input["data"].as_array_mut().unwrap().pop();
    input["meta"]["partial"] = json!(true);
    input["meta"]["omittedSourceIds"] = json!(["beta"]);
    input["meta"]["resolvedSourceCount"] = json!(1);
    input["meta"]["itemCount"] = json!(2);
    input["meta"]["unfilteredItemCount"] = json!(2);
    input["errors"] =
        json!([{"sourceId":"beta", "code":"SOURCE_UNAVAILABLE", "message":"synthetic failure"}]);
    input
}

#[test]
fn typed_fixture_preserves_all_observations_and_separates_wire_id_from_identity() {
    let model = complete_model();
    assert_eq!(model.status(), FeedStatus::Ready);
    let snapshot = model.snapshot().unwrap();
    assert_eq!(snapshot.generated_at_ms, Some(1_700_000_004_000));
    assert_eq!(snapshot.scope(), &scope());
    assert_eq!(snapshot.scope().endpoint(), "https://fixture.test");
    assert_eq!(snapshot.scope().identity().node(), "node-a");
    assert_eq!(snapshot.scope().identity().account(), "synthetic-account");
    assert_eq!(snapshot.scope().identity().profile(), "profile-a");
    assert_eq!(snapshot.scope().identity().namespace(), "latestnews");
    assert_eq!(snapshot.scope().source_ids(), ["alpha", "beta"]);
    assert!(!format!("{snapshot:?}").contains("fixture.test"));
    assert_eq!(snapshot.articles.len(), 4);
    assert_eq!(
        snapshot
            .articles
            .iter()
            .map(|a| a.observations().len())
            .sum::<usize>(),
        6
    );
    let release = snapshot
        .articles
        .iter()
        .find(|a| a.identity == id("https://example.test/release"))
        .unwrap();
    assert_eq!(
        release
            .observations()
            .iter()
            .map(|o| o.source_id.as_str())
            .collect::<Vec<_>>(),
        ["alpha", "beta"]
    );
    assert_eq!(
        release.observations()[0].remote_id,
        RemoteId::Text("reused-id".into())
    );
    assert_eq!(
        release.observations()[1].remote_id,
        RemoteId::Text("different-id".into())
    );
    assert_eq!(
        release.observations()[0].original_url,
        "https://EXAMPLE.test:443/release"
    );
    assert_eq!(
        release.observations()[1].published_at_ms,
        Some(1_700_000_002_000)
    );
    let analysis = snapshot
        .articles
        .iter()
        .find(|a| a.identity == id("https://example.test/analysis"))
        .unwrap();
    assert_ne!(release.identity, analysis.identity);
    assert_eq!(
        analysis.representative().remote_id,
        RemoteId::Text("reused-id".into())
    );
    let paper = snapshot
        .articles
        .iter()
        .find(|a| a.identity == id("https://example.test/paper"))
        .unwrap();
    assert_eq!(
        paper.observations()[0].remote_id,
        RemoteId::Text("7".into())
    );
    assert_eq!(
        paper.observations()[1].remote_id,
        RemoteId::Number("7".into())
    );
    assert_eq!(
        paper.representative().published_at_ms,
        Some(1_700_000_002_000)
    );
    assert_eq!(
        snapshot.articles.last().unwrap().identity,
        id("https://example.test/older")
    );
    assert!(!format!("{release:?}").contains("example.test"));
    assert!(!format!("{release:?}").contains("Release from alpha"));
}

#[test]
fn source_and_row_permutations_do_not_change_equal_time_order_or_representative() {
    let mut model = complete_model();
    let before = model.snapshot().unwrap().clone();
    let mut reversed = fixture();
    reversed["data"].as_array_mut().unwrap().reverse();
    reversed["meta"]["filters"]["sourceIds"]
        .as_array_mut()
        .unwrap()
        .reverse();
    for source in reversed["data"].as_array_mut().unwrap() {
        source["items"].as_array_mut().unwrap().reverse();
    }
    let ticket = model.start(scope()).unwrap();
    assert_eq!(
        apply(&mut model, &ticket, 200, &reversed),
        ApplyOutcome::Replaced
    );
    assert_eq!(model.snapshot(), Some(&before));
    let first_three = &before.articles[..3];
    assert!(
        first_three
            .windows(2)
            .all(|pair| pair[0].identity < pair[1].identity)
    );
}

#[test]
fn same_scope_refresh_preserves_selection_and_anchor_despite_inserted_new_item() {
    let mut model = complete_model();
    let previous_id = model.snapshot_id().unwrap();
    let release = id("https://example.test/release");
    let anchor = ScrollAnchor {
        article: release,
        offset: 16,
    };
    assert!(model.set_position(previous_id, Some(release), Some(anchor)));
    let ticket = model.start(scope()).unwrap();
    assert_eq!(model.status(), FeedStatus::Loading);
    assert_eq!(model.snapshot_id(), Some(previous_id));
    let mut updated = fixture();
    updated["data"][0]["items"].as_array_mut().unwrap().push(
        json!({"id":"new", "title":"Newest", "url":"https://example.test/new", "pubDate":1700000008000u64})
    );
    updated["meta"]["itemCount"] = json!(7);
    updated["meta"]["unfilteredItemCount"] = json!(7);
    assert_eq!(
        apply(&mut model, &ticket, 200, &updated),
        ApplyOutcome::Replaced
    );
    assert_eq!(
        model.snapshot().unwrap().articles[0].identity,
        id("https://example.test/new")
    );
    assert_eq!(model.selected(), Some(release));
    assert_eq!(model.anchor(), Some(anchor));
    assert!(!model.set_position(previous_id, None, None)); // old UI event
    assert_eq!(model.anchor(), Some(anchor));
}

#[test]
fn empty_is_not_stale_fallback_and_removes_selection_and_anchor() {
    let mut model = complete_model();
    let release = id("https://example.test/release");
    assert!(model.set_position(
        model.snapshot_id().unwrap(),
        Some(release),
        Some(ScrollAnchor {
            article: release,
            offset: 9
        })
    ));
    let ticket = model.start(scope()).unwrap();
    assert_eq!(
        apply(&mut model, &ticket, 200, &empty_batch()),
        ApplyOutcome::Replaced
    );
    assert_eq!(model.status(), FeedStatus::Empty { cached: false });
    assert!(model.snapshot().unwrap().articles.is_empty());
    assert_eq!(model.selected(), None);
    assert_eq!(model.anchor(), None);
}

#[test]
fn partial_unavailable_and_invalid_are_not_empty_and_never_replace_complete_snapshot() {
    let mut model = complete_model();
    let before = model.snapshot().unwrap().clone();
    let saved_snapshot_id = model.snapshot_id();
    let ticket = model.start(scope()).unwrap();
    assert_eq!(
        apply(&mut model, &ticket, 200, &partial_batch()),
        ApplyOutcome::Retained
    );
    assert_eq!(model.status(), FeedStatus::Partial);
    assert_eq!(model.diagnostics().omitted_sources, ["beta"]);
    assert_eq!(model.diagnostics().diagnosed_sources, ["beta"]);
    assert_eq!(model.snapshot(), Some(&before));

    let ticket = model.start(scope()).unwrap();
    assert_eq!(
        apply(&mut model, &ticket, 503, &json!({"error":"unavailable"})),
        ApplyOutcome::Retained
    );
    assert_eq!(
        model.status(),
        FeedStatus::Unavailable(FeedFailure::Http(503))
    );
    assert_eq!(model.snapshot(), Some(&before));

    let ticket = model.start(scope()).unwrap();
    let mut invalid = fixture();
    invalid["meta"]["filters"]["limit"] = json!(19);
    assert_eq!(
        apply(&mut model, &ticket, 200, &invalid),
        ApplyOutcome::Retained
    );
    assert_eq!(
        model.status(),
        FeedStatus::Unavailable(FeedFailure::InvalidResponse)
    );
    assert_eq!(model.snapshot(), Some(&before));
    assert_eq!(model.snapshot_id(), saved_snapshot_id);

    let ticket = model.start(scope()).unwrap();
    assert_eq!(
        model.apply(transport_unavailable(&ticket)),
        ApplyOutcome::Retained
    );
    assert_eq!(
        model.status(),
        FeedStatus::Unavailable(FeedFailure::Transport)
    );
    assert_eq!(model.snapshot(), Some(&before));
}

#[test]
fn undocumented_omission_and_invalid_v0_url_do_not_replace_snapshot() {
    let mut model = complete_model();
    let before = model.snapshot().unwrap().clone();
    let mut missing = partial_batch();
    missing["errors"] = json!([{"code":"UNAVAILABLE","message":"generic failure"}]);
    let ticket = model.start(scope()).unwrap();
    assert_eq!(
        apply(&mut model, &ticket, 200, &missing),
        ApplyOutcome::Retained
    );
    assert_eq!(
        model.status(),
        FeedStatus::Unavailable(FeedFailure::InvalidResponse)
    );
    assert_eq!(model.snapshot(), Some(&before));

    let mut invalid = fixture();
    // The legacy wire validator permits surrounding spaces. V0 intentionally
    // rejects them; a contract-valid string must not become a wrong identity.
    invalid["data"][0]["items"][0]["url"] = json!(" https://example.test/release");
    let ticket = model.start(scope()).unwrap();
    assert_eq!(
        apply(&mut model, &ticket, 200, &invalid),
        ApplyOutcome::Retained
    );
    assert_eq!(
        model.status(),
        FeedStatus::Unavailable(FeedFailure::InvalidIdentity)
    );
    assert_eq!(model.snapshot(), Some(&before));
}

#[test]
fn degraded_cache_is_diagnostic_not_complete_and_cache_is_marked() {
    let mut model = complete_model();
    let before = model.snapshot().unwrap().clone();
    let mut data = fixture();
    data["data"][1]["status"] = json!("stale-cache");
    let ticket = model.start(scope()).unwrap();
    assert_eq!(
        apply(&mut model, &ticket, 200, &data),
        ApplyOutcome::Retained
    );
    assert_eq!(model.status(), FeedStatus::Degraded);
    assert_eq!(model.snapshot(), Some(&before));
    data["data"][1]["status"] = json!("cache");
    let ticket = model.start(scope()).unwrap();
    assert_eq!(
        apply(&mut model, &ticket, 200, &data),
        ApplyOutcome::Replaced
    );
    assert_eq!(model.status(), FeedStatus::Cached);
    let mut cached_empty = empty_batch();
    cached_empty["data"][1]["status"] = json!("cache");
    let ticket = model.start(scope()).unwrap();
    assert_eq!(
        apply(&mut model, &ticket, 200, &cached_empty),
        ApplyOutcome::Replaced
    );
    assert_eq!(model.status(), FeedStatus::Empty { cached: true });
    assert!(model.snapshot().unwrap().articles.is_empty());
}

#[test]
fn source_switch_and_same_scope_generation_reject_late_and_duplicate_responses() {
    let mut model = complete_model();
    let old = model.start(scope()).unwrap();
    let old_response = response(&old, 200, &fixture());
    let different = explicit_scope(
        "https://fixture.test",
        identity(),
        vec!["beta".into()],
        Some(&json!(SINCE)),
        20,
    )
    .unwrap();
    let new = model.start(different.clone()).unwrap();
    assert!(model.snapshot().is_none());
    assert_eq!(
        model.apply(decode_response(&old, &old_response).unwrap()),
        ApplyOutcome::IgnoredStale
    );
    assert_eq!(model.status(), FeedStatus::Loading);
    assert_eq!(model.scope(), Some(&different));
    assert!(decode_response(&new, &old_response).is_err());

    let mut beta_only = fixture();
    beta_only["data"].as_array_mut().unwrap().remove(0);
    beta_only["meta"]["requestedSourceCount"] = json!(1);
    beta_only["meta"]["resolvedSourceCount"] = json!(1);
    beta_only["meta"]["itemCount"] = json!(4);
    beta_only["meta"]["unfilteredItemCount"] = json!(4);
    beta_only["meta"]["filters"]["sourceIds"] = json!(["beta"]);
    let newer = model.start(different).unwrap();
    assert_eq!(
        apply(&mut model, &new, 200, &beta_only),
        ApplyOutcome::IgnoredStale
    );
    assert_eq!(
        apply(&mut model, &newer, 200, &beta_only),
        ApplyOutcome::Replaced
    );
    assert_eq!(
        apply(&mut model, &newer, 200, &beta_only),
        ApplyOutcome::IgnoredStale
    );
    assert_eq!(model.snapshot().unwrap().sources.len(), 1);
    assert_eq!(model.snapshot().unwrap().sources[0].source_id, "beta");
}

#[test]
fn all_partition_dimensions_and_query_changes_drop_old_view_before_failure() {
    let endpoint = "https://fixture.test";
    let options = [
        (
            "https://other.test",
            identity(),
            vec!["alpha", "beta"],
            SINCE,
            20,
        ),
        (
            endpoint,
            ScopeIdentity::new("node-b", "synthetic-account", "profile-a", "latestnews").unwrap(),
            vec!["alpha", "beta"],
            SINCE,
            20,
        ),
        (
            endpoint,
            ScopeIdentity::new("node-a", "other-account", "profile-a", "latestnews").unwrap(),
            vec!["alpha", "beta"],
            SINCE,
            20,
        ),
        (
            endpoint,
            ScopeIdentity::new("node-a", "synthetic-account", "profile-b", "latestnews").unwrap(),
            vec!["alpha", "beta"],
            SINCE,
            20,
        ),
        (
            endpoint,
            ScopeIdentity::new(
                "node-a",
                "synthetic-account",
                "profile-a",
                "other-namespace",
            )
            .unwrap(),
            vec!["alpha", "beta"],
            SINCE,
            20,
        ),
        (endpoint, identity(), vec!["alpha"], SINCE, 20),
        (endpoint, identity(), vec!["alpha", "beta"], SINCE + 1, 20),
        (endpoint, identity(), vec!["alpha", "beta"], SINCE, 10),
    ];
    for (endpoint, identity, sources, since, limit) in options {
        let mut model = complete_model();
        let release = id("https://example.test/release");
        let previous_id = model.snapshot_id().unwrap();
        assert!(model.set_position(
            previous_id,
            Some(release),
            Some(ScrollAnchor {
                article: release,
                offset: 1
            })
        ));
        let new_scope = explicit_scope(
            endpoint,
            identity,
            sources.into_iter().map(str::to_owned).collect(),
            Some(&json!(since)),
            limit,
        )
        .unwrap();
        let ticket = model.start(new_scope).unwrap();
        assert!(model.snapshot().is_none());
        assert_eq!(model.selected(), None);
        assert_eq!(model.anchor(), None);
        assert!(!model.set_position(previous_id, Some(release), None));
        assert_eq!(
            model.apply(transport_unavailable(&ticket)),
            ApplyOutcome::Retained
        );
        assert!(model.snapshot().is_none());
    }
}

#[test]
fn cross_instance_close_and_mismatched_transport_ids_cannot_commit() {
    let mut left = FeedModel::default();
    let mut right = FeedModel::default();
    let first = left.start(scope()).unwrap();
    let second = right.start(scope()).unwrap();
    assert_ne!(first.id(), second.id());
    let res = response(&first, 200, &fixture());
    assert_eq!(
        right.apply(decode_response(&first, &res).unwrap()),
        ApplyOutcome::IgnoredStale
    );
    assert_eq!(right.status(), FeedStatus::Loading);
    let mut mismatch = res.clone();
    mismatch.request_id = RequestId::new(second.id());
    assert!(decode_response(&first, &mismatch).is_err());
    left.close();
    let new = left.start(scope()).unwrap();
    assert_ne!(first.id(), new.id());
    assert_eq!(
        left.apply(decode_response(&first, &res).unwrap()),
        ApplyOutcome::IgnoredStale
    );
    assert!(left.snapshot().is_none());
}

#[test]
fn request_normalizes_source_alias_time_and_limit_without_early_millisecond_reinterpretation() {
    let early = json!("1970-01-01T00:00:01.001Z");
    let key = explicit_scope(
        "https://FIXTURE.test:443/",
        identity(),
        vec!["github".into()],
        Some(&early),
        101,
    )
    .unwrap();
    let equivalent = explicit_scope(
        "https://fixture.test",
        identity(),
        vec!["github-trending-today".into()],
        Some(&json!("1970-01-01T01:00:01.001+01:00")),
        100,
    )
    .unwrap();
    assert_eq!(key, equivalent);
    assert_eq!(key.since_ms(), Some(1001));
    let mut model = FeedModel::default();
    let t = model.start(key).unwrap();
    let request = build_request(&t).unwrap();
    let body: Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(request.url, "https://fixture.test/api/v1/sources/batch");
    assert_eq!(body["sources"], json!(["github-trending-today"]));
    assert_eq!(body["since"], early);
    assert_eq!(body["limit"], 100);
    let early_reply = json!({
        "data": [{"id":"github-trending-today", "status":"empty", "updatedTime":1700000003000u64, "items":[]}],
        "meta": {"generatedAt":1700000004000u64, "requestedSourceCount":1,
            "resolvedSourceCount":1, "partial":false, "omittedSourceIds":[],
            "itemCount":0, "unfilteredItemCount":0, "filters":{"sourceIds":["github-trending-today"],"columns":[],"types":[],"since":1001,"limit":100}},
        "errors":[]
    });
    assert_eq!(
        apply(&mut model, &t, 200, &early_reply),
        ApplyOutcome::Replaced
    );
    assert_eq!(model.status(), FeedStatus::Empty { cached: false });
    assert!(
        explicit_scope(
            "https://fixture.test",
            identity(),
            vec!["github".into(), "github-trending-today".into()],
            None,
            20
        )
        .is_err()
    );
    assert!(explicit_scope("https://fixture.test", identity(), vec![], None, 20).is_err());
    assert!(
        explicit_scope(
            "https://user@fixture.test",
            identity(),
            vec!["a".into()],
            None,
            20
        )
        .is_err()
    );
}

#[test]
fn unknown_time_unfiltered_not_fabricated_and_partial_without_snapshot_not_empty() {
    let mut model = FeedModel::default();
    let no_time_scope = explicit_scope(
        "https://fixture.test",
        identity(),
        vec!["alpha".into(), "beta".into()],
        None,
        20,
    )
    .unwrap();
    let mut data = fixture();
    data["meta"]["filters"]
        .as_object_mut()
        .unwrap()
        .remove("since");
    data["data"][0]["items"][0]["pubDate"] = json!("unknown");
    data["data"][1]["items"][0]["pubDate"] = json!("unknown");
    let ticket = model.start(no_time_scope).unwrap();
    assert_eq!(
        apply(&mut model, &ticket, 200, &data),
        ApplyOutcome::Replaced
    );
    let release = model.snapshot().unwrap().articles.last().unwrap();
    assert_eq!(release.identity, id("https://example.test/release"));
    assert_eq!(release.representative().published_at_ms, None);
    let mut model = FeedModel::default();
    let t = model.start(scope()).unwrap();
    assert_eq!(
        apply(&mut model, &t, 200, &partial_batch()),
        ApplyOutcome::Retained
    );
    assert_eq!(model.status(), FeedStatus::Partial);
    assert!(model.snapshot().is_none());
}

#[test]
fn explicit_unknown_source_requires_diagnostic_even_if_absent_from_selected_ids() {
    let mut model = FeedModel::default();
    let mut partial = partial_batch();
    // The wire contract permits an unknown explicit source to be absent from
    // selected IDs only when it has a source-specific diagnostic.
    partial["meta"]["filters"]["sourceIds"] = json!(["alpha"]);
    partial["meta"]["omittedSourceIds"] = json!([]);
    let t = model.start(scope()).unwrap();
    assert_eq!(apply(&mut model, &t, 200, &partial), ApplyOutcome::Retained);
    assert_eq!(model.status(), FeedStatus::Partial);
    assert_eq!(model.diagnostics().omitted_sources, ["beta"]);
    assert!(model.snapshot().is_none());
    partial["errors"] = json!([{"code":"UNKNOWN_SOURCE","message":"synthetic"}]);
    let t = model.start(scope()).unwrap();
    assert_eq!(apply(&mut model, &t, 200, &partial), ApplyOutcome::Retained);
    assert_eq!(
        model.status(),
        FeedStatus::Unavailable(FeedFailure::InvalidResponse)
    );
}

#[test]
fn mismatched_time_echo_and_malformed_body_cannot_masquerade_as_empty() {
    let mut model = complete_model();
    let before = model.snapshot().unwrap().clone();
    let mut invalid = fixture();
    invalid["meta"]["filters"]["since"] = json!(SINCE + 1);
    let t = model.start(scope()).unwrap();
    assert_eq!(apply(&mut model, &t, 200, &invalid), ApplyOutcome::Retained);
    assert_eq!(
        model.status(),
        FeedStatus::Unavailable(FeedFailure::InvalidResponse)
    );
    let t = model.start(scope()).unwrap();
    let mut res = response(&t, 200, &fixture());
    res.body = b"{not-json".to_vec();
    assert_eq!(
        model.apply(decode_response(&t, &res).unwrap()),
        ApplyOutcome::Retained
    );
    assert_eq!(
        model.status(),
        FeedStatus::Unavailable(FeedFailure::InvalidResponse)
    );
    assert_eq!(model.snapshot(), Some(&before));
}

#[test]
fn scope_capacity_and_invalid_position_fail_closed() {
    assert!(
        explicit_scope(
            "https://fixture.test",
            identity(),
            (0..101).map(|id| format!("source-{id}")).collect(),
            None,
            20
        )
        .is_err()
    );
    assert!(ScopeIdentity::new("node", "account", "", "namespace").is_err());
    let mut model = complete_model();
    let visible = id("https://example.test/release");
    let unknown = id("https://example.test/unknown");
    let current = model.snapshot_id().unwrap();
    let anchor = ScrollAnchor {
        article: visible,
        offset: 15,
    };
    assert!(model.set_position(current, Some(visible), Some(anchor)));
    assert!(!model.set_position(current, Some(unknown), None));
    assert!(!model.set_position(
        current,
        None,
        Some(ScrollAnchor {
            article: unknown,
            offset: 0
        })
    ));
    assert_eq!(model.selected(), Some(visible));
    assert_eq!(model.anchor(), Some(anchor));
    let mut data = fixture();
    data["data"][0]["items"].as_array_mut().unwrap().remove(0);
    data["data"][1]["items"].as_array_mut().unwrap().remove(0);
    data["meta"]["itemCount"] = json!(4);
    data["meta"]["unfilteredItemCount"] = json!(4);
    let t = model.start(scope()).unwrap();
    assert_eq!(apply(&mut model, &t, 200, &data), ApplyOutcome::Replaced);
    assert!(!model.snapshot().unwrap().articles.is_empty());
    assert_eq!(model.selected(), None);
    assert_eq!(model.anchor(), None);
}
