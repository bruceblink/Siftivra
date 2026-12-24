use rune::{Cx, Env, Runtime};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use super::{ReadingActionState, detail_open_url, detail_panel, detail_reading_action_state};
use crate::design_system::ThemeTokens;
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
    assert!(
        elements.iter().any(|element| {
            element.key.as_deref() == Some("detail-bookmark") && element.disabled
        })
    );
}
