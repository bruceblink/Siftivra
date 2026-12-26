use std::sync::Arc;

use siftivra_core::vnext::feed::{FeedSourceStatus, FeedSourceUpdate};

use super::*;

#[test]
fn complete_batch_preserves_source_updates_including_empty_and_unknown_time() {
    let mut app = FeedApplication::default();
    let ticket = app.start(query("node", &["a", "b", "c"])).unwrap();
    let mut wire = body(
        &ticket,
        vec![
            vec![row("1", "https://example.test/a")],
            vec![row("2", "https://example.test/b")],
            vec![],
        ],
    );
    wire["data"][0]["updatedTime"] = json!(1234);
    wire["data"][1]["status"] = json!("cache");
    wire["data"][1]["updatedTime"] = json!("2026-01-01T00:00:00Z");
    wire["data"][2]["status"] = json!("empty");
    wire["data"][2]["updatedTime"] = json!("unknown");
    let read = decode_feed_for_request(
        ticket.query(),
        &response(&ticket, wire, 200),
        RequestId::new(ticket.generation()),
    )
    .unwrap();
    assert_eq!(read.observations.len(), 2);
    for (source, status, updated_at_ms) in [
        ("a", FeedSourceStatus::Fetched, Some(1234)),
        ("b", FeedSourceStatus::Cached, Some(1_767_225_600_000)),
        ("c", FeedSourceStatus::Empty, None),
    ] {
        assert_eq!(
            read.source_updates[source],
            FeedSourceUpdate {
                status,
                updated_at_ms
            }
        );
    }
}

#[test]
fn padded_validated_source_ids_match_the_query_in_rows_and_updates() {
    let mut app = FeedApplication::default();
    let ticket = app.start(query("node", &["a"])).unwrap();
    let mut wire = body(&ticket, vec![vec![row("1", "https://example.test/a")]]);
    wire["data"][0]["id"] = json!(" a ");
    wire["meta"]["filters"]["sourceIds"] = json!([" a "]);
    let read = decode_feed_for_request(
        ticket.query(),
        &response(&ticket, wire, 200),
        RequestId::new(ticket.generation()),
    )
    .unwrap();
    assert_eq!(read.observations[0].source_id, "a");
    assert!(read.source_updates.contains_key("a"));
    assert_eq!(
        app.apply_read(&ticket, Ok(read), Arc::default()),
        FeedApply::Applied
    );
}

#[test]
fn stale_and_partial_results_do_not_return_new_updates() {
    let mut app = FeedApplication::default();
    let ticket = app.start(query("node", &["a", "b"])).unwrap();
    let mut wire = body(
        &ticket,
        vec![vec![row("1", "https://example.test/a")], vec![]],
    );
    wire["data"][1]["status"] = json!("stale-cache");
    let decode = |wire| {
        decode_feed_for_request(
            ticket.query(),
            &response(&ticket, wire, 200),
            RequestId::new(ticket.generation()),
        )
    };
    assert_eq!(
        decode(wire.clone()).unwrap_err().failure,
        FeedFailure::Stale
    );
    wire["meta"]["partial"] = json!(true);
    assert_eq!(decode(wire).unwrap_err().failure, FeedFailure::Partial);
}
