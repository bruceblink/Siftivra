//! Automatic empty-page continuation through the native HTTP reader.

use super::*;
use siftivra_api::{
    HttpRequest, HttpResponse, HttpTransport, RedirectFreeTransport, TransportError,
};

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn open_search(session: &mut HistorySession, wakes: &Receiver<()>, server: &Server) {
    server.reply(Reply::json(search_body(
        "rust",
        "fts",
        vec![row("b", Some("event-alias"))],
    )));
    session.search(request("rust")).unwrap();
    finish(session, wakes);
    assert_eq!(session.search_status(), HistorySearchStatus::Ready);
}

fn reply_page(server: &Server, rows: Vec<Value>, next: Option<&str>) {
    server.reply(Reply::json(event_body(
        rows,
        next,
        "event-canonical",
        REGISTERED,
    )));
}

fn event_path(after: Option<&str>) -> String {
    match after {
        Some(after) => format!("{EVENT}?limit=30&after={after}"),
        None => format!("{EVENT}?limit=30"),
    }
}

#[test]
fn five_empty_pages_pause_until_the_next_explicit_action() {
    let _serial = serial();
    let server = Server::start("node-a");
    let (owner, wakes) = reader();
    let mut session = HistorySession::new(owner.client());
    session.set_connection(Some(connect(&owner, &wakes, &server)));
    open_search(&mut session, &wakes, &server);

    reply_page(&server, vec![row("b", None)], Some("b"));
    session.open_event("event-alias").unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.event_articles().len(), 1);

    // A duplicate is an empty page for display purposes. It still advances
    // the raw cursor, followed by four further empty pages.
    reply_page(&server, vec![row("b", None)], Some("c"));
    for cursor in ["d", "e", "f", "g"] {
        reply_page(&server, vec![], Some(cursor));
    }
    session.next_event_page().unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.event_status(), HistoryEventStatus::Continue);
    assert_eq!(session.event_articles().len(), 1);
    assert_eq!(session.event_page_count(), 6);
    assert!(session.event_has_next());
    let mut expected = vec![
        NODE.to_owned(),
        CATALOG.to_owned(),
        search_path("rust"),
        event_path(None),
    ];
    expected.extend(["b", "c", "d", "e", "f"].map(|key| event_path(Some(key))));
    assert_eq!(server.requests(), expected);

    reply_page(&server, vec![row("h", None)], None);
    session.next_event_page().unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.event_status(), HistoryEventStatus::Ready);
    assert_eq!(session.event_articles().len(), 2);
    assert_eq!(session.event_page_count(), 7);
    assert!(!session.event_has_next());
    expected.push(event_path(Some("g")));
    assert_eq!(server.requests(), expected);
    close(session, owner);
}

fn wait_for_gate(session: &mut HistorySession, wakes: &Receiver<()>, entered: &Receiver<()>) {
    let deadline = Instant::now() + WAIT;
    while !session.poll() {
        wakes
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("automatic page dispatch");
    }
    entered
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .expect("automatic page entered");
}

#[test]
fn failure_and_cancel_keep_the_last_accepted_cursor() {
    let _serial = serial();
    let server = Server::start("node-a");
    let (owner, wakes) = reader();
    let mut session = HistorySession::new(owner.client());
    session.set_connection(Some(connect(&owner, &wakes, &server)));
    open_search(&mut session, &wakes, &server);
    reply_page(&server, vec![row("b", None)], Some("b"));
    session.open_event("event-alias").unwrap();
    finish(&mut session, &wakes);

    reply_page(&server, vec![row("b", None)], Some("c"));
    let (entered, entered_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    server.reply(Reply::unavailable().gated(entered, release_rx));
    session.next_event_page().unwrap();
    wait_for_gate(&mut session, &wakes, &entered_rx);
    assert_eq!(session.event_page_count(), 2);
    release.send(()).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(
        session.event_status(),
        HistoryEventStatus::Failed(HistoryFailure::Http(503))
    );
    assert_eq!(session.event_page_count(), 2);

    reply_page(&server, vec![row("b", None)], Some("d"));
    let (entered, entered_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    server.reply(
        Reply::json(event_body(vec![], Some("e"), "event-canonical", REGISTERED))
            .gated(entered, release_rx),
    );
    session.next_event_page().unwrap();
    wait_for_gate(&mut session, &wakes, &entered_rx);
    assert_eq!(session.event_page_count(), 3);
    session.cancel();
    assert_eq!(session.event_page_count(), 3);
    reply_page(&server, vec![row("h", None)], None);
    session.next_event_page().unwrap();
    release.send(()).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.event_articles().len(), 2);
    assert_eq!(session.event_page_count(), 4);
    assert_eq!(
        server.requests(),
        [
            NODE.to_owned(),
            CATALOG.to_owned(),
            search_path("rust"),
            event_path(None),
            event_path(Some("b")),
            event_path(Some("c")),
            event_path(Some("c")),
            event_path(Some("d")),
            event_path(Some("d")),
        ]
    );
    close(session, owner);
}

#[derive(Clone)]
struct RecordingTransport {
    inner: UreqTransport,
    deadlines: Arc<Mutex<Vec<Instant>>>,
}

impl HttpTransport for RecordingTransport {
    fn send(&mut self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.inner.send(request)
    }
}

impl RedirectFreeTransport for RecordingTransport {
    fn send_without_redirects(
        &mut self,
        request: HttpRequest,
    ) -> Result<HttpResponse, TransportError> {
        self.inner.send_without_redirects(request)
    }

    fn send_without_redirects_until(
        &mut self,
        request: HttpRequest,
        deadline: Instant,
    ) -> Result<HttpResponse, TransportError> {
        if request.url.contains(EVENT) {
            self.deadlines.lock().unwrap().push(deadline);
        }
        self.inner.send_without_redirects_until(request, deadline)
    }
}

#[test]
fn automatic_pages_share_the_original_operation_deadline() {
    let _serial = serial();
    let server = Server::start("node-a");
    let deadlines = Arc::new(Mutex::new(Vec::new()));
    let transport = RecordingTransport {
        inner: UreqTransport::with_timeout(WAIT),
        deadlines: Arc::clone(&deadlines),
    };
    let (wake, wakes) = mpsc::channel();
    let owner = ReadOwner::spawn(
        transport,
        Arc::new(move || {
            let _ = wake.send(());
        }),
    )
    .unwrap();
    let mut session = HistorySession::new(owner.client());
    session.set_connection(Some(connect(&owner, &wakes, &server)));
    open_search(&mut session, &wakes, &server);
    reply_page(&server, vec![], Some("a"));
    reply_page(&server, vec![], Some("b"));
    reply_page(&server, vec![row("c", None)], None);
    session.open_event("event-alias").unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.event_articles().len(), 1);
    let recorded = deadlines.lock().unwrap();
    assert_eq!(recorded.len(), 3);
    assert!(recorded.iter().all(|deadline| *deadline == recorded[0]));
    assert_eq!(
        server.requests(),
        [
            NODE.to_owned(),
            CATALOG.to_owned(),
            search_path("rust"),
            event_path(None),
            event_path(Some("a")),
            event_path(Some("b")),
        ]
    );
    drop(recorded);
    close(session, owner);
}

#[test]
fn changing_event_membership_does_not_invent_a_snapshot() {
    let _serial = serial();
    let server = Server::start("node-a");
    let (owner, wakes) = reader();
    let mut session = HistorySession::new(owner.client());
    session.set_connection(Some(connect(&owner, &wakes, &server)));
    open_search(&mut session, &wakes, &server);
    // The initial server order is b,d,f,h. Only b,d were returned.
    reply_page(&server, vec![row("b", None), row("d", None)], Some("d"));
    session.open_event("event-alias").unwrap();
    finish(&mut session, &wakes);
    // The server inserts c before the cursor and removes f. The next page
    // correctly contains only h, and no fixed-snapshot guarantee is implied.
    reply_page(&server, vec![row("h", None)], None);
    session.next_event_page().unwrap();
    finish(&mut session, &wakes);
    let keys: Vec<_> = session
        .event_articles()
        .iter()
        .map(|article| article.item.article_key.as_str())
        .collect();
    assert_eq!(keys, ["b", "d", "h"]);
    assert!(!session.event_has_next());
    assert_eq!(
        server.requests(),
        [
            NODE.to_owned(),
            CATALOG.to_owned(),
            search_path("rust"),
            event_path(None),
            event_path(Some("d")),
        ]
    );
    close(session, owner);
}

#[test]
fn switching_scope_fences_an_automatic_event_page() {
    let _serial = serial();
    let first = Server::start("node-a");
    let second = Server::start("node-b");
    let (owner, wakes) = reader();
    let first_connection = connect(&owner, &wakes, &first);
    let second_connection = connect(&owner, &wakes, &second);
    let mut session = HistorySession::new(owner.client());
    session.set_connection(Some(first_connection));
    open_search(&mut session, &wakes, &first);
    reply_page(&first, vec![], Some("a"));
    let (entered, entered_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    first.reply(
        Reply::json(event_body(
            vec![row("b", None)],
            None,
            "event-canonical",
            REGISTERED,
        ))
        .gated(entered, release_rx),
    );
    session.open_event("event-alias").unwrap();
    wait_for_gate(&mut session, &wakes, &entered_rx);
    session.set_connection(Some(second_connection));
    assert!(session.event_articles().is_empty());
    second.reply(Reply::json(search_body(
        "other",
        "like",
        vec![row("new", None)],
    )));
    session.search(request("other")).unwrap();
    release.send(()).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(
        session.search_page().unwrap().articles[0].item.article_key,
        "new"
    );
    assert!(session.event_articles().is_empty());
    assert_eq!(session.event_status(), HistoryEventStatus::Idle);
    assert_eq!(
        first.requests(),
        [
            NODE.to_owned(),
            CATALOG.to_owned(),
            search_path("rust"),
            event_path(None),
            event_path(Some("a")),
        ]
    );
    assert_eq!(
        second.requests(),
        [NODE.to_owned(), CATALOG.to_owned(), search_path("other")]
    );
    close(session, owner);
}
