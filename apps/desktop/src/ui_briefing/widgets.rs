use crate::design_system::{ThemeTokens, typography};
use crate::state::State;
use rune::tok::TextStyle;
use rune::{El, col, row, text};

pub(super) fn eyebrow(label: impl Into<String>, theme: ThemeTokens) -> El {
    text(label.into())
        .font(typography::CAPTION)
        .color(theme.accent)
        .wrap_anywhere()
}

pub(super) fn heading(label: impl Into<String>, style: TextStyle, theme: ThemeTokens) -> El {
    text(label.into())
        .font(style)
        .color(theme.text)
        .wrap_anywhere()
}

pub(super) fn body(label: impl Into<String>, theme: ThemeTokens) -> El {
    text(label.into())
        .font(typography::BODY)
        .color(theme.text)
        .wrap_anywhere()
}

pub(super) fn muted(label: impl Into<String>, theme: ThemeTokens) -> El {
    text(label.into())
        .font(typography::META)
        .color(theme.text_secondary)
        .wrap_anywhere()
}

pub(super) fn button(
    key: impl Into<String>,
    label: impl Into<String>,
    selected: bool,
    theme: ThemeTokens,
    action: impl Fn(&mut State) + 'static,
) -> El {
    button_surface(key, label, selected, theme).on_press(action)
}

pub(super) fn button_surface(
    key: impl Into<String>,
    label: impl Into<String>,
    selected: bool,
    theme: ThemeTokens,
) -> El {
    let label = label.into();
    row()
        .key(key.into())
        .role("button")
        .label(label.clone())
        .help(label.clone())
        .focusable(true)
        .press_on_return()
        .tab_always(true)
        .a11y_selected(selected)
        .focus_selected(selected)
        .h(typography::CONTROL_HEIGHT)
        .px(12.0)
        .py(7.0)
        .center()
        .radius(theme.radius.control)
        .border(
            1.0,
            if selected {
                theme.focus
            } else {
                theme.control_border
            },
        )
        .fill(if selected {
            theme.selected
        } else {
            theme.surface
        })
        .hover_fill(theme.hover)
        .focus_ring(2.0, 2.0, theme.focus)
        .child(
            text(label)
                .font(typography::ACTION)
                .color(theme.text)
                .shrink()
                .min_w(0.0)
                .truncate(),
        )
}

pub(super) fn surface(key: impl Into<String>, theme: ThemeTokens) -> El {
    col()
        .key(key.into())
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .padding(16.0)
        .radius(theme.radius.surface)
        .border(1.0, theme.card_border)
        .fill(theme.card)
}

pub(super) fn rule(theme: ThemeTokens) -> El {
    col().w_full().h(1.0).fill(theme.separator).a11y_hidden()
}
