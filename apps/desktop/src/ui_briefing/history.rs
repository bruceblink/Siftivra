//! Compact navigation for the briefing's visited pages.

use crate::briefing::BriefingMode;
use crate::design_system::ThemeTokens;
use crate::state::State;
use rune::{Chord, ChordKey, ChordMod, El, Icon, KeyEvent, KeyPlatform, Tx, col, icon, row};

// Siftivra's local chevrons use the same stroke weight as the other line icons.
static BACK: Icon = Icon::svg(
    "siftivra-history-back",
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m15 6-6 6 6 6"/></svg>"#,
);
static FORWARD: Icon = Icon::svg(
    "siftivra-history-forward",
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m9 6 6 6-6 6"/></svg>"#,
);

fn arrow(back: bool, enabled: bool, theme: ThemeTokens) -> El {
    let (key, label, help, glyph) = if back {
        (
            "briefing-history-back",
            "Back",
            "Go back in briefing history",
            &BACK,
        )
    } else {
        (
            "briefing-history-forward",
            "Forward",
            "Go forward in briefing history",
            &FORWARD,
        )
    };
    let button = row()
        .key(key)
        .role("button")
        .label(label)
        .help(help)
        .help_keys(if cfg!(target_os = "macos") {
            vec!["⌘", if back { "[" } else { "]" }]
        } else {
            Vec::new()
        })
        .size(34.0, 34.0)
        .center()
        .radius(theme.radius.control)
        .disabled(!enabled)
        .focusable(enabled)
        .tab_always(enabled)
        .press_on_return()
        .child(
            icon(glyph, 18.0)
                .color(if enabled {
                    theme.text_secondary
                } else {
                    theme.separator
                })
                .a11y_hidden(),
        );
    if !enabled {
        return button;
    }
    button
        .hover_fill(theme.hover)
        .press_fill(theme.press)
        .focus_ring(2.0, 2.0, theme.focus)
        .on_press(move |state: &mut State| {
            if back {
                state.briefing_go_back();
            } else {
                state.briefing_go_forward();
            }
        })
}

pub(super) fn controls(state: &State, theme: ThemeTokens) -> El {
    let available = !state.briefing.topic_reset_confirm
        && state.pending_quit == crate::state::PendingQuitState::Idle;
    row()
        .key("briefing-history-controls")
        .center_y()
        .gap(2.0)
        .child(arrow(
            true,
            available && state.briefing_can_go_back(),
            theme,
        ))
        .child(arrow(
            false,
            available && state.briefing_can_go_forward(),
            theme,
        ))
        .children(state.briefing.has_navigation_restore().then(|| {
            // Mount after the destination is committed so layout reads and focus
            // refer to its controls, including a newly mounted compact pane.
            col()
                .key("briefing-history-restore")
                .size(0.0, 0.0)
                .a11y_hidden()
                .on_mount(restore)
        }))
}

/// Window shortcuts follow the active keyboard layout and leave edits and
/// confirmation decisions to their focused controls.
pub(super) fn on_key(state: &mut State, event: &KeyEvent, tx: &Tx) -> bool {
    if tx.key_platform() != KeyPlatform::Mac
        || tx.text_focused()
        || event.mods.shift
        || state.briefing.topic_reset_confirm
        || state.pending_quit != crate::state::PendingQuitState::Idle
        || state.gallery_mode
    {
        return false;
    }
    let chord = |key| Chord::new(ChordKey::Char(key)).with(ChordMod::Primary);
    if chord('[').matches_tx(event, tx) && state.briefing_can_go_back() {
        state.briefing_go_back();
        true
    } else if chord(']').matches_tx(event, tx) && state.briefing_can_go_forward() {
        state.briefing_go_forward();
        true
    } else {
        false
    }
}

fn restore(state: &mut State, tx: &mut Tx) {
    if let Some((focus, offset, resized)) = state.briefing.take_navigation_restore() {
        // Arrow navigation handles restoration here, including when the wide
        // detail pane stays mounted. Avoid a second evidence-return restore.
        state.briefing.take_evidence_return();
        let list = !state.briefing.is_navigation_detail();
        let scroll = if list {
            "briefing-list-scroll"
        } else {
            "briefing-detail-scroll"
        };
        let fallback = if list {
            match state.briefing.mode {
                BriefingMode::Overview => "briefing-overview",
                BriefingMode::Following => "briefing-following",
            }
        } else if state.briefing.selected_evidence().is_some() {
            "briefing-evidence-title"
        } else {
            "briefing-event-title"
        };
        if !state.briefing.compact_layout {
            if list {
                tx.scroll_to_instant_f64(
                    "briefing-detail-scroll",
                    0.0,
                    state.briefing.event_scroll,
                );
            } else {
                tx.scroll_to_instant_f64("briefing-list-scroll", 0.0, state.briefing.list_scroll);
            }
        }
        if let Some(key) = focus {
            tx.read_layout::<State>(key.clone(), move |_, rect, tx| {
                if rect.is_some() && resized {
                    tx.scroll_center_unless_visible_in_instant(scroll, key.clone());
                } else {
                    tx.scroll_to_instant_f64(
                        scroll,
                        0.0,
                        if rect.is_some() { offset } else { 0.0 },
                    );
                }
                tx.focus(if rect.is_some() { &key } else { fallback }, true);
            });
        } else {
            tx.scroll_to_instant_f64(scroll, 0.0, offset);
            tx.focus(fallback, true);
        }
    }
}
