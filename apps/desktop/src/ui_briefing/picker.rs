use crate::design_system::ThemeTokens;
use crate::state::State;
use rune::{El, FileDialogOptions, Tx, row};

use super::widgets::{button, button_surface, muted, surface};

pub(super) fn controls(state: &State, theme: ThemeTokens) -> Option<El> {
    if !state.briefing.controls_open {
        return None;
    }
    let profile_disabled = state.briefing.profile_active() || state.briefing.profile_busy();
    let mut panel = surface("briefing-local-controls", theme)
        .child(muted("Open an authorized local snapshot or RSS/Atom file. Progress is session-only until you choose a local profile.", theme))
        .child(row().gap(8.0)
            .child(open_file(theme))
            .child(profile_button(false, profile_disabled, theme))
            .child(profile_button(true, profile_disabled, theme)));
    if profile_disabled {
        panel = panel.child(muted("A local profile is active or opening. Profile actions are unavailable until a fresh session.", theme));
    } else {
        panel = panel.child(muted(
            "Save creates a new profile. Open loads an existing profile in a fresh session.",
            theme,
        ));
    }
    if state.briefing.has_failed_save() {
        panel = panel
            .child(muted(
                "Progress could not be saved. Your current choices remain in this session.",
                theme,
            ))
            .child(
                row()
                    .gap(8.0)
                    .child(button(
                        "briefing-retry-save",
                        "Retry save",
                        false,
                        theme,
                        |s| s.retry_briefing_save(),
                    ))
                    .child(button(
                        "briefing-keep-session",
                        "Keep session only",
                        false,
                        theme,
                        |s| s.briefing_keep_session_only(),
                    )),
            );
    }
    Some(panel)
}

pub(super) fn open_file(theme: ThemeTokens) -> El {
    button_surface("briefing-open-file", "Open local file", false, theme).on_press(
        |_: &mut State, tx: &mut Tx| {
            let options = FileDialogOptions {
                title: "Open an authorized local snapshot or feed".to_owned(),
                filters: vec![(
                    "Local snapshots and feeds".to_owned(),
                    vec![
                        "json".to_owned(),
                        "rss".to_owned(),
                        "atom".to_owned(),
                        "xml".to_owned(),
                    ],
                )],
                add_to_recent: false,
                ..Default::default()
            };
            tx.open_file(options, |state: &mut State, result, _| match result {
                Ok(Some(path)) => state.request_briefing_import(path),
                Ok(None) => {
                    state.briefing.import_notice =
                        Some("Open file cancelled. The current briefing is unchanged.".to_owned())
                }
                Err(_) => {
                    state.briefing.import_notice = Some(
                        "The file dialog could not be opened. The current briefing is unchanged."
                            .to_owned(),
                    )
                }
            });
        },
    )
}

fn profile_button(open: bool, disabled: bool, theme: ThemeTokens) -> El {
    let (key, label) = if open {
        ("briefing-open-progress", "Open progress")
    } else {
        ("briefing-save-progress", "Save progress")
    };
    let button = button_surface(key, label, false, theme);
    if disabled {
        return button.disabled(true).focusable(false);
    }
    button.on_press(move |_: &mut State, tx: &mut Tx| {
        let options = FileDialogOptions {
            title: if open {
                "Open local progress"
            } else {
                "Create local progress"
            }
            .to_owned(),
            filters: vec![("Briefing progress JSON".to_owned(), vec!["json".to_owned()])],
            add_to_recent: false,
            ..Default::default()
        };
        let answer =
            move |state: &mut State, result: rune::FileDialogResult, _: &mut Tx| match result {
                Ok(Some(path)) => state.request_briefing_profile(path, !open),
                Ok(None) => {
                    state.briefing.profile_notice =
                        Some("Profile selection cancelled. Progress is unchanged.".to_owned())
                }
                Err(_) => {
                    state.briefing.profile_notice = Some(
                        "The profile dialog could not be opened. Progress is unchanged.".to_owned(),
                    )
                }
            };
        if open {
            tx.open_file(options, answer);
        } else {
            tx.save_file(options, answer);
        }
    })
}
