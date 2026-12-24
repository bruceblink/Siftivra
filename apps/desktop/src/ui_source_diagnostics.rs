use rune::tok::TextStyle;
use rune::{El, col, row, text};

use crate::design_system::ThemeTokens;
use crate::feed::FeedStatus;
use crate::state::State;
use crate::ui_kit::{ControlSemantics, button, inspector_card};

const DETAIL_STYLE: TextStyle = TextStyle::new(12.5, 400.0);

#[derive(Clone, Copy)]
enum PageAction {
    First,
    Previous,
    Next,
    Last,
}

/// Provides the complete service diagnostics in bounded, keyboard-accessible
/// pages. The compact status notice remains a summary.
pub(super) fn panel(state: &State, theme: ThemeTokens) -> Option<El> {
    let (page, node_label) = match &state.status {
        FeedStatus::RemoteDegraded(degraded) => (degraded.diagnostics(), None),
        FeedStatus::RemoteBatchError { node, failure } => (
            failure.diagnostics(),
            Some(format!("Requested node · {}", node.node_id())),
        ),
        _ => return None,
    };
    let mut panel = inspector_card("source-diagnostics", theme).child(
        text("Source diagnostics")
            .font(TextStyle::new(14.0, 600.0))
            .color(theme.text),
    );
    if let Some(label) = node_label {
        panel = panel.child(
            text(label.clone())
                .label(label)
                .font(DETAIL_STYLE)
                .color(theme.text_secondary),
        );
    }
    if page.entries.is_empty() {
        panel = panel.child(
            text("The service returned no source details.")
                .font(DETAIL_STYLE)
                .color(theme.text_secondary),
        );
    }
    if page.count > 1 {
        panel = panel.child(page_controls(page.index, page.count, "top", theme));
    }
    for (index, entry) in page.entries.into_iter().enumerate() {
        panel = panel.child(
            text(entry.clone())
                .key(format!("source-diagnostic-{index}"))
                .label(entry)
                .font(DETAIL_STYLE)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        );
    }
    if page.count > 1 {
        panel = panel.child(page_controls(page.index, page.count, "bottom", theme));
    }
    Some(panel)
}

fn page_controls(index: usize, count: usize, position: &str, theme: ThemeTokens) -> El {
    let controls = [
        ("First", PageAction::First, index > 0),
        ("Previous", PageAction::Previous, index > 0),
        ("Next", PageAction::Next, index + 1 < count),
        ("Last", PageAction::Last, index + 1 < count),
    ];
    let mut result = col().w_full().min_w(0.0).gap(4.0).child(
        text(format!("Page {} of {count}", index + 1))
            .font(DETAIL_STYLE)
            .color(theme.text_secondary),
    );
    for pair in controls.chunks(2) {
        let buttons = pair.iter().map(|(label, action, enabled)| {
            let action = *action;
            let semantics = ControlSemantics {
                disabled: !enabled,
                ..ControlSemantics::interactive()
            };
            button(
                format!("diagnostics-{position}-{label}"),
                *label,
                theme,
                semantics,
            )
            .label(format!("{label} source diagnostics page"))
            .w(78.0)
            .h(32.0)
            .tab_always(true)
            .press_on_return()
            .on_press(move |state: &mut State| change_page(state, action))
        });
        result = result.child(row().gap(4.0).children(buttons));
    }
    result
}

fn change_page(state: &mut State, action: PageAction) {
    let (index, count) = match &state.status {
        FeedStatus::RemoteDegraded(degraded) => {
            let page = degraded.diagnostics();
            (page.index, page.count)
        }
        FeedStatus::RemoteBatchError { failure, .. } => {
            let page = failure.diagnostics();
            (page.index, page.count)
        }
        _ => return,
    };
    let next = match action {
        PageAction::First => 0,
        PageAction::Previous => index.saturating_sub(1),
        PageAction::Next => (index + 1).min(count - 1),
        PageAction::Last => count - 1,
    };
    match &mut state.status {
        FeedStatus::RemoteDegraded(degraded) => degraded.diagnostic_page = next,
        FeedStatus::RemoteBatchError { failure, .. } => failure.diagnostic_page = next,
        _ => {}
    }
}
