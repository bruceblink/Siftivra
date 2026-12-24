use siftivra_core::reading::ReadingStatus;

use crate::reading_persistence::ReadingPersistence;
use crate::reading_persistence_worker::{self, Event, SendError};
use crate::reading_persistence_worker_tests::{
    TempDatabase, notify, reading_scope, scope, wait_event,
};

#[test]
fn worker_stop_drains_writes_and_rejects_follow_up_commands() {
    let database = TempDatabase::new();
    let handle = reading_persistence_worker::spawn(
        database.path.clone(),
        reading_scope("desktop"),
        notify(),
        0,
    );
    assert!(matches!(wait_event(&handle), Event::Hydrated(_)));
    assert!(matches!(wait_event(&handle), Event::Ready));

    handle
        .try_set(
            reading_scope("desktop"),
            "queued-article".to_owned(),
            ReadingStatus::Read,
            20,
            7,
        )
        .expect("write should be queued before stop");
    assert_eq!(handle.try_stop(), Ok(()));
    assert_eq!(
        handle.try_set(
            reading_scope("desktop"),
            "after-stop".to_owned(),
            ReadingStatus::Saved,
            30,
            8,
        ),
        Err(SendError::WorkerStopped)
    );
    assert!(matches!(
        wait_event(&handle),
        Event::WriteQueued { mutation_id: 7, .. }
    ));
    assert!(matches!(
        wait_event(&handle),
        Event::WriteApplied { mutation_id: 7, .. }
    ));
    assert!(matches!(wait_event(&handle), Event::Stopped));
    assert_eq!(handle.try_stop(), Err(SendError::WorkerStopped));
    let reopened = ReadingPersistence::open(&database.path, scope()).unwrap();
    assert_eq!(
        reopened.status("queued-article").unwrap(),
        ReadingStatus::Read
    );
}
