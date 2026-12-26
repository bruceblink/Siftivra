//! Verify that wire-decoded Feed, History and event rows share persisted
//! reading state by canonical URL within the connected host scope.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use siftivra_api::vnext_feed::FeedConnection;
use siftivra_api::vnext_feed::session::{ConnectionStatus, FeedSession};
use siftivra_core::vnext::{CanonicalArticleUrl, ReadingDecision};
use siftivra_user_store::{
    ReadingCommand, ReadingOutcome, ReadingProfile, ReadingReceipt, ReadingScope, ReadingState,
    ReadingWriter, ReadingWriterEvent, ReadingWriterReap, ReadingWriterResult,
};
use uuid::Uuid;

use super::*;

const BATCH: &str = "/api/v1/sources/batch";
const MAX_UNICODE_NODE: &str = concat!(
    "汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉",
    "汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉",
    "汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉",
    "汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉",
    "汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉",
    "汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉",
    "汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉",
    "汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉汉",
);
static NEXT_PROFILE: AtomicU64 = AtomicU64::new(0);

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        loop {
            let id = NEXT_PROFILE.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "siftivra-shared-reading-{}-{id}",
                std::process::id()
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create synthetic profile parent: {error}"),
            }
        }
    }

    fn profile(&self) -> PathBuf {
        self.0.join("profile")
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn start_writer(profile: ReadingProfile) -> (ReadingWriter, Receiver<()>) {
    let (wake, wakes) = mpsc::channel();
    let writer = ReadingWriter::spawn(profile, move || {
        let _ = wake.send(());
    })
    .unwrap();
    assert_eq!(writer_event(&writer, &wakes), ReadingWriterEvent::Ready);
    (writer, wakes)
}

fn writer_event(writer: &ReadingWriter, wakes: &Receiver<()>) -> ReadingWriterEvent {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(event) = writer.try_event() {
            return event;
        }
        wakes
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("reading writer result");
    }
}

fn result(
    writer: &ReadingWriter,
    wakes: &Receiver<()>,
    id: siftivra_user_store::ReadingTaskId,
) -> ReadingWriterResult {
    let ReadingWriterEvent::Finished { task_id, result } = writer_event(writer, wakes) else {
        panic!("expected a completed reading operation");
    };
    assert_eq!(task_id, id);
    result
}

fn load(
    writer: &ReadingWriter,
    wakes: &Receiver<()>,
    scope: &ReadingScope,
    url: &siftivra_core::vnext::CanonicalArticleUrl,
) -> ReadingState {
    let id = writer.try_load(scope.clone(), url.clone()).unwrap();
    let ReadingWriterResult::Loaded(Ok(state)) = result(writer, wakes, id) else {
        panic!("expected a loaded reading state");
    };
    state
}

fn apply(writer: &ReadingWriter, wakes: &Receiver<()>, command: &ReadingCommand) -> ReadingOutcome {
    let id = writer.try_apply(command).unwrap();
    let ReadingWriterResult::Applied(Ok(outcome)) = result(writer, wakes, id) else {
        panic!("expected a committed or replayed reading operation");
    };
    outcome
}

fn scope(connection: &FeedConnection) -> ReadingScope {
    let node = connection.node_identity();
    let local = connection.scope();
    ReadingScope::new(
        node.endpoint(),
        node.node_id(),
        local.account_scope(),
        local.profile(),
        "latestnews",
    )
    .unwrap()
}

fn operation(
    id: u128,
    scope: &ReadingScope,
    url: &siftivra_core::vnext::CanonicalArticleUrl,
    revision: u64,
    decision: ReadingDecision,
) -> ReadingCommand {
    ReadingCommand::new(
        Uuid::from_u128(id),
        scope.clone(),
        url.clone(),
        revision,
        decision,
    )
    .unwrap()
}

fn history_row(key: &str, raw_id: &str, url: &str, event: Option<&str>) -> Value {
    let mut row = row(key, event);
    row["canonicalUrl"] = json!(url);
    row["item"]["id"] = json!(raw_id);
    row["item"]["url"] = json!(url);
    row
}

fn invalid_row(key: &str) -> Value {
    let mut row = row(key, None);
    row["canonicalUrl"] = json!("invalid URL");
    row
}

fn feed_body() -> Value {
    json!({
        "data": [{"id": "rss", "status": "success", "updatedTime": SINCE,
            "items": [
                {"id": "same-id", "title": "Feed shared", "url": "https://EXAMPLE.test:443/shared", "pubDate": SINCE + 1},
                {"id": "other-id", "title": "Feed other", "url": "https://example.test/other", "pubDate": SINCE + 1}
            ]}],
        "meta": {"generatedAt": SINCE, "requestedSourceCount": 1, "resolvedSourceCount": 1,
            "partial": false, "omittedSourceIds": [], "itemCount": 2, "unfilteredItemCount": 2,
            "filters": {"sourceIds": ["rss"], "columns": [], "types": [], "since": SINCE, "limit": 20}},
        "errors": []
    })
}

fn finish_feed(session: &mut FeedSession, wakes: &Receiver<()>) {
    let deadline = Instant::now() + WAIT;
    while !session.poll() {
        wakes
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("feed result");
    }
}

fn feed_urls(
    server: &Server,
    owner: &ReadOwner,
    wakes: &Receiver<()>,
) -> (FeedConnection, CanonicalArticleUrl, CanonicalArticleUrl) {
    let mut feed = FeedSession::new(owner.client());
    feed.connect(server.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    finish_feed(&mut feed, wakes);
    assert_eq!(feed.connection_status(), ConnectionStatus::Connected);
    let connection = feed.connection().unwrap().clone();
    server.reply(Reply::json(feed_body()));
    feed.refresh(&server.endpoint, ["rss".into()], Some(SINCE), 20)
        .unwrap();
    finish_feed(&mut feed, wakes);
    let articles = feed.feed().articles();
    assert_eq!(articles.len(), 2);
    let shared = articles
        .iter()
        .find(|article| article.canonical_url.as_str() == "https://example.test/shared")
        .unwrap();
    let other = articles
        .iter()
        .find(|article| article.canonical_url.as_str() == "https://example.test/other")
        .unwrap();
    assert_eq!(shared.observations[0].remote_id, "same-id");
    assert_ne!(shared.identity, other.identity);
    (
        connection,
        shared.canonical_url.clone(),
        other.canonical_url.clone(),
    )
}

struct ReadingCheck<'a> {
    writer: &'a ReadingWriter,
    wakes: &'a Receiver<()>,
    scope: &'a ReadingScope,
    shared: &'a CanonicalArticleUrl,
    other: &'a CanonicalArticleUrl,
}

fn check_history(
    server: &Server,
    history: &mut HistorySession,
    wakes: &Receiver<()>,
    check: &ReadingCheck<'_>,
) {
    let (writer, writer_wakes, reading_scope, shared_url, other_url) = (
        check.writer,
        check.wakes,
        check.scope,
        check.shared,
        check.other,
    );
    server.reply(Reply::json(search_body(
        "rust",
        "fts",
        vec![
            history_row(
                "history-shared",
                "history-id",
                "https://example.test/shared",
                Some("event-alias"),
            ),
            history_row(
                "history-other",
                "same-id",
                "https://example.test/other",
                None,
            ),
            invalid_row("broken"),
        ],
    )));
    history.search(request("rust")).unwrap();
    finish(history, wakes);
    assert_eq!(history.search_status(), HistorySearchStatus::Ready);
    let page = history.search_page().unwrap();
    assert_eq!(page.articles.len(), 2);
    assert_eq!(page.dropped_item_count, 1);
    let history_shared = page
        .articles
        .iter()
        .find(|a| a.item.article_key == "history-shared")
        .unwrap();
    let history_other = page
        .articles
        .iter()
        .find(|a| a.item.article_key == "history-other")
        .unwrap();
    assert_eq!(history_shared.item.item.id, "history-id");
    assert_eq!(history_other.item.item.id, "same-id");
    assert_eq!(history_shared.identity, shared_url.identity());
    assert_eq!(history_other.identity, other_url.identity());
    assert_eq!(
        load(
            writer,
            writer_wakes,
            reading_scope,
            &history_shared.canonical_url().unwrap()
        )
        .decisions
        .saved_at_ms,
        Some(10)
    );
    assert_eq!(
        load(
            writer,
            writer_wakes,
            reading_scope,
            &history_other.canonical_url().unwrap()
        ),
        ReadingState::default()
    );
    let read = operation(
        2,
        reading_scope,
        &history_shared.canonical_url().unwrap(),
        1,
        ReadingDecision::Read(Some(20)),
    );
    assert!(matches!(
        apply(writer, writer_wakes, &read),
        ReadingOutcome::Committed(ReadingReceipt { revision: 2, .. })
    ));
}

fn check_event(
    server: &Server,
    history: &mut HistorySession,
    wakes: &Receiver<()>,
    check: &ReadingCheck<'_>,
) -> ReadingState {
    let (writer, writer_wakes, reading_scope, shared_url, other_url) = (
        check.writer,
        check.wakes,
        check.scope,
        check.shared,
        check.other,
    );
    server.reply(Reply::json(event_body(
        vec![
            history_row(
                "event-shared",
                "event-id",
                "https://EXAMPLE.test:443/shared",
                None,
            ),
            history_row("event-other", "same-id", "https://example.test/other", None),
            invalid_row("broken-event"),
        ],
        None,
        "event-canonical",
        REGISTERED,
    )));
    history.open_event("event-alias").unwrap();
    finish(history, wakes);
    assert_eq!(history.event_status(), HistoryEventStatus::Ready);
    assert_eq!(
        history.event_identity().unwrap().canonical_id,
        "event-canonical"
    );
    assert_eq!(history.event_articles().len(), 2);
    let event = history
        .event_articles()
        .iter()
        .find(|a| a.item.article_key == "event-shared")
        .unwrap();
    let event_other = history
        .event_articles()
        .iter()
        .find(|a| a.item.article_key == "event-other")
        .unwrap();
    assert_eq!(event.identity, shared_url.identity());
    assert_eq!(event_other.identity, other_url.identity());
    assert_eq!(event_other.item.item.id, "same-id");
    assert_eq!(
        load(
            writer,
            writer_wakes,
            reading_scope,
            &event_other.canonical_url().unwrap()
        ),
        ReadingState::default()
    );
    let state = load(
        writer,
        writer_wakes,
        reading_scope,
        &event.canonical_url().unwrap(),
    );
    assert_eq!(state.revision, 2);
    assert_eq!(state.decisions.saved_at_ms, Some(10));
    assert_eq!(state.decisions.read_at_ms, Some(20));
    let later = operation(
        3,
        reading_scope,
        &event.canonical_url().unwrap(),
        2,
        ReadingDecision::Later(Some(30)),
    );
    assert!(matches!(
        apply(writer, writer_wakes, &later),
        ReadingOutcome::Committed(ReadingReceipt { revision: 3, .. })
    ));
    let state = load(writer, writer_wakes, reading_scope, shared_url);
    assert_eq!(state.revision, 3);
    assert_eq!(state.decisions.saved_at_ms, Some(10));
    assert_eq!(state.decisions.read_at_ms, Some(20));
    assert_eq!(state.decisions.later_at_ms, Some(30));
    assert_eq!(
        load(writer, writer_wakes, reading_scope, other_url),
        ReadingState::default()
    );
    state
}

fn check_other_scope(
    server: &Server,
    owner: &ReadOwner,
    wakes: &Receiver<()>,
    check: &ReadingCheck<'_>,
) {
    let client = owner.client();
    let id = client
        .connect(
            server.endpoint.clone(),
            "other-account".into(),
            "profile".into(),
        )
        .unwrap();
    let deadline = Instant::now() + WAIT;
    let other_connection = loop {
        if let Some(event) = client.poll() {
            assert_eq!(event.request_id, id);
            let ReadOutcome::Connected(Ok(connection)) = event.outcome else {
                panic!("expected second validated connection");
            };
            break connection;
        }
        wakes
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("second connection");
    };
    let other_scope = scope(&other_connection);
    assert_ne!(*check.scope, other_scope);
    assert_eq!(
        load(check.writer, check.wakes, &other_scope, check.shared),
        ReadingState::default()
    );
    assert_eq!(
        server.requests(),
        [
            NODE.to_owned(),
            CATALOG.to_owned(),
            BATCH.to_owned(),
            search_path("rust"),
            format!("{EVENT}?limit=30"),
            NODE.to_owned(),
            CATALOG.to_owned(),
        ]
    );
}

fn check_restart(
    profile: PathBuf,
    check_scope: &ReadingScope,
    shared_url: &CanonicalArticleUrl,
    state: ReadingState,
    saved: &ReadingCommand,
    saved_receipt: ReadingReceipt,
) {
    let (mut reopened, reopened_wakes) = start_writer(ReadingProfile::Open(profile));
    assert_eq!(
        load(&reopened, &reopened_wakes, check_scope, shared_url),
        state
    );
    let id = reopened.try_receipt(saved).unwrap();
    assert_eq!(
        result(&reopened, &reopened_wakes, id),
        ReadingWriterResult::Receipt(Ok(Some(saved_receipt)))
    );
    assert_eq!(
        apply(&reopened, &reopened_wakes, saved),
        ReadingOutcome::Replayed(saved_receipt)
    );
    assert_eq!(
        load(&reopened, &reopened_wakes, check_scope, shared_url),
        state
    );
    assert_eq!(
        reopened.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::Reaped
    );
}

#[test]
fn canonical_reading_state_is_shared_across_wire_views_and_survives_restart() {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let directory = TestDirectory::new();
    let server = Server::start("node-a");
    let (mut owner, wakes) = reader();
    let (connection, shared_url, other_url) = feed_urls(&server, &owner, &wakes);
    let reading_scope = scope(&connection);
    let (mut writer, writer_wakes) = start_writer(ReadingProfile::Create(directory.profile()));
    let check = ReadingCheck {
        writer: &writer,
        wakes: &writer_wakes,
        scope: &reading_scope,
        shared: &shared_url,
        other: &other_url,
    };
    assert_eq!(
        load(&writer, &writer_wakes, &reading_scope, &shared_url),
        ReadingState::default()
    );
    let saved = operation(
        1,
        &reading_scope,
        &shared_url,
        0,
        ReadingDecision::Saved(Some(10)),
    );
    let saved_receipt = ReadingReceipt {
        operation_id: Uuid::from_u128(1),
        revision: 1,
    };
    assert_eq!(
        apply(&writer, &writer_wakes, &saved),
        ReadingOutcome::Committed(saved_receipt)
    );
    let mut history = HistorySession::new(owner.client());
    history.set_connection(Some(connection));
    check_history(&server, &mut history, &wakes, &check);
    let state = check_event(&server, &mut history, &wakes, &check);
    check_other_scope(&server, &owner, &wakes, &check);
    history.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
    writer.close();
    assert_eq!(
        writer.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::Reaped
    );
    drop(writer);
    check_restart(
        directory.profile(),
        &reading_scope,
        &shared_url,
        state,
        &saved,
        saved_receipt,
    );
}

#[test]
fn unicode_node_ids_from_connected_feed_can_store_reading_state() {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert_eq!(MAX_UNICODE_NODE.encode_utf16().count(), 160);
    for node in [&MAX_UNICODE_NODE[..300], MAX_UNICODE_NODE] {
        let directory = TestDirectory::new();
        let server = Server::start(node);
        let (mut owner, wakes) = reader();
        let (connection, shared_url, _) = feed_urls(&server, &owner, &wakes);
        assert_eq!(connection.node_identity().node_id(), node);
        let reading_scope = scope(&connection);
        let (mut writer, writer_wakes) = start_writer(ReadingProfile::Create(directory.profile()));
        let saved = operation(
            1,
            &reading_scope,
            &shared_url,
            0,
            ReadingDecision::Saved(Some(10)),
        );
        let receipt = ReadingReceipt {
            operation_id: Uuid::from_u128(1),
            revision: 1,
        };
        assert_eq!(
            apply(&writer, &writer_wakes, &saved),
            ReadingOutcome::Committed(receipt)
        );
        assert_eq!(
            load(&writer, &writer_wakes, &reading_scope, &shared_url)
                .decisions
                .saved_at_ms,
            Some(10)
        );
        assert_eq!(server.requests(), [NODE, CATALOG, BATCH]);
        assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
        assert_eq!(
            writer.reap_until(Instant::now() + WAIT),
            ReadingWriterReap::Reaped
        );
        drop(writer);
        let (mut reopened, reopened_wakes) =
            start_writer(ReadingProfile::Open(directory.profile()));
        assert_eq!(
            apply(&reopened, &reopened_wakes, &saved),
            ReadingOutcome::Replayed(receipt)
        );
        assert_eq!(
            load(&reopened, &reopened_wakes, &reading_scope, &shared_url).revision,
            1
        );
        assert_eq!(
            reopened.reap_until(Instant::now() + WAIT),
            ReadingWriterReap::Reaped
        );
    }
}
