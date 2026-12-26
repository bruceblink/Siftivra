//! Check explicit retry against the accepted query and connection scope.

use super::session::finish;
use super::*;
use siftivra_api::vnext_feed::ConnectionError;
use siftivra_api::vnext_feed::session::{ConnectionStatus, FeedSession, FeedSessionError};

const QUERY_SINCE: u64 = SINCE + 42;
const QUERY_LIMIT: usize = 7;

/// Change only the directory entry used by the retry tests.
pub(super) fn catalog_response(node: &str, mode: u8) -> Value {
    let mut body = super::catalog_response(node);
    let sources = body["data"]["sources"].as_array_mut().unwrap();
    if mode == 14 {
        sources
            .iter_mut()
            .find(|source| source["id"] == "b")
            .unwrap()["disabled"] = json!(true);
        body["meta"]["disabledCount"] = json!(2);
    } else {
        sources.retain(|source| source["id"] != "b");
        body["meta"]["sourceCount"] = json!(2);
    }
    body
}

/// Echo the caller's exact query, with one synthetic row per source or none.
pub(super) fn batch_response(payload: &Value, empty: bool) -> Value {
    let sources = payload["sources"].as_array().unwrap();
    let data: Vec<_> = sources
        .iter()
        .map(|source| {
            let id = source.as_str().unwrap();
            let items = if empty {
                vec![]
            } else {
                vec![
                    json!({"id": format!("{id}-1"), "title": "Synthetic retry article",
                    "url": format!("https://example.test/{id}"), "pubDate": SINCE + 100}),
                ]
            };
            json!({"id": id, "status": if empty { "empty" } else { "success" },
                "updatedTime": SINCE, "items": items})
        })
        .collect();
    let count = if empty { 0 } else { sources.len() };
    json!({
        "data": data,
        "meta": {"generatedAt": SINCE, "requestedSourceCount": sources.len(),
            "resolvedSourceCount": sources.len(), "partial": false, "omittedSourceIds": [],
            "itemCount": count, "unfilteredItemCount": count,
            "filters": {"sourceIds": sources, "columns": [], "types": [],
                "since": payload["since"], "limit": payload["limit"]}},
        "errors": []
    })
}

fn connect(
    session: &mut FeedSession,
    wakes: &Receiver<()>,
    server: &Server,
    account: &str,
    profile: &str,
) {
    session
        .connect(server.endpoint.clone(), account.into(), profile.into())
        .unwrap();
    finish(session, wakes);
    assert_eq!(session.connection_status(), ConnectionStatus::Connected);
}

fn refresh(session: &mut FeedSession, wakes: &Receiver<()>, server: &Server) {
    session
        .refresh(
            &server.endpoint,
            ["b".into()],
            Some(QUERY_SINCE),
            QUERY_LIMIT,
        )
        .unwrap();
    finish(session, wakes);
}

fn retry(session: &mut FeedSession, wakes: &Receiver<()>, server: &Server) {
    session.retry(&server.endpoint).unwrap();
    finish(session, wakes);
}

fn assert_retry_wires(server: &Server, count: usize) {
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
        assert_eq!(payload["since"], json!(QUERY_SINCE));
        assert_eq!(payload["limit"], QUERY_LIMIT);
    }
}

#[test]
fn retry_preserves_the_requested_query_after_failure_and_empty() {
    let server = Server::start("node-a", None);
    server.mode.store(16, Ordering::Release);
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    connect(&mut session, &wakes, &server, "account", "profile");
    assert_eq!(
        session.retry(&server.endpoint),
        Err(FeedSessionError::NoRefreshToRetry)
    );
    assert_eq!(server.paths(), [NODE, CATALOG]);

    refresh(&mut session, &wakes, &server);
    let previous = session.feed().articles().to_vec();
    assert_eq!(previous.len(), 1);
    server.mode.store(3, Ordering::Release);
    retry(&mut session, &wakes, &server);
    assert_eq!(session.feed().articles(), previous);
    assert_eq!(
        session.feed().view("").status(),
        FeedViewStatus::Failed {
            failure: FeedFailure::Http(503),
            retained: true,
        }
    );

    server.mode.store(16, Ordering::Release);
    retry(&mut session, &wakes, &server);
    assert_eq!(session.feed().articles(), previous);
    server.mode.store(12, Ordering::Release);
    retry(&mut session, &wakes, &server);
    assert_eq!(
        session.feed().view("").status(),
        FeedViewStatus::Ready { empty: true }
    );
    server.mode.store(16, Ordering::Release);
    retry(&mut session, &wakes, &server);
    assert_eq!(session.feed().articles(), previous);
    assert_eq!(session.sources().count(), 3);
    assert_retry_wires(&server, 5);
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn retry_cannot_cross_endpoint_account_or_profile() {
    let first = Server::start("node-a", None);
    let second = Server::start("node-b", None);
    first.mode.store(16, Ordering::Release);
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    connect(&mut session, &wakes, &first, "account", "profile");
    refresh(&mut session, &wakes, &first);
    assert_eq!(
        session.retry(&second.endpoint),
        Err(FeedSessionError::ConnectionRequired)
    );
    assert!(second.paths().is_empty());
    second.mode.store(NODE_UNAVAILABLE, Ordering::Release);
    session
        .connect(second.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    finish(&mut session, &wakes);
    assert!(matches!(
        session.connection_status(),
        ConnectionStatus::Failed(_)
    ));
    assert_eq!(
        session.retry(&second.endpoint),
        Err(FeedSessionError::ConnectionRequired)
    );
    retry(&mut session, &wakes, &first);
    assert_retry_wires(&first, 2);
    assert_eq!(second.paths(), [NODE]);

    second.mode.store(0, Ordering::Release);
    connect(&mut session, &wakes, &second, "account", "profile");
    assert_eq!(
        session.retry(&second.endpoint),
        Err(FeedSessionError::NoRefreshToRetry)
    );
    assert_eq!(
        session.retry(&first.endpoint),
        Err(FeedSessionError::ConnectionRequired)
    );
    assert_eq!(second.paths(), [NODE, NODE, CATALOG]);
    connect(&mut session, &wakes, &first, "account", "profile");
    assert_eq!(
        session.retry(&first.endpoint),
        Err(FeedSessionError::NoRefreshToRetry)
    );
    refresh(&mut session, &wakes, &first);
    connect(&mut session, &wakes, &first, "other-account", "profile");
    assert_eq!(
        session.retry(&first.endpoint),
        Err(FeedSessionError::NoRefreshToRetry)
    );
    refresh(&mut session, &wakes, &first);
    connect(
        &mut session,
        &wakes,
        &first,
        "other-account",
        "other-profile",
    );
    assert_eq!(
        session.retry(&first.endpoint),
        Err(FeedSessionError::NoRefreshToRetry)
    );
    assert_retry_wires(&first, 4);
    session.close();
    assert_eq!(
        session.retry(&first.endpoint),
        Err(FeedSessionError::Read(ReadError::Closed))
    );
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn retry_revalidates_sources_after_same_scope_directory_changes() {
    let server = Server::start("node-a", None);
    server.mode.store(16, Ordering::Release);
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    connect(&mut session, &wakes, &server, "account", "profile");
    refresh(&mut session, &wakes, &server);
    for (mode, error) in [
        (14, ConnectionError::DisabledSource),
        (15, ConnectionError::UnknownSource),
    ] {
        server.mode.store(mode, Ordering::Release);
        connect(&mut session, &wakes, &server, "account", "profile");
        let paths = server.paths();
        assert_eq!(
            session.retry(&server.endpoint),
            Err(FeedSessionError::Query(error))
        );
        assert_eq!(server.paths(), paths);
        assert_eq!(session.feed().articles().len(), 1);
    }
    server.mode.store(16, Ordering::Release);
    connect(&mut session, &wakes, &server, "account", "profile");
    retry(&mut session, &wakes, &server);
    assert_retry_wires(&server, 2);
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn cancelled_retry_cannot_replace_a_new_retry() {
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
    server.mode.store(16, Ordering::Release);
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    connect(&mut session, &wakes, &server, "account", "profile");
    refresh(&mut session, &wakes, &server);
    let previous = session.feed().articles().to_vec();
    // The held request returns an empty result. The newer retry returns rows.
    server.mode.store(12, Ordering::Release);
    session.retry(&server.endpoint).unwrap();
    entered_rx.recv_timeout(WAIT).expect("retry entered");
    session.cancel();
    assert_eq!(session.feed().articles(), previous);
    server.mode.store(16, Ordering::Release);
    session.retry(&server.endpoint).unwrap();
    release.send(()).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.feed().articles(), previous);
    assert_eq!(
        session.feed().view("").status(),
        FeedViewStatus::Ready { empty: false }
    );
    assert_retry_wires(&server, 3);
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}
