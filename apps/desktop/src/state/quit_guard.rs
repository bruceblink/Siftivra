use rune::{QuitReason, QuitResponse, Tx};

use crate::crawler_worker::transfer_session_end_worker;

use super::{PersistenceState, State};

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
    ReissueAfterDiscard {
        reason: QuitReason,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PendingQuitAction {
    Cancel,
    Reissue(QuitReason),
}

pub(crate) fn on_quit_request_with_reason(
    state: &mut State,
    reason: QuitReason,
    _tx: &mut Tx,
) -> QuitResponse {
    let response = if reason == QuitReason::SessionEnd {
        let pending_count = state.reading_pending_updates.len();
        if pending_count > 0 {
            eprintln!(
                "application session ending with unpersisted reading updates count={pending_count}"
            );
        }
        state.pending_quit = PendingQuitState::Idle;
        QuitResponse::Quit
    } else if state.reading_pending_updates.is_empty() {
        state.pending_quit = PendingQuitState::Idle;
        QuitResponse::Quit
    } else {
        state.pending_quit = match state.persistence_state {
            PersistenceState::Starting | PersistenceState::Ready => PendingQuitState::Saving {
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
        };
        QuitResponse::Defer
    };

    if response == QuitResponse::Quit {
        if reason == QuitReason::SessionEnd {
            transfer_session_end_worker(state);
        } else {
            state.prepare_crawler_quit();
        }
    }
    response
}

impl State {
    pub(crate) fn reading_actions_enabled(&self) -> bool {
        self.pending_quit == PendingQuitState::Idle
    }

    /// Returns the original quit reason once after reading writes finish.
    pub(crate) fn poll_pending_quit(&mut self) -> Option<PendingQuitAction> {
        match self.pending_quit {
            PendingQuitState::Idle | PendingQuitState::DecisionRequired { .. } => None,
            PendingQuitState::CancelDeferredQuit => {
                self.pending_quit = PendingQuitState::Idle;
                Some(PendingQuitAction::Cancel)
            }
            PendingQuitState::ReissueAfterDiscard { reason } => {
                self.pending_quit = PendingQuitState::Saving {
                    reason,
                    quit_reissue_sent: true,
                };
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
                if self.reading_pending_updates.is_empty() {
                    self.pending_quit = PendingQuitState::Saving {
                        reason,
                        quit_reissue_sent: true,
                    };
                    return Some(PendingQuitAction::Reissue(reason));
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
                    | PersistenceState::Starting => None,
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
        if self.persistence_state != PersistenceState::Unavailable
            || !self.persistence_workers_quiesced()
        {
            return false;
        }

        let discarded_count = self.reading_pending_updates.len();
        self.reading_pending_updates.clear();
        self.pending_quit = PendingQuitState::ReissueAfterDiscard { reason };
        eprintln!("user discarded unpersisted reading updates before quit count={discarded_count}");
        true
    }
}
