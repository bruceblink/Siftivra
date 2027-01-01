use super::*;

fn window_chrome(theme: ThemeTokens) -> El {
    row()
        .key("window-chrome")
        .w_full()
        .h(36.0)
        .window_drag()
        .fill(theme.chrome)
}

pub(crate) fn view(state: &State, cx: &mut Cx<State>) -> El {
    let theme = ThemeTokens::for_mode(state.appearance);
    let window_width = cx.window_width();
    let geometry = crate::ui_geometry::geometry_with_panels(
        window_width,
        cx.window_height(),
        state.panel_widths,
    );
    let content = match state.utility_panel {
        Some(panel) => ui_settings::view(
            state,
            theme,
            panel,
            window_width - geometry.sidebar_width - 2.0 * MAIN_PADDING,
        ),
        None => {
            let visible_items = visible_items_for_view(state);
            workspace_layout(state, &visible_items, theme, geometry, window_width)
        }
    };
    let main = col()
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .px(MAIN_PADDING)
        .pl(if geometry.layout.compact_width {
            MAIN_PADDING
        } else {
            MAIN_PADDING - crate::ui_geometry::SPLITTER_HIT_WIDTH
        })
        .fill(theme.bg)
        .child(content);
    let main = if state.utility_panel.is_some() {
        main.instant_changes()
    } else {
        main
    };
    let mut body = row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(theme.bg)
        // Compact heights scroll the sidebar; compact widths stack the rail.
        .child(sidebar(
            state,
            theme,
            geometry.layout.compact_height,
            geometry.sidebar_width,
        ));
    if !geometry.layout.compact_width {
        body = body.child(splitter::handle(
            crate::ui_geometry::SplitPanel::Sidebar,
            state,
            theme,
            geometry,
            window_width,
        ));
    }
    let body = body.child(main);
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(window_chrome(theme))
        .child(body)
}
