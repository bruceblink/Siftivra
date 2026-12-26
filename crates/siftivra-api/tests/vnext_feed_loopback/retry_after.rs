//! Exercise server-directed retry waits through the native HTTP adapter.

use super::session::finish;
use super::*;
use siftivra_api::vnext_feed::session::{ConnectionStatus, FeedSession, FeedSessionError};
use siftivra_core::vnext::feed::FeedAnchor;

const DELAY_SECONDS: u8 = 23;
const HTTP_DATE: u8 = 24;
const INVALID_HEADER: u8 = 25;
const DUPLICATE_HEADER: u8 = 26;

pub(super) fn is_limited(mode: u8) -> bool {
    matches!(
        mode,
        DELAY_SECONDS | HTTP_DATE | INVALID_HEADER | DUPLICATE_HEADER
    )
}

pub(super) fn response(mode: u8) -> (u16, Value) {
    let status = if matches!(mode, DELAY_SECONDS | INVALID_HEADER) {
        429
    } else {
        503
    };
    (status, json!({"error": "synthetic retry response"}))
}

pub(super) fn headers(mode: u8) -> String {
    match mode {
        DELAY_SECONDS => "rEtRy-AfTeR: 2\r\n".into(),
        HTTP_DATE => "Retry-After: Sat, 06 Nov 2094 08:49:37 GMT\r\n".into(),
        INVALID_HEADER => "Retry-After: later\r\n".into(),
        DUPLICATE_HEADER => "Retry-After: 60\r\nretry-after: 120\r\n".into(),
        _ => String::new(),
    }
}

fn connect(session: &mut FeedSession, wakes: &Receiver<()>, server: &Server) {
    session
        .connect(server.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    finish(session, wakes);
    assert_eq!(session.connection_status(), ConnectionStatus::Connected);
}

fn refresh(session: &mut FeedSession, wakes: &Receiver<()>, server: &Server) {
    session
        .refresh(&server.endpoint, ["b".into()], Some(SINCE), 20)
        .unwrap();
    finish(session, wakes);
}

fn assert_b_query(server: &Server, count: usize) {
    let requests = server.requests.lock().unwrap();
    let batches: Vec<_> = requests
        .iter()
        .filter(|request| request.path == BATCH)
        .collect();
    assert_eq!(batches.len(), count);
    for request in batches {
        assert_eq!(request.method, "POST");
        let payload: Value = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(payload["sources"], json!(["b"]));
        assert_eq!(payload["since"], json!(SINCE));
        assert_eq!(payload["limit"], 20);
    }
}

fn assert_wait(error: FeedSessionError) {
    assert!(matches!(
        error,
        FeedSessionError::Read(ReadError::RetryAfter(remaining)) if !remaining.is_zero()
    ));
}

#[test]
fn retry_after_waits_without_losing_the_original_query_or_reading_position() {
    let server = Server::start("node-a", None);
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    connect(&mut session, &wakes, &server);
    refresh(&mut session, &wakes, &server);
    let previous = session.feed().articles().to_vec();
    let selected = previous[0].identity;
    assert!(session.select_visible("", selected));
    let anchor = FeedAnchor {
        article: selected,
        offset_px: 23,
    };
    assert!(session.set_anchor(Some(anchor)));

    server.mode.store(DELAY_SECONDS, Ordering::Release);
    session.retry(&server.endpoint).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(
        session.feed().view("").status(),
        FeedViewStatus::Failed {
            failure: FeedFailure::Http(429),
            retained: true,
        }
    );
    assert_eq!(session.feed().articles(), previous);
    assert_eq!(
        session.feed().view("").selected().unwrap().identity,
        selected
    );
    assert_eq!(session.feed().anchor, Some(anchor));
    server.mode.store(0, Ordering::Release);

    let alias = format!("{}/", server.endpoint);
    assert_wait(session.retry(&alias).unwrap_err());
    assert_wait(
        session
            .refresh(&server.endpoint, ["a".into()], Some(SINCE + 1), 7)
            .unwrap_err(),
    );
    assert_eq!(session.feed().articles(), previous);
    assert_eq!(session.feed().anchor, Some(anchor));
    assert_b_query(&server, 2);

    let remaining = session.retry_after(&alias).expect("active server wait");
    assert!(remaining <= Duration::from_secs(2));
    thread::sleep(remaining + Duration::from_millis(20));
    assert_eq!(session.retry_after(&server.endpoint), None);
    // No request is scheduled automatically when the wait ends.
    assert_b_query(&server, 2);
    session.retry(&alias).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.feed().articles(), previous);
    assert_eq!(session.feed().anchor, Some(anchor));
    assert_b_query(&server, 3);
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn http_date_wait_is_scoped_to_the_endpoint_across_service_switches() {
    let first = Server::start("node-a", None);
    let second = Server::start("node-b", None);
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    connect(&mut session, &wakes, &first);
    refresh(&mut session, &wakes, &first);
    let previous = session.feed().articles().to_vec();
    first.mode.store(HTTP_DATE, Ordering::Release);
    session.retry(&first.endpoint).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(
        session.feed().view("").status(),
        FeedViewStatus::Failed {
            failure: FeedFailure::Http(503),
            retained: true,
        }
    );
    assert_eq!(session.feed().articles(), previous);
    assert!(session.retry_after(&first.endpoint).is_some());
    assert_eq!(session.retry_after(&second.endpoint), None);
    let alias = format!("{}/", first.endpoint);
    assert_wait(
        session
            .connect(alias, "other-account".into(), "other-profile".into())
            .unwrap_err(),
    );
    assert_eq!(session.connection_status(), ConnectionStatus::Connected);
    assert_eq!(first.paths(), [NODE, CATALOG, BATCH, BATCH]);

    connect(&mut session, &wakes, &second);
    session
        .refresh(&second.endpoint, ["c".into()], Some(SINCE), 20)
        .unwrap();
    finish(&mut session, &wakes);
    let second_rows = session.feed().articles().to_vec();
    assert_eq!(second_rows.len(), 1);
    assert_eq!(second.paths(), [NODE, CATALOG, BATCH]);
    assert_wait(
        session
            .connect(first.endpoint.clone(), "account".into(), "profile".into())
            .unwrap_err(),
    );
    assert_eq!(session.feed().articles(), second_rows);
    assert_eq!(first.paths(), [NODE, CATALOG, BATCH, BATCH]);
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn malformed_and_duplicate_retry_headers_do_not_pause_the_endpoint() {
    let server = Server::start("node-a", None);
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    connect(&mut session, &wakes, &server);
    refresh(&mut session, &wakes, &server);
    for mode in [INVALID_HEADER, DUPLICATE_HEADER] {
        server.mode.store(mode, Ordering::Release);
        session.retry(&server.endpoint).unwrap();
        finish(&mut session, &wakes);
        assert_eq!(session.retry_after(&server.endpoint), None);
    }
    server.mode.store(0, Ordering::Release);
    session.retry(&server.endpoint).unwrap();
    finish(&mut session, &wakes);
    assert_b_query(&server, 4);
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn superseded_response_still_delays_a_queued_retry() {
    let (entered, entered_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let server = Server::start(
        "node-a",
        Some(Gate {
            path: BATCH,
            skip: 1,
            entered,
            release: release_rx,
        }),
    );
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    connect(&mut session, &wakes, &server);
    refresh(&mut session, &wakes, &server);
    let previous = session.feed().articles().to_vec();
    server.mode.store(DELAY_SECONDS, Ordering::Release);
    session.retry(&server.endpoint).unwrap();
    entered_rx
        .recv_timeout(WAIT)
        .expect("limited request entered");
    session.cancel();
    session.retry(&server.endpoint).unwrap();
    release.send(()).unwrap();
    finish(&mut session, &wakes);
    assert!(matches!(
        session.feed().view("").status(),
        FeedViewStatus::Failed {
            failure: FeedFailure::RetryAfter(remaining),
            retained: true,
        } if !remaining.is_zero()
    ));
    assert_eq!(session.feed().articles(), previous);
    assert_b_query(&server, 2);
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}
