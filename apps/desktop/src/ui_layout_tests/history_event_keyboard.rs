use rune::{Env, Key, KeyEvent, Mods, Runtime, TextEdit};
use siftivra_core::feed::FeedItem;

use super::super::view;
use crate::feed::FeedStatus;
use crate::state::{State, Workspace};

fn focused_element_key(runtime: &Runtime<State>) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.focused)
        .and_then(|element| element.key)
}

fn tab_to_element(runtime: &mut Runtime<State>, expected_key: &str) {
    for _ in 0..128 {
        runtime.key(KeyEvent {
            key: Key::Tab,
            mods: Mods::default(),
        });
        runtime.frame(0.0);
        if focused_element_key(runtime).as_deref() == Some(expected_key) {
            return;
        }
    }
    panic!("Tab did not reach {expected_key}");
}

#[test]
fn history_event_local_navigation_is_keyboard_reachable_and_does_not_send_requests() {
    let event_items = (1..=6)
        .map(|index| {
            let id = format!("event-{index:02}");
            FeedItem::new(
                &id,
                format!("Event article {index}"),
                format!("https://example.test/{id}"),
                "2026-12-20T03:00:00Z",
                "history-source",
            )
        })
        .collect::<Vec<_>>();
    let mut session =
        siftivra_core::archive::Session::new("event".to_owned()).expect("event id is valid");
    let first_request = session.start().expect("first event page starts");
    session
        .apply(
            &first_request,
            siftivra_core::archive::Page {
                requested_event_id: "event".to_owned(),
                identity: siftivra_core::archive::Identity {
                    canonical_id: "canonical-event".to_owned(),
                    registered_at_ms: 1_780_000_000_000,
                },
                limit: siftivra_core::archive::PAGE_LIMIT,
                raw_count: event_items.len(),
                rows: event_items
                    .iter()
                    .map(|item| siftivra_core::archive::Row {
                        key: Some(item.id.clone()),
                        visible: true,
                    })
                    .collect(),
                next: Some("event-06".to_owned()),
            },
        )
        .expect("first event page is valid");

    let state = State {
        workspace: Workspace::History,
        status: FeedStatus::HistoryEventRefreshed,
        remote_base_url: TextEdit::new("http://127.0.0.1:1"),
        history_results_base_url: Some("http://127.0.0.1:1".to_owned()),
        history_event_id: Some("event".to_owned()),
        history_event_session: Some(session),
        history_event_items: event_items,
        ..State::default()
    };
    let mut runtime = Runtime::new(state, view, (1920.0, 1080.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    runtime.set_full_keyboard_access(false);

    tab_to_element(&mut runtime, "history-event-next-loaded");
    runtime.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert_eq!(runtime.state.history_event_view_start, 4);
    assert_eq!(
        runtime
            .state
            .history_event_visible_items()
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["event-05", "event-06"]
    );

    tab_to_element(&mut runtime, "history-event-previous-loaded");
    runtime.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert_eq!(runtime.state.history_event_view_start, 0);
    assert_eq!(
        runtime
            .state
            .history_event_visible_items()
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["event-01", "event-02", "event-03", "event-04"]
    );
    assert!(runtime.state.remote_result.is_none());
    assert!(runtime.state.remote_control.is_none());
}
