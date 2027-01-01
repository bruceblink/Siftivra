//! One-hop view of the selected update's validated evidence. No edges are
//! inferred from titles, dates, other events, or neighboring timeline entries.

use crate::briefing::GraphSelection;
use crate::design_system::{ThemeTokens, typography};
use crate::state::State;
use rune::{El, Tx, col, el, row, text};
use siftivra_core::briefing::{EvidenceItem, EvidenceRole, UpdateKey, UpdateView};

use super::super::{
    evidence,
    widgets::{body, button, button_surface, detail_focus, eyebrow, muted, surface},
};
use super::kind_label;

const PAGE_SIZE: usize = 6;
const RAIL_WIDTH: f32 = 18.0;
const EDGE_WIDTH: f32 = 96.0;
const PORT_Y: f32 = 22.0;

fn id(key: UpdateKey) -> String {
    format!("{}-{}-{}", key.event, key.node, key.version)
}

/// The rail stretches with each row, including expanded details. Adjacent rows
/// meet without gaps; the last row stops at its port.
fn rail(key: String, first: bool, last: bool, theme: ThemeTokens) -> El {
    let line = el()
        .key(format!("graph-rail-{key}"))
        .absolute(8.0, if first { PORT_Y } else { 0.0 })
        .w(2.0)
        .fill(theme.accent);
    let line = if last {
        line.h(if first { 0.0 } else { PORT_Y })
    } else {
        // The first segment may overlap the following segment when expanded.
        line.h_full()
    };
    col()
        .w(RAIL_WIDTH)
        .self_stretch()
        .a11y_hidden()
        .child(line)
        .child(
            el().absolute(9.0, PORT_Y - 1.0)
                .w(9.0)
                .h(2.0)
                .fill(theme.accent),
        )
        .child(
            el().key(format!("graph-port-{key}"))
                .absolute(4.0, PORT_Y - 4.0)
                .size(10.0, 10.0)
                .radius(5.0)
                .fill(theme.accent),
        )
}

fn control(key: String, label: String, selected: bool, theme: ThemeTokens) -> El {
    let surface = row()
        .key(key.clone())
        .role("button")
        .label(label.clone())
        .focusable(true)
        .tab_always(true)
        .press_on_return()
        .a11y_selected(selected)
        .focus_selected(selected)
        .min_h(44.0)
        .w_full()
        .min_w(0.0)
        .px(8.0)
        .py(6.0)
        .center_y()
        .radius(theme.radius.control)
        .border(
            1.0,
            if selected {
                theme.focus
            } else {
                theme.control_border
            },
        )
        .fill(if selected { theme.selected } else { theme.card })
        .hover_fill(theme.hover)
        .focus_ring(2.0, 2.0, theme.focus)
        .child(
            text(label)
                .font(typography::ACTION)
                .color(theme.text)
                .wrap_anywhere(),
        );
    detail_focus(surface, key)
}

fn select_control(surface: El, key: UpdateKey, selection: GraphSelection, heading: String) -> El {
    surface.on_press(move |state: &mut State, tx: &mut Tx| {
        state.briefing.graph.select(key, selection.clone());
        // Reveal only the heading; the excerpt can be taller than the viewport.
        tx.scroll_into_view_in("briefing-detail-scroll", heading.clone());
    })
}

fn edge_label(role: EvidenceRole) -> &'static str {
    match role {
        EvidenceRole::Supports => "Supports",
        EvidenceRole::Contradicts => "Contradicts",
        EvidenceRole::Context => "Context",
        EvidenceRole::Copy => "Copy",
        EvidenceRole::Withdrawn => "Withdrawn",
        EvidenceRole::Historical => "Earlier version",
        EvidenceRole::Unknown => "Unknown",
    }
}

fn connector(
    key: UpdateKey,
    index: usize,
    item: &EvidenceItem,
    selected: bool,
    theme: ThemeTokens,
) -> El {
    let id = format!("{}-{index}", id(key));
    let key_name = format!("graph-edge-{id}");
    let label = format!(
        "{} relationship to {}",
        evidence::role_label(item.role),
        item.source
    );
    let line = col()
        .key(key_name.clone())
        .role("button")
        .label(label)
        .focusable(true)
        .tab_always(true)
        .press_on_return()
        .a11y_selected(selected)
        .w(EDGE_WIDTH)
        .h(44.0)
        .hover_fill(theme.hover)
        .focus_ring(2.0, 2.0, theme.focus)
        .child(
            el().absolute(0.0, PORT_Y - 1.0)
                .w_full()
                .h(3.0)
                .fill(theme.accent)
                .a11y_hidden(),
        )
        .child(
            text(edge_label(item.role))
                .absolute(3.0, 2.0)
                .font(typography::CAPTION)
                .color(theme.text)
                .a11y_hidden(),
        );
    select_control(
        detail_focus(line, key_name),
        key,
        GraphSelection::Relationship(item.citation.clone()),
        format!("graph-source-heading-{id}"),
    )
}

fn source_details(
    item: &EvidenceItem,
    key: UpdateKey,
    index: usize,
    edge: bool,
    theme: ThemeTokens,
) -> El {
    let opener = format!("graph-record-{}-{index}", id(key));
    let focus_key = opener.clone();
    let citation = item.citation.clone();
    let mut panel = surface(format!("graph-source-details-{}-{index}", id(key)), theme)
        .child(
            eyebrow(
                if edge {
                    "Recorded relationship"
                } else {
                    "Source details"
                },
                theme,
            )
            .key(format!("graph-source-heading-{}-{index}", id(key))),
        )
        .child(
            body(
                if edge {
                    format!("{} · {}", evidence::role_label(item.role), item.source)
                } else {
                    item.source.clone()
                },
                theme,
            )
            .key(format!("graph-source-label-{}-{index}", id(key))),
        )
        .child(muted(
            format!(
                "Version {} · Passage {}",
                item.citation.version, item.citation.passage
            ),
            theme,
        ))
        .child(eyebrow("Recorded excerpt or summary", theme))
        .child(body(&item.excerpt, theme))
        .child(muted(item.citation.url.as_str(), theme));
    panel = panel.child(
        button_surface(opener, "View evidence record", false, theme).on_press(
            move |state: &mut State, tx: &mut Tx| {
                state.briefing_show_evidence_from(citation.clone(), focus_key.clone());
                tx.scroll_to_instant("briefing-detail-scroll", 0.0, 0.0);
                tx.focus("briefing-evidence-title", true);
            },
        ),
    );
    panel
}

fn update_details(title: &str, update: &UpdateView, theme: ThemeTokens) -> El {
    surface("graph-update-details", theme)
        .child(eyebrow("Event update details", theme).key("graph-update-heading"))
        .child(body(title, theme))
        .child(muted(
            format!(
                "{} · Version {}",
                kind_label(update.kind),
                update.key.version
            ),
            theme,
        ))
        .child(body(&update.text, theme))
        .child(muted(&update.limitation, theme))
}

fn hub(
    title: &str,
    update: &UpdateView,
    selection: Option<&GraphSelection>,
    theme: ThemeTokens,
) -> El {
    let key = update.key;
    let node = select_control(
        control(
            format!("graph-update-{}", id(key)),
            format!("Event update · Version {}", key.version),
            selection == Some(&GraphSelection::Update),
            theme,
        ),
        key,
        GraphSelection::Update,
        "graph-update-heading".into(),
    );
    let mut content = col().grow(1.0).min_w(0.0).child(node);
    if selection == Some(&GraphSelection::Update) {
        content = content.child(update_details(title, update, theme));
    }
    row()
        .key(format!("graph-row-{}-hub", id(key)))
        .w_full()
        .child(rail(
            format!("{}-hub", id(key)),
            true,
            update.evidence.is_empty(),
            theme,
        ))
        .child(content)
}

fn source_row(
    item: &EvidenceItem,
    key: UpdateKey,
    index: usize,
    last: bool,
    selection: Option<&GraphSelection>,
    theme: ThemeTokens,
) -> El {
    let source = matches!(selection, Some(GraphSelection::Source(c)) if c == &item.citation);
    let edge = matches!(selection, Some(GraphSelection::Relationship(c)) if c == &item.citation);
    let node = select_control(
        control(
            format!("graph-source-{}-{index}", id(key)),
            format!("{} · {}", evidence::role_label(item.role), item.source),
            source,
            theme,
        ),
        key,
        GraphSelection::Source(item.citation.clone()),
        format!("graph-source-heading-{}-{index}", id(key)),
    );
    let mut content = col().grow(1.0).min_w(0.0).pb(8.0).child(node);
    if source || edge {
        content = content.child(source_details(item, key, index, edge, theme));
    }
    row()
        .key(format!("graph-row-{}-{index}", id(key)))
        .w_full()
        .child(rail(format!("{}-{index}", id(key)), false, last, theme))
        .child(connector(key, index, item, edge, theme))
        .child(content)
}

fn paging(key: UpdateKey, page: usize, count: usize, theme: ThemeTokens) -> El {
    let mut controls = col().gap(6.0).child(muted(
        format!(
            "Relationships {}–{} of {count}",
            page * PAGE_SIZE + 1,
            ((page + 1) * PAGE_SIZE).min(count)
        ),
        theme,
    ));
    let mut actions = row().gap(8.0);
    if page > 0 {
        actions = actions.child(button(
            "graph-previous",
            "Previous",
            false,
            theme,
            move |s| s.briefing.graph.set_page(key, page - 1),
        ));
    }
    if (page + 1) * PAGE_SIZE < count {
        actions = actions.child(button("graph-next", "Next", false, theme, move |s| {
            s.briefing.graph.set_page(key, page + 1)
        }));
    }
    controls = controls.child(actions);
    controls
}

pub(super) fn view(title: &str, update: &UpdateView, state: &State, theme: ThemeTokens) -> El {
    let key = update.key;
    let page = state.briefing.graph.page(key);
    let selection = state.briefing.graph.selection(key);
    let mut graph = col()
        .key("briefing-relationship-graph")
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(body(title, theme))
        .child(muted("Direct evidence for the selected update. Select a node or its connecting line for details.", theme));
    let mut tree =
        col()
            .key("graph-tree")
            .w_full()
            .child(hub(title, update, selection.as_ref(), theme));
    let start = page * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(update.evidence.len());
    for (index, item) in update.evidence.iter().enumerate().take(end).skip(start) {
        tree = tree.child(source_row(
            item,
            key,
            index,
            index + 1 == end,
            selection.as_ref(),
            theme,
        ));
    }
    graph = graph.child(tree);
    if update.evidence.is_empty() {
        graph = graph.child(muted(
            "No source relationship is recorded for this update.",
            theme,
        ));
    } else if update.evidence.len() > PAGE_SIZE {
        graph = graph.child(paging(key, page, update.evidence.len(), theme));
    }
    graph
}
