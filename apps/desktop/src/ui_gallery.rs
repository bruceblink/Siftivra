//! Offline component gallery for U2.3 visual and semantic evidence.
//!
//! The gallery is a separate Rune scene. It renders only synthetic controls
//! and never calls a worker, transport, persistence adapter, or reducer.

use rune::tok;
use rune::{Cx, El, col, row, text};

use crate::design_system::ThemeTokens;
use crate::state::State;
use crate::ui_kit::{
    ControlSemantics, NoticeTone, button, focus_ring, icon_button, status_notice, text_field,
};

pub(crate) const GALLERY_KEYS: &[&str] = &[
    "ui-gallery",
    "gallery-button-default",
    "gallery-button-selected",
    "gallery-button-pressed",
    "gallery-button-disabled",
    "gallery-button-loading",
    "gallery-action-status",
    "gallery-icon-save",
    "gallery-icon-read",
    "gallery-icon-hidden",
    "gallery-text-input",
    "gallery-status-info",
    "gallery-status-error",
    "gallery-status-success",
    "gallery-status-warning",
    "gallery-status-offline",
    "gallery-focus-ring",
];

pub(crate) fn gallery_scene(state: &mut State) {
    state.gallery_mode = true;
}

pub(crate) fn view(state: &State, _cx: &mut Cx<State>) -> El {
    debug_assert!(!GALLERY_KEYS.is_empty());
    let theme = ThemeTokens::for_appearance(true);
    let input = rune::TextEdit::new("Component search");

    let default_button = button(
        "gallery-button-default",
        "Default button",
        theme,
        ControlSemantics::interactive(),
    )
    .on_press(|state: &mut State| state.record_gallery_activation("gallery-button-default"));
    let selected_button = button(
        "gallery-button-selected",
        "Selected button",
        theme,
        ControlSemantics {
            focusable: true,
            disabled: false,
            selected: true,
            pressed: false,
            loading: false,
        },
    );
    let disabled_button = button(
        "gallery-button-disabled",
        "Disabled button",
        theme,
        ControlSemantics {
            focusable: false,
            disabled: true,
            selected: false,
            pressed: false,
            loading: false,
        },
    );
    let pressed_button = button(
        "gallery-button-pressed",
        "Pressed button",
        theme,
        ControlSemantics {
            pressed: true,
            ..ControlSemantics::interactive()
        },
    );
    let loading_button = button(
        "gallery-button-loading",
        "Refresh articles",
        theme,
        ControlSemantics {
            loading: true,
            ..ControlSemantics::interactive()
        },
    );

    let icon_save = icon_button(
        "gallery-icon-save",
        "★",
        "Save article",
        theme,
        ControlSemantics::interactive(),
    );
    let icon_read = icon_button(
        "gallery-icon-read",
        "✓",
        "Mark article read",
        theme,
        ControlSemantics {
            focusable: true,
            disabled: false,
            selected: true,
            pressed: false,
            loading: false,
        },
    );
    let icon_hidden = icon_button(
        "gallery-icon-hidden",
        "×",
        "Hide article",
        theme,
        ControlSemantics {
            focusable: false,
            disabled: true,
            selected: false,
            pressed: false,
            loading: false,
        },
    );

    let text_input = text_field(
        &input,
        tok::type_::BODY,
        "gallery-text-input",
        "Component search",
        "Search components",
        theme,
    )
    .w(320.0)
    .h(40.0);

    let status_grid = col().key("gallery-statuses").w_full().gap(8.0).children([
        status_notice(
            "gallery-status-info",
            "Info · local fixture is ready",
            NoticeTone::Info,
            theme,
        ),
        status_notice(
            "gallery-status-error",
            "Error · refresh failed; previous rows remain",
            NoticeTone::Error,
            theme,
        ),
        status_notice(
            "gallery-status-success",
            "Success · opt-in state enabled locally",
            NoticeTone::Success,
            theme,
        ),
        status_notice(
            "gallery-status-warning",
            "Warning · response is partial",
            NoticeTone::Warning,
            theme,
        ),
        status_notice(
            "gallery-status-offline",
            "Offline · no service request started",
            NoticeTone::Offline,
            theme,
        ),
    ]);

    let focus_surface = focus_ring(
        row()
            .key("gallery-focus-ring")
            .role("group")
            .label("Focus ring sample")
            .w(320.0)
            .h(44.0)
            .center()
            .fill(theme.surface)
            .child(text("Focus ring sample").color(theme.text)),
        theme,
        true,
    );

    col()
        .key("ui-gallery")
        .w_full()
        .h_full()
        .padding(24.0)
        .gap(18.0)
        .fill(theme.canvas)
        .child(
            text("Siftivra UI Kit gallery")
                .font(tok::type_::TITLE)
                .color(theme.text),
        )
        .child(
            text("Offline synthetic states · no network · Rune El adapter")
                .color(theme.text_secondary),
        )
        .child(
            row()
                .key("gallery-action-status")
                .role("status")
                .label(format!(
                    "Gallery actions: {} · {}",
                    state.gallery_action_count, state.gallery_last_action
                ))
                .w_full()
                .padding(10.0)
                .radius(theme.radius.control)
                .fill(theme.bg)
                .child(
                    text(format!(
                        "Gallery actions: {} · {}",
                        state.gallery_action_count, state.gallery_last_action
                    ))
                    .color(theme.text_secondary),
                ),
        )
        .child(
            row()
                .key("gallery-buttons")
                .w_full()
                .flex_wrap()
                .gap(12.0)
                .children([
                    default_button,
                    selected_button,
                    pressed_button,
                    disabled_button,
                    loading_button,
                ]),
        )
        .child(row().key("gallery-icon-buttons").gap(12.0).children([
            icon_save,
            icon_read,
            icon_hidden,
        ]))
        .child(text_input)
        .child(focus_surface)
        .child(status_grid)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::GALLERY_KEYS;

    #[test]
    fn gallery_keys_are_unique_and_nonempty() {
        assert!(GALLERY_KEYS.iter().all(|key| !key.is_empty()));
        let keys = GALLERY_KEYS.iter().copied().collect::<BTreeSet<_>>();
        assert_eq!(keys.len(), GALLERY_KEYS.len());
    }
}
