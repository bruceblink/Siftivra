use std::time::{Duration, Instant};

use rune::{QuitReason, QuitResponse, Tx, WakeKey};

use crate::crawler_worker::transfer_session_end_worker;

use super::{PersistenceState, State};

const ADMISSION_BUDGET: Duration = Duration::from_secs(2);
const QUIT_WAKE: WakeKey = WakeKey::new(0x5349_4654_5155_4954);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum PendingQuitState {
    #[default]
    Idle,
    CancelDeferredQuit,
    Saving {
        reason: QuitReason,
        quit_reissue_sent: bool,
    },
    DecisionRequired {
        reason: QuitReason,
    },
    AdmissionTimedOut {
        reason: QuitReason,
    },
    QuitAfterUnknown {
        reason: QuitReason,
    },
    ReissueAfterDiscard {
        reason: QuitReason,
    },
    QuitAuthorized {
        reason: QuitReason,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PendingQuitAction {
    Cancel,
    Reissue(QuitReason),
}

/// Window-owned requests lose their UI scope. Application-owned persistence
/// remains active until the application quit path stops and joins its workers.
pub(crate) fn on_window_close(state: &mut State, _tx: &mut Tx) {
    state.briefing.clear_preview();
    state.cancel_remote_refresh();
    state.cancel_crawler_refresh();
}

pub(crate) fn on_quit_request_with_reason(
    state: &mut State,
    reason: QuitReason,
    tx: &mut Tx,
) -> QuitResponse {
    let response = if reason == QuitReason::SessionEnd {
        let pending_count = state.undurable_reading_updates_count();
        let url_write_unconfirmed = state.reader_has_unconfirmed_write();
        let url_write_uncertain = state.reader_has_uncertain_write();
        if pending_count > 0
            || url_write_unconfirmed
            || url_write_uncertain
            || state.briefing.has_pending_save()
            || state.briefing.has_failed_save()
        {
            eprintln!(
                "application session ending with reading updates legacy_pending={pending_count} url_write_unconfirmed={url_write_unconfirmed} url_write_uncertain={url_write_uncertain}"
            );
        }
        state.pending_quit = PendingQuitState::Idle;
        QuitResponse::Quit
    } else if matches!(state.pending_quit, PendingQuitState::QuitAuthorized { reason: approved } if approved == reason)
    {
        state.pending_quit = PendingQuitState::Idle;
        QuitResponse::Quit
    } else if matches!(
        state.pending_quit,
        PendingQuitState::AdmissionTimedOut { .. } | PendingQuitState::DecisionRequired { .. }
    ) {
        QuitResponse::Defer
    } else if state.url_uncertainty_needs_decision()
        || !state.reading_unknown_operation_ids.is_empty()
        || state.briefing.has_failed_save()
    {
        state.pending_quit = PendingQuitState::DecisionRequired { reason };
        QuitResponse::Defer
    } else if state.undurable_reading_updates_count() == 0
        && !state.reader_has_unconfirmed_write()
        && !state.briefing.has_pending_save()
    {
        state.pending_quit = PendingQuitState::Idle;
        QuitResponse::Quit
    } else {
        state.pending_quit = if state.briefing.has_pending_save() {
            PendingQuitState::Saving {
                reason,
                quit_reissue_sent: false,
            }
        } else {
            match state.persistence_state {
                PersistenceState::Starting
                | PersistenceState::Ready
                | PersistenceState::OutboxOnly => PendingQuitState::Saving {
                    reason,
                    quit_reissue_sent: false,
                },
                PersistenceState::Unavailable if state.persistence_workers_quiesced() => {
                    PendingQuitState::DecisionRequired { reason }
                }
                PersistenceState::SessionOnly | PersistenceState::Unavailable => {
                    PendingQuitState::Saving {
                        reason,
                        quit_reissue_sent: false,
                    }
                }
            }
        };
        QuitResponse::Defer
    };

    if response == QuitResponse::Quit {
        state.pending_quit_deadline = None;
        if reason == QuitReason::SessionEnd {
            transfer_session_end_worker(state);
        } else {
            state.prepare_crawler_quit();
        }
    } else if matches!(state.pending_quit, PendingQuitState::Saving { .. }) {
        let deadline = *state
            .pending_quit_deadline
            .get_or_insert_with(|| Instant::now() + ADMISSION_BUDGET);
        tx.wake_after_key(
            QUIT_WAKE,
            deadline.saturating_duration_since(Instant::now()),
        );
    }
    response
}

impl State {
    /// A submitted retry retains its unknown command until the worker replies.
    fn url_uncertainty_needs_decision(&self) -> bool {
        self.reader_has_uncertain_write() && self.reader_retry_available()
    }

    pub(crate) fn reset_quit_admission_deadline(&mut self) {
        self.pending_quit_deadline = Some(Instant::now() + ADMISSION_BUDGET);
    }

    /// Keeps the admission deadline observable when the worker cannot wake the UI.
    pub(crate) fn schedule_quit_deadline(&self, tx: &mut Tx) {
        if matches!(
            self.pending_quit,
            PendingQuitState::Saving {
                quit_reissue_sent: false,
                ..
            }
        ) && let Some(deadline) = self.pending_quit_deadline
        {
            tx.wake_after_key(
                QUIT_WAKE,
                deadline.saturating_duration_since(Instant::now()),
            );
        } else {
            tx.cancel_wake(QUIT_WAKE);
        }
    }

    pub(crate) fn reading_actions_enabled(&self) -> bool {
        self.pending_quit == PendingQuitState::Idle
    }

    /// Returns the original quit reason once after reading writes finish.
    pub(crate) fn poll_pending_quit(&mut self) -> Option<PendingQuitAction> {
        match self.pending_quit {
            PendingQuitState::Idle
            | PendingQuitState::DecisionRequired { .. }
            | PendingQuitState::AdmissionTimedOut { .. }
            | PendingQuitState::QuitAuthorized { .. } => None,
            PendingQuitState::QuitAfterUnknown { reason } => {
                self.pending_quit = PendingQuitState::QuitAuthorized { reason };
                Some(PendingQuitAction::Reissue(reason))
            }
            PendingQuitState::CancelDeferredQuit => {
                self.pending_quit = PendingQuitState::Idle;
                self.pending_quit_deadline = None;
                Some(PendingQuitAction::Cancel)
            }
            PendingQuitState::ReissueAfterDiscard { reason } => {
                self.pending_quit = PendingQuitState::QuitAuthorized { reason };
                Some(PendingQuitAction::Reissue(reason))
            }
            PendingQuitState::Saving {
                reason: _,
                quit_reissue_sent: true,
            } => None,
            PendingQuitState::Saving {
                reason,
                quit_reissue_sent: false,
            } => {
                if self.url_uncertainty_needs_decision()
                    || !self.reading_unknown_operation_ids.is_empty()
                    || self.briefing.has_failed_save()
                {
                    self.pending_quit = PendingQuitState::DecisionRequired { reason };
                    return None;
                }
                if self.undurable_reading_updates_count() == 0
                    && !self.reader_has_unconfirmed_write()
                    && !self.briefing.has_pending_save()
                {
                    self.pending_quit = PendingQuitState::Saving {
                        reason,
                        quit_reissue_sent: true,
                    };
                    return Some(PendingQuitAction::Reissue(reason));
                }
                if self
                    .pending_quit_deadline
                    .is_some_and(|deadline| Instant::now() >= deadline)
                {
                    self.pending_quit = PendingQuitState::AdmissionTimedOut { reason };
                    return None;
                }
                if self.reader_has_unconfirmed_write() {
                    return None;
                }
                // A failed reading store cannot authorize a discard while a
                // separate briefing write still lacks its terminal result.
                if self.briefing.has_pending_save() {
                    return None;
                }
                match self.persistence_state {
                    PersistenceState::Unavailable if self.persistence_workers_quiesced() => {
                        self.pending_quit = PendingQuitState::DecisionRequired { reason };
                        None
                    }
                    PersistenceState::SessionOnly => {
                        self.pending_quit = PendingQuitState::DecisionRequired { reason };
                        None
                    }
                    PersistenceState::Unavailable
                    | PersistenceState::Ready
                    | PersistenceState::Starting
                    | PersistenceState::OutboxOnly => None,
                }
            }
        }
    }

    pub(crate) fn cancel_pending_quit(&mut self) -> bool {
        if self.pending_quit == PendingQuitState::Idle {
            return false;
        }
        self.pending_quit = PendingQuitState::CancelDeferredQuit;
        true
    }

    /// Discarding is allowed after the failed worker generation has stopped.
    pub(crate) fn discard_unsaved_reading_changes_and_quit(&mut self) -> bool {
        let PendingQuitState::DecisionRequired { reason } = self.pending_quit else {
            return false;
        };
        if self.briefing.has_pending_save() {
            return false;
        }
        let reading_can_discard = self.persistence_state == PersistenceState::Unavailable
            && self.persistence_workers_quiesced();
        let briefing_only = self.briefing.has_failed_save()
            && self.undurable_reading_updates_count() == 0
            && !self.reader_has_unconfirmed_write();
        if !reading_can_discard && !briefing_only {
            return false;
        }

        let discarded_count = self.undurable_reading_updates_count();
        self.reading_pending_updates
            .retain(|_, update| update.durably_queued);
        self.briefing.discard_unsaved();
        self.pending_quit = PendingQuitState::ReissueAfterDiscard { reason };
        eprintln!("user discarded unpersisted reading updates before quit count={discarded_count}");
        true
    }

    pub(crate) fn quit_with_unresolved_reading_state(&mut self) -> bool {
        let PendingQuitState::DecisionRequired { reason } = self.pending_quit else {
            return false;
        };
        if self.briefing.has_pending_save()
            || self.briefing.has_failed_save()
            || (self.reading_unknown_operation_ids.is_empty() && !self.reader_has_uncertain_write())
        {
            return false;
        }
        if !self.reading_unknown_operation_ids.is_empty() {
            self.reading_pending_updates
                .retain(|_, update| update.durably_queued);
            self.reading_unknown_operation_ids.clear();
            self.rollover_persistence_session();
        }
        self.pending_quit = PendingQuitState::QuitAfterUnknown { reason };
        true
    }

    /// Retry the original URL command while retaining the deferred quit.
    pub(crate) fn retry_uncertain_url_write_before_quit(&mut self) -> bool {
        let PendingQuitState::DecisionRequired { reason } = self.pending_quit else {
            return false;
        };
        if !self.reader_has_uncertain_write() {
            return false;
        }
        self.pending_quit = PendingQuitState::Idle;
        let submitted = self.retry_reader_identity();
        self.pending_quit = if submitted {
            self.reset_quit_admission_deadline();
            PendingQuitState::Saving {
                reason,
                quit_reissue_sent: false,
            }
        } else {
            PendingQuitState::DecisionRequired { reason }
        };
        submitted
    }

    /// The user explicitly accepts that unconfirmed writes may not survive.
    pub(crate) fn quit_after_admission_timeout(&mut self) -> bool {
        let PendingQuitState::AdmissionTimedOut { reason } = self.pending_quit else {
            return false;
        };
        self.reading_pending_updates
            .retain(|_, update| update.durably_queued);
        self.reading_unknown_operation_ids.clear();
        self.briefing.discard_unsaved();
        self.rollover_persistence_session();
        self.pending_quit = PendingQuitState::ReissueAfterDiscard { reason };
        true
    }

    fn undurable_reading_updates_count(&self) -> usize {
        self.reading_pending_updates
            .values()
            .filter(|update| !update.durably_queued)
            .count()
    }
}

#[cfg(test)]
#[path = "quit_briefing_tests.rs"]
mod briefing_tests;
