//! Exercise the History session against bounded synthetic HTTP services.

use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use siftivra_api::vnext_feed::history::{
    HistoryAdmissionError, HistoryEventStatus, HistoryFailure, HistorySearchStatus, HistorySession,
    HistorySessionError,
};
use siftivra_api::vnext_feed::worker::{ReadError, ReadOutcome, ReadOwner, ReadReap};
use siftivra_api::{ArticleSearchRequest, UreqTransport};
use siftivra_contract::ArticleSearchMode;

#[path = "history_session_native/empty_pages.rs"]
mod empty_pages;
#[path = "history_session_native/server.rs"]
mod server;
#[path = "history_session_native/shared_reading.rs"]
mod shared_reading;
use server::{Reply, Server};

const WAIT: Duration = Duration::from_secs(5);
const SINCE: u64 = 1_781_956_800_000;
const NODE: &str = "/api/v1/node";
const CATALOG: &str = "/api/v1/sources";
const SEARCH: &str = "/api/v1/articles/search";
const EVENT: &str = "/api/v1/events/event-alias";
const REGISTERED: u64 = 1_780_000_000_000;

// The production reader has two slots. Keep these integration tests independent
// while still testing the real owner and its cleanup path.
static SERIAL: Mutex<()> = Mutex::new(());

fn reader() -> (ReadOwner, Receiver<()>) {
    reader_with_timeout(siftivra_api::DEFAULT_REQUEST_TIMEOUT)
}

fn reader_with_timeout(timeout: Duration) -> (ReadOwner, Receiver<()>) {
    let (wake, wakes) = mpsc::channel();
    let notify = Arc::new(move || {
        let _ = wake.send(());
    });
    let deadline = Instant::now() + WAIT;
    let owner = loop {
        match ReadOwner::spawn_with_timeout(
            UreqTransport::with_timeout(WAIT),
            notify.clone(),
            timeout,
        ) {
            Ok(owner) => break owner,
            Err(ReadError::Capacity) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(2));
            }
            Err(error) => panic!("reader admission failed: {error:?}"),
        }
    };
    (owner, wakes)
}

fn connect(
    owner: &ReadOwner,
    wakes: &Receiver<()>,
    server: &Server,
) -> siftivra_api::vnext_feed::FeedConnection {
    let client = owner.client();
    let id = client
        .connect(server.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(event) = client.poll() {
            assert_eq!(event.request_id, id);
            let ReadOutcome::Connected(Ok(connection)) = event.outcome else {
                panic!("expected a validated connection");
            };
            return connection;
        }
        wakes
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("connection wake");
    }
}

fn finish(session: &mut HistorySession, wakes: &Receiver<()>) {
    let deadline = Instant::now() + WAIT;
    loop {
        while session.poll() {}
        if session.event_status() != HistoryEventStatus::Loading
            && session.search_status() != HistorySearchStatus::Loading
        {
            break;
        }
        wakes
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("history wake");
    }
}

fn close(mut session: HistorySession, mut owner: ReadOwner) {
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

fn request(query: &str) -> ArticleSearchRequest {
    ArticleSearchRequest {
        query: query.into(),
        source_id: Some("rss".into()),
        since: Some(json!(SINCE)),
        limit: 20,
    }
}

fn row(key: &str, event: Option<&str>) -> Value {
    let url = format!("https://example.test/{key}");
    json!({"articleKey": key, "canonicalUrl": url, "title": format!("Article {key}"),
        "publishedAt": SINCE + 1, "eventId": event, "sourceIds": ["rss"],
        "item": {"id": key, "title": format!("Article {key}"), "url": url, "pubDate": SINCE + 1}})
}

fn search_body(query: &str, mode: &str, rows: Vec<Value>) -> Value {
    let count = rows.len();
    json!({"data": {"status": "ok", "searchMode": mode, "query": query, "items": rows},
        "meta": {"generatedAt": SINCE + 2, "itemCount": count, "sourceId": "rss", "since": SINCE, "limit": 20}, "errors": []})
}

fn event_body(rows: Vec<Value>, next: Option<&str>, canonical: &str, registered: u64) -> Value {
    let count = rows.len();
    json!({"data": {"eventId": "event-alias", "canonicalEventId": canonical, "registeredAt": registered, "items": rows},
        "meta": {"generatedAt": SINCE + 2, "itemCount": count, "limit": 30, "nextCursor": next}, "errors": []})
}

fn search_path(query: &str) -> String {
    format!("{SEARCH}?q={query}&limit=20&source=rss&since={SINCE}")
}

#[test]
fn search_preserves_only_the_matching_query_and_distinguishes_empty() {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let server = Server::start("node-a");
    let (owner, wakes) = reader();
    let connection = connect(&owner, &wakes, &server);
    let mut session = HistorySession::new(owner.client());
    session.set_connection(Some(connection));

    let mut invalid = row("broken", None);
    invalid["canonicalUrl"] = json!("not a URL");
    server.reply(Reply::json(search_body(
        "rust",
        "fts",
        vec![row("row-01", Some("event-alias")), invalid],
    )));
    session.search(request("rust")).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.search_status(), HistorySearchStatus::Ready);
    let page = session.search_page().unwrap();
    assert_eq!(page.mode, ArticleSearchMode::Fts);
    assert_eq!(page.articles.len(), 1);
    assert_eq!(page.dropped_item_count, 1);
    let identity = page.articles[0].identity;

    server.reply(Reply::unavailable());
    session.search(request("rust")).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(
        session.search_status(),
        HistorySearchStatus::Stale(HistoryFailure::Http(503))
    );
    assert_eq!(
        session.search_page().unwrap().articles[0].identity,
        identity
    );

    server.reply(Reply::unavailable());
    session.search(request("other")).unwrap();
    assert!(session.search_page().is_none());
    finish(&mut session, &wakes);
    assert_eq!(
        session.search_status(),
        HistorySearchStatus::Failed(HistoryFailure::Http(503))
    );
    assert!(session.search_page().is_none());

    server.reply(Reply::json(search_body("rust", "like", vec![])));
    session.search(request("rust")).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.search_status(), HistorySearchStatus::Ready);
    let page = session.search_page().unwrap();
    assert_eq!(page.mode, ArticleSearchMode::Like);
    assert!(page.articles.is_empty());
    assert_eq!(
        server.requests(),
        [
            NODE.to_owned(),
            CATALOG.to_owned(),
            search_path("rust"),
            search_path("rust"),
            search_path("other"),
            search_path("rust")
        ]
    );
    close(session, owner);
}

#[test]
fn registered_event_retries_the_cursor_and_requires_reload_after_identity_changes() {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let server = Server::start("node-a");
    let (owner, wakes) = reader();
    let connection = connect(&owner, &wakes, &server);
    let mut session = HistorySession::new(owner.client());
    session.set_connection(Some(connection));
    server.reply(Reply::json(search_body(
        "rust",
        "fts",
        vec![row("row-01", Some("event-alias"))],
    )));
    session.search(request("rust")).unwrap();
    finish(&mut session, &wakes);
    let search_identity = session.search_page().unwrap().articles[0].identity;
    assert!(matches!(
        session.open_event("candidate-123"),
        Err(HistorySessionError::EventNotRegistered)
    ));
    assert!(matches!(
        session.open_event("unknown"),
        Err(HistorySessionError::EventNotRegistered)
    ));
    assert_eq!(server.requests().len(), 3);

    let mut broken = row("row-02", None);
    broken["canonicalUrl"] = json!("invalid URL");
    let mut shared = row("row-01", None);
    shared["sourceIds"] = json!(["other-source"]);
    server.reply(Reply::json(event_body(
        vec![shared, broken],
        Some("row-02"),
        "event-canonical",
        REGISTERED,
    )));
    session.open_event("event-alias").unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.event_status(), HistoryEventStatus::Ready);
    assert_eq!(session.event_articles().len(), 1);
    assert_eq!(session.event_articles()[0].identity, search_identity);
    assert!(session.event_has_next());

    server.reply(Reply::unavailable());
    session.next_event_page().unwrap();
    finish(&mut session, &wakes);
    assert_eq!(
        session.event_status(),
        HistoryEventStatus::Failed(HistoryFailure::Http(503))
    );
    assert_eq!(session.event_articles().len(), 1);
    assert_eq!(session.event_page_count(), 1);

    // A page with no valid visible rows still advances its raw cursor.
    let mut broken = row("row-03", None);
    broken["canonicalUrl"] = json!("invalid URL");
    server.reply(Reply::json(event_body(
        vec![broken],
        Some("row-03"),
        "event-canonical",
        REGISTERED,
    )));
    // The automatic continuation encounters a nonadvancing cursor.
    server.reply(Reply::json(event_body(
        vec![],
        Some("row-03"),
        "event-canonical",
        REGISTERED,
    )));
    session.next_event_page().unwrap();
    finish(&mut session, &wakes);
    assert_eq!(
        session.event_status(),
        HistoryEventStatus::Failed(HistoryFailure::InvalidResponse)
    );
    assert_eq!(session.event_articles().len(), 1);
    assert_eq!(session.event_page_count(), 2);

    server.reply(Reply::json(event_body(
        vec![row("row-01", None), row("row-04", None)],
        Some("row-04"),
        "event-canonical",
        REGISTERED,
    )));
    session.next_event_page().unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.event_articles().len(), 2);
    assert_eq!(session.event_page_count(), 3);

    server.reply(Reply::json(event_body(
        vec![],
        None,
        "event-canonical",
        REGISTERED + 1,
    )));
    session.next_event_page().unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.event_status(), HistoryEventStatus::ReloadRequired);
    assert_eq!(session.event_articles().len(), 2);
    assert_eq!(session.event_page_count(), 3);
    assert!(session.next_event_page().is_err());

    // A failed reload cannot make the invalidated cursor usable again.
    server.reply(Reply::unavailable());
    session.reload_event().unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.event_status(), HistoryEventStatus::ReloadRequired);
    assert_eq!(session.event_articles().len(), 2);
    assert_eq!(session.event_page_count(), 3);
    assert!(matches!(
        session.next_event_page(),
        Err(HistorySessionError::ReloadRequired)
    ));

    server.reply(Reply::json(event_body(
        vec![row("row-05", None)],
        Some("row-05"),
        "event-canonical",
        REGISTERED + 1,
    )));
    session.reload_event().unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.event_status(), HistoryEventStatus::Ready);
    assert_eq!(session.event_articles().len(), 1);
    assert_eq!(session.event_page_count(), 1);
    server.reply(Reply::json(event_body(
        vec![],
        None,
        "changed-canonical",
        REGISTERED + 1,
    )));
    session.next_event_page().unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.event_status(), HistoryEventStatus::ReloadRequired);
    assert_eq!(session.event_articles().len(), 1);
    assert_eq!(session.event_page_count(), 1);
    server.reply(Reply::json(event_body(
        vec![row("row-06", None)],
        None,
        "changed-canonical",
        REGISTERED + 1,
    )));
    session.reload_event().unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.event_status(), HistoryEventStatus::Ready);
    assert_eq!(session.event_articles()[0].item.article_key, "row-06");
    assert!(!session.event_has_next());
    assert_eq!(
        server.requests(),
        [
            NODE.to_owned(),
            CATALOG.to_owned(),
            search_path("rust"),
            format!("{EVENT}?limit=30"),
            format!("{EVENT}?limit=30&after=row-02"),
            format!("{EVENT}?limit=30&after=row-02"),
            format!("{EVENT}?limit=30&after=row-03"),
            format!("{EVENT}?limit=30&after=row-03"),
            format!("{EVENT}?limit=30&after=row-04"),
            format!("{EVENT}?limit=30"),
            format!("{EVENT}?limit=30"),
            format!("{EVENT}?limit=30&after=row-05"),
            format!("{EVENT}?limit=30")
        ]
    );
    close(session, owner);
}

#[test]
fn switching_service_fences_a_late_search_response() {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let first = Server::start("node-a");
    let second = Server::start("node-b");
    let (owner, wakes) = reader();
    let old_connection = connect(&owner, &wakes, &first);
    let new_connection = connect(&owner, &wakes, &second);
    let mut session = HistorySession::new(owner.client());
    session.set_connection(Some(old_connection));
    let (entered, entered_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    first.reply(
        Reply::json(search_body(
            "rust",
            "fts",
            vec![row("old", Some("event-alias"))],
        ))
        .gated(entered, release_rx),
    );
    session.search(request("rust")).unwrap();
    entered_rx.recv_timeout(WAIT).expect("old search entered");
    session.set_connection(Some(new_connection));
    second.reply(Reply::json(search_body(
        "other",
        "like",
        vec![row("new", None)],
    )));
    session.search(request("other")).unwrap();
    release.send(()).unwrap();
    finish(&mut session, &wakes);
    let page = session.search_page().unwrap();
    assert_eq!(page.mode, ArticleSearchMode::Like);
    assert_eq!(page.articles[0].item.article_key, "new");
    assert!(matches!(
        session.open_event("event-alias"),
        Err(HistorySessionError::EventNotRegistered)
    ));
    assert_eq!(
        first.requests(),
        [NODE.to_owned(), CATALOG.to_owned(), search_path("rust")]
    );
    assert_eq!(
        second.requests(),
        [NODE.to_owned(), CATALOG.to_owned(), search_path("other")]
    );
    close(session, owner);
}

#[test]
fn early_dates_and_retry_after_keep_the_original_search_scope() {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let server = Server::start("node-a");
    let (owner, wakes) = reader();
    let connection = connect(&owner, &wakes, &server);
    let mut session = HistorySession::new(owner.client());
    session.set_connection(Some(connection));

    assert!(matches!(
        session.search(request("")),
        Err(HistorySessionError::Admission(
            HistoryAdmissionError::Request(_)
        ))
    ));
    assert_eq!(session.search_status(), HistorySearchStatus::Idle);
    assert_eq!(server.requests(), [NODE, CATALOG]);

    let mut early = request("rust");
    early.since = Some(json!("1971-01-01"));
    let mut body = search_body("rust", "fts", vec![]);
    body["meta"]["since"] = json!(31_536_000_000_u64);
    server.reply(Reply::json(body));
    session.search(early.clone()).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.search_status(), HistorySearchStatus::Ready);

    server.reply(Reply::limited());
    session.search(early.clone()).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(
        session.search_status(),
        HistorySearchStatus::Stale(HistoryFailure::Http(429))
    );
    assert!(session.search_page().unwrap().articles.is_empty());
    assert!(matches!(
        session.search(early),
        Err(HistorySessionError::Admission(HistoryAdmissionError::Read(ReadError::RetryAfter(wait))))
            if !wait.is_zero()
    ));
    let path = format!("{SEARCH}?q=rust&limit=20&source=rss&since=1971-01-01T00%3A00%3A00.000Z");
    assert_eq!(
        server.requests(),
        [NODE.to_owned(), CATALOG.to_owned(), path.clone(), path]
    );
    close(session, owner);
}

#[test]
fn a_stalled_search_times_out_without_replacing_the_previous_page() {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let server = Server::start("node-a");
    let (owner, wakes) = reader_with_timeout(Duration::from_secs(1));
    let connection = connect(&owner, &wakes, &server);
    let mut session = HistorySession::new(owner.client());
    session.set_connection(Some(connection));
    server.reply(Reply::json(search_body(
        "rust",
        "fts",
        vec![row("old", None)],
    )));
    session.search(request("rust")).unwrap();
    finish(&mut session, &wakes);
    let identity = session.search_page().unwrap().articles[0].identity;

    let (entered, entered_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    server.reply(Reply::json(search_body("rust", "like", vec![])).gated(entered, release_rx));
    session.search(request("rust")).unwrap();
    entered_rx.recv_timeout(WAIT).expect("search entered");
    finish(&mut session, &wakes);
    assert_eq!(
        session.search_status(),
        HistorySearchStatus::Stale(HistoryFailure::Timeout)
    );
    assert_eq!(
        session.search_page().unwrap().articles[0].identity,
        identity
    );
    release.send(()).unwrap();
    assert_eq!(
        server.requests(),
        [
            NODE.to_owned(),
            CATALOG.to_owned(),
            search_path("rust"),
            search_path("rust")
        ]
    );
    close(session, owner);
}
