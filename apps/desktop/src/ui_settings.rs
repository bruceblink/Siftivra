use super::ui_sidebar::remote_action_button;
use crate::crawler_catalog::status_label;
use crate::design_system::ThemeTokens;
use crate::feed::{DEFAULT_REMOTE_BASE_URL, FeedStatus};
use crate::state::{State, UtilityPanel};
use crate::ui_kit::{ControlSemantics, button, icons, text_field};
use rune::tok::TextStyle;
use rune::{El, ScrollSpec, Tx, col, row, text};

const SETTINGS_LABEL_STYLE: TextStyle = TextStyle::new(12.0, 600.0);
const SETTINGS_BODY_STYLE: TextStyle = TextStyle::new(14.0, 500.0);
const SETTINGS_SMALL_STYLE: TextStyle = TextStyle::new(13.0, 400.0);

fn remote_context(state: &State, theme: ThemeTokens) -> El {
    let catalog_status = status_label(state.crawler_catalog);
    let body = if !state.crawler_catalog.is_empty()
        && state
            .crawler_catalog
            .iter()
            .all(|source| source.status == "Approved" && source.scope == "synthetic-test-fixture")
    {
        catalog_status.clone()
    } else {
        "Remote access is explicit opt-in.".to_owned()
    };
    col()
        .key("remote-status")
        .role("status")
        .label(format!(
            "LatestNews remote access explicit opt-in · {catalog_status}"
        ))
        .w_full()
        .gap(3.0)
        .child(
            text("LatestNews")
                .font(SETTINGS_BODY_STYLE)
                .color(theme.text),
        )
        .child(
            text(body)
                .font(SETTINGS_SMALL_STYLE)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        )
}

// These controls need a visible boundary against the card and input surface.
fn remote_opt_in_controls(state: &State, theme: ThemeTokens, panel_width: f32) -> El {
    let remote_base_style = if panel_width < 215.0 {
        SETTINGS_SMALL_STYLE
    } else {
        SETTINGS_BODY_STYLE
    };
    let remote_base_input = text_field(
        &state.remote_base_url,
        remote_base_style,
        "remote-base-url",
        "Remote base URL (explicit opt-in)",
        DEFAULT_REMOTE_BASE_URL,
        theme,
    )
    .w_full()
    .h(34.0)
    .px(8.0)
    .py(5.0)
    .radius(theme.radius.control)
    .border(1.0, theme.necessary_control_border)
    .fill(theme.bg)
    .focus_visible_within_ring(1.0, 0.0, theme.focus)
    .color(theme.text)
    .on_edit(|state: &mut State| &mut state.remote_base_url)
    .on_input_change(|state: &mut State, _| state.clear_remote_batch_failure());
    col()
        .key("remote-opt-in-controls")
        .role("group")
        .label("LatestNews service controls")
        .w_full()
        .gap(5.0)
        .child(
            text("Service URL")
                .font(SETTINGS_LABEL_STYLE)
                .color(theme.text_secondary),
        )
        .child(remote_base_input)
        .child(
            remote_action_button(
                "remote-discover",
                "Discover sources",
                "Discover remote sources (explicit opt-in)",
                &icons::COMPASS,
                panel_width >= 176.0,
                theme,
                |state| state.begin_source_discovery(),
            )
            .press_on_return()
            .tab_always(true),
        )
        .child(
            remote_action_button(
                "remote-refresh",
                "Connect service",
                "Connect to real service (explicit opt-in)",
                &icons::REFRESH_CW,
                panel_width >= 176.0,
                theme,
                |state| state.begin_remote_refresh(),
            )
            .press_on_return()
            .tab_always(true),
        )
}

fn remote_section(state: &State, theme: ThemeTokens, panel_width: f32) -> El {
    col()
        .key("remote-section")
        .w_full()
        .padding(10.0)
        .gap(8.0)
        .radius(theme.radius.surface)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(remote_context(state, theme))
        .child(remote_opt_in_controls(state, theme, panel_width))
}

fn header(panel: UtilityPanel, theme: ThemeTokens) -> El {
    let (title, back_key) = match panel {
        UtilityPanel::Settings => ("Settings", "settings-back"),
        UtilityPanel::Account => ("Account", "account-back"),
    };
    row()
        .w_full()
        .h(46.0)
        .gap(12.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.separator)
        .child(
            button(back_key, "Back", theme, ControlSemantics::interactive())
                .label("Back to workspace")
                .w(70.0)
                .h(32.0)
                .press_on_return()
                .tab_always(true)
                .on_press(move |state: &mut State, tx: &mut Tx| {
                    state.close_utility_panel();
                    tx.focus(
                        match panel {
                            UtilityPanel::Settings => "settings-open",
                            UtilityPanel::Account => "account-open",
                        },
                        true,
                    );
                }),
        )
        .child(
            text(title)
                .font(TextStyle::new(27.0, 600.0))
                .color(theme.text),
        )
}

fn section_title(title: &str, theme: ThemeTokens) -> El {
    text(title)
        .font(TextStyle::new(18.0, 600.0))
        .color(theme.text)
}

fn appearance_section(state: &State, theme: ThemeTokens) -> El {
    let label = state.appearance.toggle_label();
    col()
        .w_full()
        .gap(8.0)
        .child(section_title("Appearance", theme))
        .child(
            remote_action_button(
                "settings-appearance",
                label,
                label,
                if theme.dark {
                    &icons::SUN
                } else {
                    &icons::MOON
                },
                true,
                theme,
                |state| state.toggle_appearance(),
            )
            .press_on_return()
            .tab_always(true),
        )
}

fn service_section(state: &State, theme: ThemeTokens) -> El {
    let mut section = col()
        .w_full()
        .gap(8.0)
        .child(section_title("Service", theme))
        .child(remote_section(state, theme, 480.0));
    if matches!(
        state.status,
        FeedStatus::RemoteLoading
            | FeedStatus::RemoteRefreshed
            | FeedStatus::RemoteNoSources
            | FeedStatus::RemoteError(_)
            | FeedStatus::RemoteBatchError { .. }
            | FeedStatus::RemoteDegraded(_)
            | FeedStatus::RemoteSourcesLoading
            | FeedStatus::RemoteSourcesRefreshed
            | FeedStatus::RemoteSourcesError(_)
            | FeedStatus::RemoteSourcesPendingConnection
    ) {
        section = section.child(
            text(state.status.label())
                .key("settings-service-feedback")
                .role("status")
                .color(theme.text_secondary)
                .wrap_anywhere(),
        );
    }
    section
}

fn account_feature(key: &str, title: &str, description: &str, theme: ThemeTokens) -> El {
    col()
        .key(key)
        .role("group")
        .label(title)
        .w_full()
        .gap(3.0)
        .py(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.separator)
        .child(
            text(format!("{title} · Unavailable"))
                .font(SETTINGS_BODY_STYLE)
                .color(theme.text),
        )
        .child(
            text(description)
                .font(SETTINGS_SMALL_STYLE)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        )
}

fn account_content(theme: ThemeTokens) -> El {
    let disabled = ControlSemantics {
        disabled: true,
        ..ControlSemantics::interactive()
    };
    col()
        .w_full()
        .gap(12.0)
        .child(section_title("Local profile", theme))
        .child(
            text("Signed out · Account service is not configured.")
                .color(theme.text_secondary)
                .wrap_anywhere(),
        )
        .child(
            button("account-sign-in", "Sign in", theme, disabled)
                .h(36.0)
                .w(110.0)
                .fill(theme.surface)
                .border(1.0, theme.separator),
        )
        .child(account_feature(
            "account-sync",
            "Sync",
            "Sync reading state across devices.",
            theme,
        ))
        .child(account_feature(
            "account-billing",
            "Billing",
            "Manage a subscription.",
            theme,
        ))
}

pub(super) fn view(state: &State, theme: ThemeTokens, panel: UtilityPanel) -> El {
    let key = match panel {
        UtilityPanel::Settings => "settings-panel",
        UtilityPanel::Account => "account-panel",
    };
    let content = match panel {
        UtilityPanel::Settings => col()
            .w_full()
            .gap(24.0)
            .child(appearance_section(state, theme))
            .child(service_section(state, theme)),
        UtilityPanel::Account => account_content(theme),
    };
    col()
        .key(key)
        .role("group")
        .label(match panel {
            UtilityPanel::Settings => "Settings",
            UtilityPanel::Account => "Account",
        })
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(16.0)
        .child(header(panel, theme))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(4.0)
                .scroll(ScrollSpec::default())
                .child(col().w(480.0).shrink().min_w(0.0).child(content)),
        )
}

#[cfg(test)]
#[path = "ui_settings_tests.rs"]
mod tests;
