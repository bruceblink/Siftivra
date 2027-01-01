use rune::{Cx, Env, Runtime};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use super::{
    ReadingActionState, detail_open_url, detail_panel, detail_reading_action_state,
    reading_persistence_label,
};
use crate::design_system::ThemeTokens;
use crate::reading_persistence::ReadingOutboxPending;
use crate::state::{PendingQuitState, State};

struct ExpectedReadingAction {
    next_status: ReadingStatus,
    label: &'static str,
    visible_label: &'static str,
    glyph_name: &'static str,
    selected: bool,
}

fn assert_action_state(actual: ReadingActionState, expected: ExpectedReadingAction) {
    assert_eq!(actual.next_status, expected.next_status);
    assert_eq!(actual.label, expected.label);
    assert_eq!(actual.visible_label, expected.visible_label);
    assert_eq!(actual.glyph.name, expected.glyph_name);
    assert_eq!(actual.selected, expected.selected);
}

#[test]
fn detail_reading_actions_toggle_the_existing_mutually_exclusive_status() {
    assert_action_state(
        detail_reading_action_state("save", ReadingStatus::Unread),
        ExpectedReadingAction {
            next_status: ReadingStatus::Saved,
            label: "Save article",
            visible_label: "Save",
            glyph_name: "lucide-bookmark",
            selected: false,
        },
    );
    assert_action_state(
        detail_reading_action_state("save", ReadingStatus::Saved),
        ExpectedReadingAction {
            next_status: ReadingStatus::Unread,
            label: "Unsave article",
            visible_label: "Saved",
            glyph_name: "lucide-bookmark",
            selected: true,
        },
    );
    assert_action_state(
        detail_reading_action_state("read", ReadingStatus::Read),
        ExpectedReadingAction {
            next_status: ReadingStatus::Unread,
            label: "Mark unread",
            visible_label: "Read",
            glyph_name: "lucide-book-open",
            selected: true,
        },
    );
    assert_action_state(
        detail_reading_action_state("hide", ReadingStatus::Hidden),
        ExpectedReadingAction {
            next_status: ReadingStatus::Unread,
            label: "Unhide article",
            visible_label: "Hidden",
            glyph_name: "lucide-eye-off",
            selected: true,
        },
    );
}

#[test]
fn selected_article_exposes_saving_durable_queue_and_failure_states() {
    let mut state = State {
        persistence_path: Some("synthetic-reading.sqlite".into()),
        persistence_state: crate::state::PersistenceState::Starting,
        ..State::default()
    };
    assert!(state.set_reading_status("status-article", ReadingStatus::Saved));
    assert_eq!(
        state.reading_persistence_activity.as_deref(),
        Some("Saving reading state")
    );
    assert_eq!(
        reading_persistence_label("status-article", &state),
        Some("Saving")
    );
    state
        .reading_pending_updates
        .values_mut()
        .next()
        .expect("one synthetic pending update")
        .durably_queued = true;
    assert_eq!(
        reading_persistence_label("status-article", &state),
        Some("Durably queued")
    );
    state.reading_pending_updates.clear();
    let pending_scope = state.reading_scope.clone();
    state.reading_outbox_pending.insert(
        (pending_scope.clone(), "status-article".to_owned()),
        ReadingOutboxPending {
            scope: pending_scope,
            article_key: "status-article".to_owned(),
            status: ReadingStatus::Saved,
            operation_id: "synthetic-operation".to_owned(),
        },
    );
    assert_eq!(
        reading_persistence_label("status-article", &state),
        Some("Durably queued"),
        "startup hydration keeps durable pending visible after restart"
    );
    state.reading_outbox_pending.clear();
    state.reading_persistence_error = Some("synthetic write error".to_owned());
    assert_eq!(
        reading_persistence_label("status-article", &state),
        Some("Reading state needs attention"),
        "a cleared pending record cannot be presented as durable"
    );
    state.reading_pending_updates.clear();
    assert_eq!(
        reading_persistence_label("status-article", &state),
        Some("Reading state needs attention")
    );
}

#[test]
fn detail_open_action_keeps_only_safe_external_urls() {
    let valid = FeedItem::new(
        "article-safe",
        "Safe article",
        "https://example.test/article",
        "2026-12-23T10:00:00Z",
        "engineering",
    );
    let invalid = FeedItem::new(
        "article-unsafe",
        "Unsafe article",
        "javascript:alert(1)",
        "2026-12-23T10:00:00Z",
        "engineering",
    );

    assert_eq!(
        detail_open_url(&valid),
        Some("https://example.test/article")
    );
    assert_eq!(detail_open_url(&invalid), None);
}

#[test]
fn reading_controls_are_disabled_while_pending_quit_waits_for_storage() {
    fn view(state: &State, _: &mut Cx<State>) -> rune::El {
        detail_panel(
            state.feed_items.first(),
            state,
            ThemeTokens::for_mode(state.appearance),
        )
    }

    let mut state = State::default();
    let item = FeedItem::new(
        "pending-article",
        "Pending article",
        "https://example.test/pending-article",
        "2026-12-24T00:00:00Z",
        "fixture-source",
    );
    state.selected_item = Some(item.id.clone());
    state.feed_items.push(item);
    state.pending_quit = PendingQuitState::Saving {
        reason: rune::QuitReason::User,
        quit_reissue_sent: false,
    };

    let mut runtime = Runtime::new(state, view, (640.0, 480.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    let elements = runtime.elements();
    for key in [
        "detail-reading-save",
        "detail-reading-read",
        "detail-reading-hide",
    ] {
        assert!(
            elements
                .iter()
                .any(|element| element.key.as_deref() == Some(key) && element.disabled)
        );
    }
    for key in ["detail-bookmark", "detail-later"] {
        assert!(
            elements
                .iter()
                .any(|element| { element.key.as_deref() == Some(key) && element.disabled })
        );
    }
}

#[test]
fn restored_article_metadata_hides_internal_ids_and_shows_unknown_time() {
    fn view(state: &State, _: &mut Cx<State>) -> rune::El {
        detail_panel(
            state.feed_items.first(),
            state,
            ThemeTokens::for_mode(state.appearance),
        )
    }

    let internal_id = "a".repeat(64);
    let mut state = State::default();
    state.workspace = crate::state::Workspace::ReadingList;
    state.feed_items.push(FeedItem::new(
        &internal_id,
        "https://example.test/restored",
        "https://example.test/restored",
        "",
        "Reading",
    ));
    let mut runtime = Runtime::new(state, view, (640.0, 480.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    let elements = runtime.elements();
    assert!(
        elements
            .iter()
            .any(|element| element.text.as_deref() == Some("unknown"))
    );
    assert!(!elements.iter().any(|element| {
        element
            .text
            .as_deref()
            .is_some_and(|text| text.contains(&internal_id))
    }));

    let mut state = State::default();
    let item = FeedItem::new(
        "service-article-42",
        "Service article",
        "https://example.test/article",
        "2026-12-24T00:00:00Z",
        "fixture-source",
    );
    state.set_article_reading_status(&item, ReadingStatus::Saved);
    state.workspace = crate::state::Workspace::ReadingList;
    let list = state.reader_list_items();
    assert_eq!(
        state.article_display_id(list[0]),
        Some("service-article-42")
    );
    state.workspace = crate::state::Workspace::Feed;
    state.feed_items.push(item);
    let mut runtime = Runtime::new(state, view, (640.0, 480.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    assert!(
        runtime
            .elements()
            .iter()
            .any(|element| element.text.as_deref() == Some("Article ID · service-article-42"))
    );
}

#[test]
fn published_detail_uses_local_time_without_changing_the_source() {
    fn view(state: &State, _: &mut Cx<State>) -> rune::El {
        detail_panel(
            state.feed_items.first(),
            state,
            ThemeTokens::for_mode(state.appearance),
        )
    }
    let item = FeedItem::new(
        "published-time",
        "Synthetic article",
        "https://example.test/published",
        "2026-12-20T02:45:00Z",
        "fixture",
    );
    let state = State {
        feed_items: vec![item],
        ..State::default()
    };
    let mut runtime = Runtime::new(state, view, (640.0, 480.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    assert!(
        runtime
            .elements()
            .iter()
            .any(|element| { element.text.as_deref() == Some("Published (local time)") })
    );
    assert!(runtime.elements().iter().any(|element| {
        element.text.as_deref()
            == Some(crate::display_time::published("2026-12-20T02:45:00Z").as_str())
    }));
    assert_eq!(
        runtime.state.feed_items[0].published_at,
        "2026-12-20T02:45:00Z"
    );
}

#[test]
fn detail_later_action_toggles_only_the_later_decision() {
    fn view(state: &State, _: &mut Cx<State>) -> rune::El {
        detail_panel(
            state.feed_items.first(),
            state,
            ThemeTokens::for_mode(state.appearance),
        )
    }
    let mut state = State::default();
    let item = FeedItem::new(
        "later-article",
        "Later",
        "https://example.test/later",
        "",
        "fixture",
    );
    state.feed_items.push(item.clone());
    assert!(state.set_article_reading_status(&item, ReadingStatus::Saved));
    let mut runtime = Runtime::new(state, view, (640.0, 480.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    assert!(runtime.find("detail-later").is_some());
    runtime.click("detail-later");
    runtime.frame(0.0);
    assert!(runtime.state.article_later_at(&item).is_some());
    assert!(
        runtime
            .state
            .article_action_active(&item, ReadingStatus::Saved)
    );
    runtime.click("detail-later");
    runtime.frame(0.0);
    assert!(runtime.state.article_later_at(&item).is_none());
    assert!(
        runtime
            .state
            .article_action_active(&item, ReadingStatus::Saved)
    );
}
