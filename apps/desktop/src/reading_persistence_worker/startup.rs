//! Opens the paired profile and publishes recovery before accepting commands.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::SyncSender;

use siftivra_core::reading::ReadingScope;

use crate::reading_persistence::{ReadingPersistence, ReadingWriteState, outbox_pending_item};

use super::{
    Event, Notify, UnknownOperation, format_storage_error, send_event, send_terminal_event,
};

pub(super) fn initialize(
    path: &Path,
    scope: &ReadingScope,
    sender: &SyncSender<Event>,
    notify: &Notify,
    terminated: &AtomicBool,
) -> Option<(ReadingPersistence, Vec<UnknownOperation>)> {
    let result = (|| {
        let mut persistence = ReadingPersistence::open_for_profile(path, scope)?;
        let replay = persistence.replay_pending_operations()?;
        let hydration = persistence.hydrate_with_pending(scope)?;
        Ok((persistence, replay, hydration))
    })();
    let (persistence, replay, hydration) = match result {
        Ok(result) => result,
        Err(error) => {
            send_terminal_event(
                sender,
                notify,
                terminated,
                Event::Error(format_storage_error(error)),
            );
            return None;
        }
    };
    let pair_verified = hydration.pair_verified;
    let pending = hydration.pending;
    if !send_event(sender, notify, Event::Hydrated(hydration.records))
        || ((!pending.is_empty() || !pair_verified)
            && !send_event(
                sender,
                notify,
                Event::HydrationPending {
                    pending,
                    pair_verified,
                },
            ))
    {
        terminated.store(true, Ordering::Release);
        return None;
    }
    let ready = if persistence.main_store_ready() {
        Event::Ready
    } else {
        Event::OutboxOnly {
            error: persistence.main_store_error().map(str::to_owned),
        }
    };
    if !send_event(sender, notify, ready) {
        terminated.store(true, Ordering::Release);
        return None;
    }
    let mut unknown = Vec::new();
    for (operation, result) in replay {
        let pending = outbox_pending_item(&operation);
        let event = match result.state {
            ReadingWriteState::Applied => Event::PendingApplied { pending },
            ReadingWriteState::Pending => continue,
            ReadingWriteState::Unknown(error) => {
                unknown.push(UnknownOperation {
                    mutation_id: 0,
                    operation,
                    admission_unknown: false,
                });
                Event::RecoveryUnknown { pending, error }
            }
        };
        if !send_event(sender, notify, event) {
            terminated.store(true, Ordering::Release);
            return None;
        }
    }
    Some((persistence, unknown))
}
