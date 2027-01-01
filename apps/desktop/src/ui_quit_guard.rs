use rune::{El, col, text};

use crate::design_system::ThemeTokens;
use crate::state::{PendingQuitState, State};
use crate::ui_kit::icons;

use super::{SIDEBAR_SMALL_STYLE, remote_action_button};

fn message(state: &State) -> Option<String> {
    let count =
        state.reading_pending_updates.len() + usize::from(state.reader_has_unconfirmed_write());
    let noun = if count == 1 { "change" } else { "changes" };
    let not_saved = if count == 1 {
        "is not saved"
    } else {
        "are not saved"
    };
    match state.pending_quit {
        PendingQuitState::Idle => None,
        PendingQuitState::CancelDeferredQuit => Some("Canceling the pending quit request.".into()),
        PendingQuitState::AdmissionTimedOut { .. } => Some(
            if state.briefing.has_pending_save() || state.briefing.has_failed_save() {
                "The quit deadline passed. Reading changes and briefing progress may already be saved or may be lost. Cancel quit to continue, or quit with unconfirmed changes.".into()
            } else {
                "Reading writes were not confirmed before the quit deadline. They may already be saved or may be lost. Cancel quit or close with unconfirmed writes.".into()
            },
        ),
        PendingQuitState::Saving {
            quit_reissue_sent: false,
            ..
        } if state.briefing.has_pending_save() => Some(if count > 0 {
            format!("Saving {count} reading {noun} and local briefing progress before quitting.")
        } else {
            "Saving local briefing progress before quitting.".into()
        }),
        PendingQuitState::Saving {
            quit_reissue_sent: false,
            ..
        } => Some(format!("Saving {count} reading {noun} before quitting.")),
        PendingQuitState::Saving {
            quit_reissue_sent: true,
            ..
        }
        | PendingQuitState::ReissueAfterDiscard { .. }
        | PendingQuitState::QuitAuthorized { .. } => {
            Some("Closing after the quit decision.".into())
        }
        PendingQuitState::DecisionRequired { .. }
            if !state.reading_unknown_operation_ids.is_empty()
                || state.reader_has_uncertain_write() =>
        {
            if state.briefing.has_failed_save() {
                Some("A reading write has an unknown result. Local briefing progress could not be saved. Retry either operation or cancel quit.".into())
            } else if state.briefing.has_pending_save() {
                Some("A reading write has an unknown result. Local briefing progress is still saving. Retry the reading operation or cancel quit.".into())
            } else {
                Some(format!(
                    "A reading write has an unknown result and may already be saved. Retry the original operation, cancel quit, or quit without confirmation. {count} reading {noun} remain."
                ))
            }
        }
        PendingQuitState::DecisionRequired { .. } if state.briefing.has_pending_save() => {
            Some(if count > 0 {
                format!(
                    "{count} reading {noun} may be unsaved. Local briefing progress is still saving. Wait or cancel quit."
                )
            } else {
                "Local briefing progress is still saving. Wait or cancel quit.".into()
            })
        }
        PendingQuitState::DecisionRequired { .. } if state.briefing.has_failed_save() => {
            Some(if count > 0 {
                format!(
                    "{count} reading {noun} may be unsaved. Local briefing progress could not be saved. Retry or cancel quit."
                )
            } else {
                "Local briefing progress could not be saved. Retry, cancel quit, or quit with unsaved changes.".into()
            })
        }
        PendingQuitState::DecisionRequired { .. } => Some(format!(
            "Storage is unavailable. {count} reading {noun} {not_saved}."
        )),
        PendingQuitState::QuitAfterUnknown { .. } => {
            Some("Closing after stopping the unresolved reading worker.".into())
        }
    }
}

pub(super) fn pending_quit_notice(state: &State, theme: ThemeTokens) -> Option<El> {
    let label = message(state)?;
    let notice = col()
        .key("pending-quit")
        .role("status")
        .label(label.clone())
        .w_full()
        .padding(8.0)
        .gap(5.0)
        .radius(theme.radius.surface)
        .border(1.0, theme.card_border)
        .fill(theme.surface)
        .child(
            text(label)
                .font(SIDEBAR_SMALL_STYLE)
                .color(theme.text)
                .wrap_anywhere(),
        );

    match state.pending_quit {
        PendingQuitState::Idle => None,
        PendingQuitState::CancelDeferredQuit => Some(notice),
        PendingQuitState::AdmissionTimedOut { .. } => {
            Some(notice.child(admission_timeout_actions(state, theme)))
        }
        PendingQuitState::Saving { .. } => Some(notice.child(remote_action_button(
            "quit-cancel",
            "Cancel quit",
            if state.briefing.has_pending_save() {
                "Cancel quit and keep saving local changes"
            } else {
                "Cancel quit and keep saving pending reading changes"
            },
            &icons::REFRESH_CW,
            false,
            theme,
            |state| {
                state.cancel_pending_quit();
            },
        ))),
        PendingQuitState::DecisionRequired { .. } => {
            Some(notice.child(decision_actions(state, theme)))
        }
        PendingQuitState::QuitAfterUnknown { .. } => Some(notice),
        PendingQuitState::ReissueAfterDiscard { .. } => Some(notice),
        PendingQuitState::QuitAuthorized { .. } => Some(notice),
    }
}

fn decision_actions(state: &State, theme: ThemeTokens) -> El {
    let mut actions = col().w_full().gap(3.0);
    if !state.reading_unknown_operation_ids.is_empty() || state.reader_has_uncertain_write() {
        return uncertain_reading_actions(state, theme);
    }
    if state.briefing.has_failed_save() {
        actions = actions.child(retry_briefing_button(theme));
    }
    if state.persistence_path.is_some() {
        actions = actions.child(remote_action_button(
            "quit-retry-storage",
            "Retry storage",
            "Retry local storage before quitting",
            &icons::REFRESH_CW,
            true,
            theme,
            |state| {
                state.retry_persistence();
            },
        ));
    }
    actions
        .child(remote_action_button(
            "quit-cancel",
            "Cancel quit",
            if state.briefing.has_pending_save() || state.briefing.has_failed_save() {
                "Cancel quit and keep pending local changes"
            } else {
                "Cancel quit and keep pending reading changes"
            },
            &icons::REFRESH_CW,
            false,
            theme,
            |state| {
                state.cancel_pending_quit();
            },
        ))
        .children((!state.briefing.has_pending_save()).then(|| {
            remote_action_button(
                "quit-discard",
                "Discard and quit",
                if state.briefing.has_failed_save() {
                    "Discard unsaved local changes and quit"
                } else {
                    "Discard unsaved reading changes and quit"
                },
                &icons::REFRESH_CW,
                false,
                theme,
                |state| {
                    state.discard_unsaved_reading_changes_and_quit();
                },
            )
        }))
}

fn retry_briefing_button(theme: ThemeTokens) -> El {
    remote_action_button(
        "quit-retry-briefing",
        "Retry briefing",
        "Retry saving local briefing progress before quitting",
        &icons::REFRESH_CW,
        true,
        theme,
        |state| state.retry_briefing_save(),
    )
}

fn uncertain_reading_actions(state: &State, theme: ThemeTokens) -> El {
    let mut actions = col().w_full().gap(3.0).child(remote_action_button(
        "quit-retry-unknown-reading",
        "Retry reading",
        "Retry the original reading operation ID",
        &icons::REFRESH_CW,
        true,
        theme,
        |state| {
            if state.reader_has_uncertain_write() {
                state.retry_uncertain_url_write_before_quit();
            } else {
                state.retry_unknown_reading_writes();
            }
        },
    ));
    if state.briefing.has_failed_save() {
        actions = actions.child(retry_briefing_button(theme));
    }
    actions = actions.child(remote_action_button(
        "quit-cancel",
        "Cancel quit",
        if state.briefing.has_pending_save() || state.briefing.has_failed_save() {
            "Cancel quit and keep pending local changes"
        } else {
            "Cancel quit and keep pending reading changes"
        },
        &icons::REFRESH_CW,
        false,
        theme,
        |state| {
            state.cancel_pending_quit();
        },
    ));
    if !state.briefing.has_pending_save() && !state.briefing.has_failed_save() {
        actions = actions.child(remote_action_button(
            "quit-unresolved-reading",
            "Quit anyway",
            "The operation may already be saved or may be lost",
            &icons::REFRESH_CW,
            false,
            theme,
            |state| {
                state.quit_with_unresolved_reading_state();
            },
        ));
    }
    actions
}

fn admission_timeout_actions(state: &State, theme: ThemeTokens) -> El {
    col()
        .w_full()
        .gap(3.0)
        .child(remote_action_button(
            "quit-cancel",
            "Cancel quit",
            "Cancel quit and continue saving",
            &icons::REFRESH_CW,
            false,
            theme,
            |state| {
                state.cancel_pending_quit();
            },
        ))
        .child(remote_action_button(
            "quit-unconfirmed-reading",
            "Quit anyway",
            if state.briefing.has_pending_save() || state.briefing.has_failed_save() {
                "Quit with unconfirmed reading changes and briefing progress"
            } else {
                "Writes may already be saved or may be lost"
            },
            &icons::REFRESH_CW,
            false,
            theme,
            |state| {
                state.quit_after_admission_timeout();
            },
        ))
}

#[cfg(test)]
mod tests {
    use rune::{Cx, El, Env, Runtime, col, el};

    use super::pending_quit_notice;
    use crate::design_system::ThemeTokens;
    use crate::state::{PendingQuitState, PersistenceState, State};
    use siftivra_core::reading::ReadingStatus;

    fn view(state: &State, _: &mut Cx<State>) -> El {
        pending_quit_notice(state, ThemeTokens::for_mode(state.appearance)).unwrap_or_else(el)
    }

    fn narrow_view(state: &State, cx: &mut Cx<State>) -> El {
        col().w_full().px(8.0).child(view(state, cx))
    }

    fn assert_button_text_fits(runtime: &Runtime<State>, label: &'static str, action: bool) {
        use crate::design_system::typography;
        use rune::{row, text, tok::TextStyle};
        fn probe(value: &(&'static str, TextStyle), _: &mut Cx<(&'static str, TextStyle)>) -> El {
            row().child(text(value.0).key("probe").font(value.1))
        }
        let style = if action {
            typography::ACTION
        } else {
            typography::META
        };
        let mut natural = Runtime::new((label, style), probe, (500.0, 100.0), Env::new(true, 1.0));
        natural.frame(0.0);
        let width = natural
            .elements()
            .iter()
            .find(|e| e.key.as_deref() == Some("probe"))
            .unwrap()
            .rect[2];
        let element = runtime
            .elements()
            .into_iter()
            .find(|e| e.text.as_deref() == Some(label))
            .unwrap();
        assert!(
            element.rect[2] + 1.0 >= width,
            "{label}: {:?} < {width}",
            element.rect
        );
        assert!(element.rect[0] >= 0.0 && element.rect[0] + element.rect[2] <= 173.0);
    }

    #[test]
    fn unavailable_quit_notice_exposes_retry_cancel_and_discard_actions() {
        let mut state = State {
            persistence_path: Some("pending-reading.sqlite".into()),
            persistence_state: PersistenceState::Unavailable,
            ..State::default()
        };
        assert!(state.set_reading_status("pending-article", ReadingStatus::Saved));
        state.pending_quit = PendingQuitState::DecisionRequired {
            reason: rune::QuitReason::User,
        };
        let mut runtime = Runtime::new(state, narrow_view, (172.0, 640.0), Env::new(true, 1.0));
        runtime.frame(0.0);

        let elements = runtime.elements();
        assert!(elements.iter().any(|element| {
            element.key.as_deref() == Some("pending-quit")
                && element.role == "status"
                && element
                    .label
                    .as_deref()
                    .is_some_and(|label| label.contains("not saved"))
        }));
        for (key, label) in [
            ("quit-retry-storage", "Retry local storage before quitting"),
            (
                "quit-cancel",
                "Cancel quit and keep pending reading changes",
            ),
            ("quit-discard", "Discard unsaved reading changes and quit"),
        ] {
            assert!(elements.iter().any(|element| {
                element.key.as_deref() == Some(key)
                    && element.role == "button"
                    && element.focusable
                    && element.label.as_deref() == Some(label)
            }));
        }
    }

    #[test]
    fn uncertain_reading_and_briefing_save_show_only_available_decisions() {
        use std::sync::{Arc, mpsc};
        use std::time::{Duration, Instant};

        let mut state = State::default();
        state
            .reading_unknown_operation_ids
            .insert("synthetic-write".into());
        state.pending_quit = PendingQuitState::DecisionRequired {
            reason: rune::QuitReason::User,
        };
        let (tx, rx) = mpsc::channel();
        state.briefing.setup_worker(Arc::new(move || {
            let _ = tx.send(());
        }));
        let path = std::env::temp_dir()
            .join(format!("siftivra-quit-missing-{}", std::process::id()))
            .join("progress.json");
        assert!(!path.parent().unwrap().exists());
        state.briefing.request_profile(path, true);
        assert!(state.briefing.has_pending_save());
        let mut runtime = Runtime::new(state, narrow_view, (172.0, 640.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        let has = |runtime: &Runtime<State>, key: &str| {
            runtime
                .elements()
                .iter()
                .any(|e| e.key.as_deref() == Some(key) && !e.exiting)
        };
        let notice = |runtime: &Runtime<State>| {
            runtime
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("pending-quit"))
                .unwrap()
                .label
                .unwrap()
        };
        assert!(notice(&runtime).contains("still saving"));
        assert!(has(&runtime, "quit-retry-unknown-reading") && has(&runtime, "quit-cancel"));
        assert!(!has(&runtime, "quit-unresolved-reading"));
        assert!(!has(&runtime, "quit-retry-briefing"));

        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        runtime.update(|state, _| {
            state.briefing.poll_worker();
        });
        assert!(runtime.state.briefing.has_failed_save());
        runtime.frame(0.0);
        assert!(
            notice(&runtime).contains("could not be saved"),
            "{}",
            notice(&runtime)
        );
        assert!(
            has(&runtime, "quit-retry-unknown-reading") && has(&runtime, "quit-retry-briefing")
        );
        assert!(has(&runtime, "quit-cancel"));
        assert!(!has(&runtime, "quit-unresolved-reading"));
        assert_button_text_fits(&runtime, "Retry reading", true);
        assert_button_text_fits(&runtime, "Retry briefing", true);
        assert_button_text_fits(&runtime, "Cancel quit", false);
        runtime.click("quit-cancel");
        assert_eq!(
            runtime.state.pending_quit,
            PendingQuitState::CancelDeferredQuit
        );
        let watch = runtime
            .state
            .briefing
            .worker
            .take()
            .unwrap()
            .shutdown_watch();
        assert!(crate::persistence_lifecycle::wait_for_joins(
            &[watch],
            Instant::now() + Duration::from_secs(3)
        ));
    }

    #[test]
    fn pending_briefing_hides_discard_and_timeout_explains_both_writes() {
        use std::sync::Arc;
        use std::time::{Duration, Instant};

        let mut state = State {
            persistence_path: Some("pending-reading.sqlite".into()),
            persistence_state: PersistenceState::Unavailable,
            ..State::default()
        };
        assert!(state.set_reading_status("pending-article", ReadingStatus::Saved));
        state.pending_quit = PendingQuitState::DecisionRequired {
            reason: rune::QuitReason::User,
        };
        state.briefing.setup_worker(Arc::new(|| {}));
        let path = std::env::temp_dir()
            .join(format!(
                "siftivra-quit-timeout-missing-{}",
                std::process::id()
            ))
            .join("progress.json");
        assert!(!path.parent().unwrap().exists());
        state.briefing.request_profile(path, true);
        assert!(state.briefing.has_pending_save());
        let mut runtime = Runtime::new(state, narrow_view, (172.0, 640.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        let label = |runtime: &Runtime<State>| {
            runtime
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("pending-quit"))
                .unwrap()
                .label
                .unwrap()
        };
        let has = |runtime: &Runtime<State>, key: &str| {
            runtime
                .elements()
                .iter()
                .any(|e| e.key.as_deref() == Some(key) && !e.exiting)
        };
        assert!(label(&runtime).contains("reading") && label(&runtime).contains("briefing"));
        assert!(!has(&runtime, "quit-discard"));
        assert!(has(&runtime, "quit-cancel"));
        runtime.update(|state, _| {
            state.pending_quit = PendingQuitState::AdmissionTimedOut {
                reason: rune::QuitReason::User,
            }
        });
        runtime.frame(0.0);
        let timeout = label(&runtime);
        assert!(timeout.contains("Reading changes") && timeout.contains("briefing progress"));
        assert!(timeout.contains("may be lost"));
        assert!(has(&runtime, "quit-unconfirmed-reading"));
        assert_button_text_fits(&runtime, "Quit anyway", false);
        runtime.click("quit-cancel");
        let watch = runtime
            .state
            .briefing
            .worker
            .take()
            .unwrap()
            .shutdown_watch();
        assert!(crate::persistence_lifecycle::wait_for_joins(
            &[watch],
            Instant::now() + Duration::from_secs(3)
        ));
    }
}
