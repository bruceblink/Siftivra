//! Small Rune primitives owned by the Siftivra UI layer.
//!
//! This adapter intentionally uses the fixed `rune` `El` builder instead of
//! adding `rune-kit` to the desktop dependency graph in this slice. It keeps
//! semantic product tokens and accessibility metadata in one place while the
//! component gallery decides which Rune Kit components are worth adopting.

use rune::tok::TextStyle;
use rune::{El, TextEdit, col, el, icon, row, text, text_input};

use crate::design_system::{ThemeTokens, typography};

pub(crate) mod icons;

/// Primary content and its single secondary indentation, measured from each
/// panel's inner edge. Selection rails are reserved separately from this inset.
pub(crate) const CONTENT_INSET: f32 = crate::ui_geometry::DETAIL_CONTENT_INSET;
pub(crate) const SECONDARY_INSET: f32 = 8.0;
pub(crate) const SELECTION_RAIL: f32 = 3.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NoticeTone {
    Info,
    Error,
    Success,
    Warning,
    Offline,
}

/// Returns the shared inspector surface for an article, event or summary.
pub(crate) fn inspector_card(key: impl Into<String>, theme: ThemeTokens) -> El {
    let key = key.into();
    let card = col()
        .key(key)
        .w_full()
        .min_w(0.0)
        .shrink()
        .px(theme.spacing.lg)
        .py(theme.spacing.lg)
        .gap(theme.spacing.sm)
        .radius(if theme.dark {
            theme.radius.surface
        } else {
            0.0
        })
        .border(1.0, theme.card_border)
        .fill(theme.card);
    if theme.dark {
        card
    } else {
        card.border_sides([1.0, 0.0, 0.0, 0.0], theme.separator)
    }
}

/// Builds an inspector action with the same size, border and focus states.
/// Event controls opt into Return and restricted Tab navigation. Reading
/// actions keep their existing keyboard behavior.
pub(crate) fn inspector_action(
    key: impl Into<String>,
    accessible_label: &'static str,
    visible_label: &'static str,
    glyph: Option<&'static rune::Icon>,
    selected: bool,
    event_control: bool,
    theme: ThemeTokens,
) -> El {
    let key = key.into();
    let mut action = row()
        .key(key)
        .role("button")
        .label(accessible_label)
        .focusable(true)
        .focus_selected(selected)
        .a11y_selected(selected)
        .h(typography::CONTROL_HEIGHT)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .radius(theme.radius.control)
        .border(if theme.dark { 1.0 } else { 0.0 }, theme.separator)
        .fill(if selected {
            theme.selected
        } else {
            theme.surface
        })
        .hover_fill(theme.hover)
        .hover_border(theme.focus)
        .press_fill(theme.press)
        .focus_ring(2.0, 2.0, theme.focus)
        .help(accessible_label);
    if let Some(glyph) = glyph {
        action = action.child(
            icon(glyph, 14.0)
                .color(if selected {
                    theme.accent
                } else {
                    theme.text_secondary
                })
                .a11y_hidden(),
        );
    }
    action = action.child(
        text(visible_label)
            .font(typography::ACTION)
            .color(theme.text),
    );
    if event_control {
        action = action.press_on_return().tab_always(true);
    }
    action
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ControlSemantics {
    pub(crate) focusable: bool,
    pub(crate) disabled: bool,
    pub(crate) selected: bool,
    pub(crate) pressed: bool,
    pub(crate) loading: bool,
}

impl ControlSemantics {
    pub(crate) const fn interactive() -> Self {
        Self {
            focusable: true,
            disabled: false,
            selected: false,
            pressed: false,
            loading: false,
        }
    }

    pub(crate) const fn accepts_activation(self) -> bool {
        !self.disabled && !self.loading
    }

    /// Returns whether the control can remain in the keyboard focus order.
    /// Disabled and loading controls are inert even when their source semantic
    /// state was marked focusable.
    pub(crate) const fn is_focusable(self) -> bool {
        self.focusable && self.accepts_activation()
    }
}

fn accessible_control_label(label: String, semantics: ControlSemantics) -> String {
    if semantics.loading {
        format!("{label} · Loading")
    } else {
        label
    }
}

/// Build a semantic button surface. The caller owns `on_press` so this module
/// cannot depend on the desktop `State` or duplicate business commands.
pub(crate) fn button(
    key: impl Into<String>,
    label: impl Into<String>,
    theme: ThemeTokens,
    semantics: ControlSemantics,
) -> El {
    let key = key.into();
    let label = label.into();
    let inert = !semantics.accepts_activation();
    let fill = if inert {
        theme.bg
    } else if semantics.selected || semantics.pressed {
        theme.accent
    } else {
        theme.surface
    };
    let text_color = if semantics.selected || semantics.pressed {
        theme.accent_text
    } else {
        theme.text
    };
    let accessible_label = accessible_control_label(label.clone(), semantics);
    let mut button = el()
        .key(key)
        .role("button")
        .label(accessible_label)
        .focusable(semantics.is_focusable())
        .focus_selected(semantics.selected)
        .disabled(inert)
        .size(180.0, typography::CONTROL_HEIGHT)
        .radius(theme.radius.control)
        .center()
        .fill(fill)
        .child(text(label).font(typography::ACTION).color(text_color));
    if !theme.dark && semantics.is_focusable() {
        button = button
            .border(1.0, theme.control_border)
            .focus_ring(2.0, 2.0, theme.focus);
    }
    button
}

/// Build a compact icon-only control with an explicit accessible label.
pub(crate) fn icon_button(
    key: impl Into<String>,
    icon: impl Into<String>,
    label: impl Into<String>,
    theme: ThemeTokens,
    semantics: ControlSemantics,
) -> El {
    let key = key.into();
    let icon = icon.into();
    let label = label.into();
    let inert = !semantics.accepts_activation();
    let fill = if inert {
        theme.bg
    } else if semantics.selected || semantics.pressed {
        theme.accent
    } else {
        theme.bg
    };
    let text_color = if semantics.selected || semantics.pressed {
        theme.accent_text
    } else {
        theme.text
    };
    let accessible_label = accessible_control_label(label, semantics);
    let mut button = row()
        .key(key)
        .role("button")
        .label(accessible_label)
        .focusable(semantics.is_focusable())
        .focus_selected(semantics.selected)
        .disabled(inert)
        .size(36.0, 36.0)
        .radius(theme.radius.control)
        .center()
        .fill(fill)
        .child(text(icon).color(text_color));
    if !theme.dark && semantics.is_focusable() {
        button = button
            .border(1.0, theme.control_border)
            .focus_ring(2.0, 2.0, theme.focus);
    }
    button
}

/// Build a labelled single-line text input. Editing callbacks remain with the
/// view so focus, IME and state ownership do not move into this adapter.
pub(crate) fn text_field(
    edit: &TextEdit,
    style: TextStyle,
    key: impl Into<String>,
    label: impl Into<String>,
    placeholder: impl Into<String>,
    theme: ThemeTokens,
) -> El {
    let key = key.into();
    text_input(edit, style)
        .key(key)
        .label(label)
        .placeholder(placeholder, theme.text_secondary)
        .single_line()
        .focusable(true)
}

/// Build a persistent status surface with the correct live-region semantics.
pub(crate) fn status_notice(
    key: impl Into<String>,
    message: impl Into<String>,
    tone: NoticeTone,
    theme: ThemeTokens,
) -> El {
    let key = key.into();
    let message_key = format!("{key}-message");
    let message = message.into();
    let (fill, color) = tone_colors(tone, theme);
    col()
        .key(key)
        .role("status")
        .label(message.clone())
        .w_full()
        .min_w(0.0)
        .padding(10.0)
        .radius(theme.radius.control)
        .border(1.0, theme.separator)
        .fill(fill)
        .child(
            text(message)
                .key(message_key)
                .w_full()
                .shrink()
                .min_w(0.0)
                .color(color)
                .wrap_anywhere(),
        )
}

/// Apply the common focus/selection semantics to a custom surface.
pub(crate) fn focus_ring(element: El, theme: ThemeTokens, selected: bool) -> El {
    element
        .focusable(true)
        .focus_selected(selected)
        .border(if selected { 2.0 } else { 1.0 }, theme.focus)
}

fn tone_colors(tone: NoticeTone, theme: ThemeTokens) -> (rune::Color, rune::Color) {
    match tone {
        NoticeTone::Info | NoticeTone::Offline => (theme.bg, theme.text_secondary),
        NoticeTone::Error => (theme.bg, theme.danger),
        NoticeTone::Success => (theme.bg, theme.success),
        NoticeTone::Warning => (theme.bg, theme.warning),
    }
}

#[cfg(test)]
mod tests {
    use super::{ControlSemantics, NoticeTone, accessible_control_label, tone_colors};
    use crate::design_system::ThemeTokens;

    #[test]
    fn control_semantics_fail_closed_when_disabled() {
        let semantics = ControlSemantics {
            focusable: false,
            disabled: true,
            selected: false,
            pressed: false,
            loading: false,
        };
        assert!(!semantics.focusable);
        assert!(semantics.disabled);
        assert!(!semantics.selected);
        assert!(!semantics.accepts_activation());
    }

    #[test]
    fn interactive_controls_are_focusable_and_not_disabled() {
        let semantics = ControlSemantics::interactive();
        assert!(semantics.focusable);
        assert!(!semantics.disabled);
        assert!(semantics.accepts_activation());
    }

    #[test]
    fn pressed_and_loading_states_are_distinct_and_loading_fails_closed() {
        let pressed = ControlSemantics {
            pressed: true,
            ..ControlSemantics::interactive()
        };
        let loading = ControlSemantics {
            loading: true,
            ..ControlSemantics::interactive()
        };
        assert!(pressed.pressed);
        assert!(pressed.accepts_activation());
        assert!(loading.loading);
        assert!(!loading.accepts_activation());
    }

    #[test]
    fn disabled_and_loading_controls_leave_keyboard_focus_and_announce_loading() {
        let disabled = ControlSemantics {
            disabled: true,
            ..ControlSemantics::interactive()
        };
        let loading = ControlSemantics {
            loading: true,
            ..ControlSemantics::interactive()
        };

        assert!(!disabled.is_focusable());
        assert!(!disabled.accepts_activation());
        assert!(!loading.is_focusable());
        assert!(!loading.accepts_activation());
        assert_eq!(
            accessible_control_label("Refresh articles".to_owned(), loading),
            "Refresh articles · Loading"
        );
    }

    #[test]
    fn selected_and_pressed_controls_remain_focusable_and_activatable() {
        for semantics in [
            ControlSemantics {
                selected: true,
                ..ControlSemantics::interactive()
            },
            ControlSemantics {
                pressed: true,
                ..ControlSemantics::interactive()
            },
        ] {
            assert!(semantics.is_focusable());
            assert!(semantics.accepts_activation());
        }
    }

    #[test]
    fn notice_tones_map_to_distinct_semantic_colors() {
        let theme = ThemeTokens::for_appearance(true);
        let (_, info) = tone_colors(NoticeTone::Info, theme);
        let (_, error) = tone_colors(NoticeTone::Error, theme);
        let (_, success) = tone_colors(NoticeTone::Success, theme);
        let (_, warning) = tone_colors(NoticeTone::Warning, theme);
        let (_, offline) = tone_colors(NoticeTone::Offline, theme);
        assert_eq!(info, theme.text_secondary);
        assert_eq!(error, theme.danger);
        assert_eq!(success, theme.success);
        assert_eq!(warning, theme.warning);
        assert_eq!(offline, theme.text_secondary);
        assert_ne!(error, warning);
    }
}
