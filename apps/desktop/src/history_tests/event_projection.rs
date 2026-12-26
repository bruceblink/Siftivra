use rune::{Env, Runtime, TextEdit};
use serde_json::{Value, json};
use siftivra_contract::{ArticleEventRequest, project_article_event_page};

use crate::feed::FeedStatus;
use crate::state::{State, Workspace};

use super::wait_for_poll;

#[test]
fn empty_event_page_automatically_requests_the_next_cursor() {
    exercise_empty_event_pages(1);
}

#[test]
fn five_empty_event_pages_wait_for_explicit_continuation() {
    exercise_empty_event_pages(5);
}

#[test]
fn expired_event_deadline_does_not_advance_the_cursor() {
    let endpoint = "https://fixture.test";
    let mut state = State {
        remote_base_url: TextEdit::new(endpoint),
        history_results_base_url: Some(endpoint.into()),
        history_results_node: Some(super::test_node(endpoint)),
        workspace: Workspace::History,
        ..State::default()
    };
    state
        .history_event_ids
        .insert("article".into(), "event-browse".into());
    state.begin_history_event_refresh_with_load_error("article", |request| {
        Ok(project_article_event_page(
            event_body(
                vec![event_row("row-03", "invalid URL", None, None)],
                Some("row-03"),
            ),
            request,
        )
        .unwrap())
    });
    state.history_event_deadline = Some(std::time::Instant::now());
    wait_for_poll(&mut state);
    assert!(matches!(state.status, FeedStatus::HistoryEventError(_)));
    assert!(state.history_event_items().is_empty());
    state.history_event_deadline =
        std::time::Instant::now().checked_add(std::time::Duration::from_secs(5));
    state.load_next_history_event_with_load_error(|request| {
        assert_eq!(request.after, None);
        Ok(project_article_event_page(
            event_body(
                vec![event_row(
                    "row-04",
                    "https://example.test/row-04",
                    Some("https://example.test/row-04"),
                    Some("Visible"),
                )],
                None,
            ),
            request,
        )
        .unwrap())
    });
    wait_for_poll(&mut state);
    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
    assert_eq!(state.history_event_items()[0].id, "row-04");
}

fn exercise_empty_event_pages(empty_pages: usize) {
    use std::net::TcpListener;
    use std::thread;
    use std::time::{Duration, Instant};

    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        listener.set_nonblocking(true).unwrap();
        for page in 0..empty_pages {
            let (mut stream, _) = crate::remote_transport_tests::accept_business(&listener);
            let request = super::read_http_request(&mut stream);
            let request = String::from_utf8(request).unwrap();
            assert!(request.starts_with("GET /api/v1/events/event-browse?"));
            let after = format!("after=row-{:02}", page + 3);
            assert!(request.contains(&after));
            let key = format!("row-{:02}", page + 4);
            let response = if page + 1 == empty_pages {
                event_body(
                    vec![event_row(
                        &key,
                        &format!("https://example.test/{key}"),
                        Some(&format!("https://example.test/{key}")),
                        Some("Visible"),
                    )],
                    None,
                )
            } else {
                event_body(vec![event_row(&key, "invalid URL", None, None)], Some(&key))
            };
            let body = serde_json::to_vec(&response).unwrap();
            use std::io::Write;
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
            stream.write_all(&body).unwrap();
        }
    });
    let mut state = State {
        remote_base_url: TextEdit::new(&endpoint),
        history_results_base_url: Some(endpoint.clone()),
        history_results_node: Some(super::test_node(&endpoint)),
        workspace: Workspace::History,
        ..State::default()
    };
    state
        .history_event_ids
        .insert("article".into(), "event-browse".into());
    state.begin_history_event_refresh_with_load_error("article", |request| {
        Ok(project_article_event_page(
            event_body(
                vec![event_row("row-03", "invalid URL", None, None)],
                Some("row-03"),
            ),
            request,
        )
        .unwrap())
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        state.poll_remote();
        if empty_pages == 5 && state.history_event_empty_pages == 5 {
            assert!(!state.has_remote_work());
            assert!(state.history_event_can_load_next());
            state.load_next_history_event();
        }
        if !state.history_event_items().is_empty() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "empty page did not continue automatically"
        );
        thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(
        state.history_event_items()[0].id,
        format!("row-{:02}", empty_pages + 3)
    );
    assert!(state.history_event_complete());
    server.join().unwrap();
}

fn event_row(
    key: &str,
    canonical_url: &str,
    item_url: Option<&str>,
    item_title: Option<&str>,
) -> Value {
    let mut item = json!({ "id": key });
    if let Some(title) = item_title {
        item["title"] = json!(title);
    }
    if let Some(url) = item_url {
        item["url"] = json!(url);
    }
    json!({
        "articleKey": key,
        "canonicalUrl": canonical_url,
        "title": format!("Registered article {key}"),
        "sourceIds": ["history-source"],
        "item": item
    })
}

fn event_body(items: Vec<Value>, next_cursor: Option<&str>) -> Value {
    json!({
        "data": {
            "eventId": "event-browse",
            "canonicalEventId": "canonical-browse",
            "registeredAt": 1780000000000_u64,
            "items": items
        },
        "meta": {
            "generatedAt": 1780000000000_u64,
            "itemCount": items.len(),
            "limit": 30,
            "nextCursor": next_cursor
        },
        "errors": []
    })
}

fn first_browse_page() -> siftivra_contract::ArticleEventPage {
    let request = ArticleEventRequest {
        event_id: "event-browse".into(),
        after: None,
        expected_identity: None,
    };
    project_article_event_page(
        event_body(
            vec![
                event_row(
                    "row-01",
                    "https://example.test/row-01",
                    Some("https://example.test/row-01"),
                    Some("Valid row"),
                ),
                event_row(
                    "row-02",
                    "invalid synthetic URL",
                    Some("https://example.test/row-02"),
                    Some("Invalid canonical URL"),
                ),
                event_row(
                    "row-03",
                    "https://example.test/row-03",
                    Some("https://example.test/row-03"),
                    None,
                ),
            ],
            Some("row-03"),
        ),
        &request,
    )
    .expect("the event page keeps valid article siblings")
}

fn last_browse_page(request: &ArticleEventRequest) -> siftivra_contract::ArticleEventPage {
    project_article_event_page(
        event_body(
            vec![
                event_row(
                    "row-01",
                    "https://example.test/row-01",
                    Some("https://example.test/row-01"),
                    Some("Duplicate row"),
                ),
                event_row(
                    "row-05",
                    "https://example.test/row-05",
                    Some("https://example.test/row-05"),
                    Some("Final row"),
                ),
                event_row(
                    "row-05",
                    "https://example.test/row-05-duplicate",
                    Some("https://example.test/row-05-duplicate"),
                    Some("Duplicate row should not replace the first row"),
                ),
            ],
            None,
        ),
        request,
    )
    .expect("the last event page preserves the same identity")
}

#[test]
fn history_event_projects_valid_siblings_and_advances_over_an_empty_projected_page() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        history_results_base_url: Some("https://fixture.test".into()),
        history_results_node: Some(super::test_node("https://fixture.test")),
        workspace: Workspace::History,
        ..State::default()
    };
    state
        .history_event_ids
        .insert("history-1".into(), "event-browse".into());

    let first = first_browse_page();
    state.begin_history_event_refresh_with_load_error("history-1", move |_| Ok(first));
    wait_for_poll(&mut state);

    assert_eq!(state.history_event_dropped_rows, 2);
    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
    assert_eq!(
        state
            .history_event_items()
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["row-01"]
    );
    assert!(state.history_event_can_load_next());

    let middle_request = ArticleEventRequest {
        event_id: "event-browse".into(),
        after: Some("row-03".into()),
        expected_identity: Some(siftivra_contract::ArticleEventIdentity {
            canonical_event_id: "canonical-browse".into(),
            registered_at: 1780000000000,
        }),
    };
    let middle = project_article_event_page(
        event_body(
            vec![event_row(
                "row-04",
                "https://example.test/row-04",
                None,
                Some("Missing item URL"),
            )],
            Some("row-04"),
        ),
        &middle_request,
    )
    .expect("an all-invalid projection still carries its validated cursor");
    // The next empty page reaches the automatic continuation limit.
    state.history_event_empty_pages = 4;
    state.load_next_history_event_with_load_error(move |request| {
        assert_eq!(request.after.as_deref(), Some("row-03"));
        Ok(middle)
    });
    wait_for_poll(&mut state);

    assert_eq!(state.history_event_dropped_rows, 3);
    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
    assert_eq!(
        state
            .history_event_items()
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["row-01"]
    );
    assert!(state.history_event_can_load_next());

    let final_request = ArticleEventRequest {
        after: Some("row-04".into()),
        ..middle_request
    };
    let last_page = last_browse_page(&final_request);
    state.load_next_history_event_with_load_error(move |request| {
        assert_eq!(request.after.as_deref(), Some("row-04"));
        Ok(last_page)
    });
    wait_for_poll(&mut state);

    assert_eq!(state.history_event_dropped_rows, 3);
    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
    assert_eq!(
        state
            .history_event_items()
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["row-01", "row-05"]
    );
    assert_eq!(
        state.history_event_items()[1].title,
        "Registered article row-05"
    );
    assert!(state.history_event_complete());
}

#[test]
fn skipped_event_rows_have_one_accessible_warning_in_the_event_panel() {
    let state = State {
        workspace: Workspace::History,
        status: FeedStatus::HistoryEventRefreshed,
        history_event_id: Some("event-browse".into()),
        history_event_dropped_rows: 3,
        ..State::default()
    };
    let mut runtime = Runtime::new(state, crate::ui::view, (1280.0, 720.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    let warning = runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("history-event-skipped-rows"))
        .expect("the event panel exposes the dropped-row warning");

    assert_eq!(warning.role, "status");
    assert_eq!(
        warning.label.as_deref(),
        Some("Skipped 3 invalid event article row(s).")
    );
    assert_eq!(
        runtime
            .elements()
            .iter()
            .filter(|element| element.key.as_deref() == Some("history-event-skipped-rows"))
            .count(),
        1
    );
}
