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
            "Reading writes were not confirmed before the quit deadline. They may already be saved or may be lost. Cancel quit or close with unconfirmed writes.".into()
        ),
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
            if !state.reading_unknown_operation_ids.is_empty() || state.reader_has_uncertain_write() =>
        {
            Some(format!(
                "A reading write has an unknown result and may already be saved. Retry the original operation, cancel quit, or quit without confirmation. {count} reading {noun} remain."
            ))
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
            Some(notice.child(admission_timeout_actions(theme)))
        }
        PendingQuitState::Saving { .. } => Some(notice.child(remote_action_button(
            "quit-cancel",
            "Cancel quit",
            "Cancel quit and keep saving pending reading changes",
            &icons::REFRESH_CW,
            false,
            theme,
            |state| {
                state.cancel_pending_quit();
            },
        ))),
        PendingQuitState::DecisionRequired { .. } => {
            let mut actions = col().w_full().gap(3.0);
            if !state.reading_unknown_operation_ids.is_empty() || state.reader_has_uncertain_write()
            {
                actions = actions
                    .child(remote_action_button(
                        "quit-retry-unknown-reading",
                        "Retry reading write",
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
                    ))
                    .child(remote_action_button(
                        "quit-cancel",
                        "Cancel quit",
                        "Cancel quit and keep pending reading changes",
                        &icons::REFRESH_CW,
                        false,
                        theme,
                        |state| {
                            state.cancel_pending_quit();
                        },
                    ))
                    .child(remote_action_button(
                        "quit-unresolved-reading",
                        "Quit with unresolved reading write",
                        "The operation may already be saved or may be lost",
                        &icons::REFRESH_CW,
                        false,
                        theme,
                        |state| {
                            state.quit_with_unresolved_reading_state();
                        },
                    ));
                return Some(notice.child(actions));
            }
            if state.persistence_path.is_some() {
                actions = actions.child(remote_action_button(
                    "quit-retry-storage",
                    "Retry local storage",
                    "Retry local storage before quitting",
                    &icons::REFRESH_CW,
                    true,
                    theme,
                    |state| {
                        state.retry_persistence();
                    },
                ));
            }
            actions = actions
                .child(remote_action_button(
                    "quit-cancel",
                    "Cancel quit",
                    "Cancel quit and keep pending reading changes",
                    &icons::REFRESH_CW,
                    false,
                    theme,
                    |state| {
                        state.cancel_pending_quit();
                    },
                ))
                .child(remote_action_button(
                    "quit-discard",
                    "Discard unsaved changes and quit",
                    "Discard unsaved reading changes and quit",
                    &icons::REFRESH_CW,
                    false,
                    theme,
                    |state| {
                        state.discard_unsaved_reading_changes_and_quit();
                    },
                ));
            Some(notice.child(actions))
        }
        PendingQuitState::QuitAfterUnknown { .. } => Some(notice),
        PendingQuitState::ReissueAfterDiscard { .. } => Some(notice),
        PendingQuitState::QuitAuthorized { .. } => Some(notice),
    }
}

fn admission_timeout_actions(theme: ThemeTokens) -> El {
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
            "Quit with unconfirmed writes",
            "Writes may already be saved or may be lost",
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
    use rune::{Cx, El, Env, Runtime, el};

    use super::pending_quit_notice;
    use crate::design_system::ThemeTokens;
    use crate::state::{PendingQuitState, PersistenceState, State};
    use siftivra_core::reading::ReadingStatus;

    fn view(state: &State, _: &mut Cx<State>) -> El {
        pending_quit_notice(state, ThemeTokens::for_mode(state.appearance)).unwrap_or_else(el)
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
        let mut runtime = Runtime::new(state, view, (320.0, 640.0), Env::new(true, 1.0));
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
}
