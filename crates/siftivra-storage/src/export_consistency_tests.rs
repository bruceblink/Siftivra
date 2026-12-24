use super::{TempDatabase, history_scope, scope};
use crate::{ReadingStatus, Storage, StorageError};
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use std::sync::mpsc;

fn populate(storage: &mut Storage, generation: i64) {
    let feed = scope("feed");
    let history = history_scope("history");
    let payload = format!("generation-{generation}");
    storage
        .put_cache_snapshot(&feed, generation, payload.as_bytes(), true)
        .unwrap();
    let status = if generation == 1 {
        ReadingStatus::Saved
    } else {
        ReadingStatus::Read
    };
    storage
        .set_reading_state(&feed, "article", status, generation)
        .unwrap();
    storage
        .put_history_search_snapshot(&history, generation, payload.as_bytes(), true)
        .unwrap();
}

#[test]
fn export_reads_one_generation_when_another_connection_imports_between_tables() {
    let database = TempDatabase::new();
    let mut reader = Storage::open(&database.path).unwrap();
    populate(&mut reader, 1);
    let original = reader.export_snapshot().unwrap();

    let mut replacement = Storage::open_in_memory().unwrap();
    populate(&mut replacement, 2);
    let replacement = replacement.export_snapshot().unwrap();
    let mut writer = Storage::open(&database.path).unwrap();
    let (result_tx, result_rx) = mpsc::channel();
    let mut replacement_to_import = Some(replacement.clone());

    // Preparation of the second SELECT gives the other connection a precise
    // point to commit, after the cache rows have been read.
    reader
        .connection
        .authorizer(Some(move |context: AuthContext<'_>| {
            if matches!(
                context.action,
                AuthAction::Read {
                    table_name: "reading_state",
                    ..
                }
            ) && let Some(bytes) = replacement_to_import.take()
            {
                let result = writer.import_snapshot(&bytes);
                let succeeded = result.is_ok();
                let _ = result_tx.send(result);
                if !succeeded {
                    return Authorization::Deny;
                }
            }
            Authorization::Allow
        }))
        .unwrap();

    let exported = reader.export_snapshot().unwrap();
    reader
        .connection
        .authorizer(None::<fn(AuthContext<'_>) -> Authorization>)
        .unwrap();
    result_rx.try_recv().expect("writer ran").unwrap();
    let exported_tables: serde_json::Value = serde_json::from_slice(&exported).unwrap();
    let original_tables: serde_json::Value = serde_json::from_slice(&original).unwrap();
    for table in [
        "cache_snapshots",
        "reading_states",
        "history_search_snapshots",
    ] {
        assert_eq!(exported_tables[table], original_tables[table], "{table}");
    }
    assert_eq!(exported, original, "export must contain one generation");
    assert_eq!(reader.export_snapshot().unwrap(), replacement);

    let restored = TempDatabase::new();
    {
        let mut target = Storage::open(&restored.path).unwrap();
        target.import_snapshot(&exported).unwrap();
        assert_eq!(target.export_snapshot().unwrap(), original);
    }
    let target = Storage::open(&restored.path).unwrap();
    assert_eq!(target.export_snapshot().unwrap(), original);
}

#[test]
fn failed_export_releases_the_read_transaction_for_retry() {
    let mut storage = Storage::open_in_memory().unwrap();
    populate(&mut storage, 1);
    let original = storage.export_snapshot().unwrap();
    storage
        .connection
        .authorizer(Some(|context: AuthContext<'_>| match context.action {
            AuthAction::Read {
                table_name: "history_search_snapshot",
                ..
            } => Authorization::Deny,
            _ => Authorization::Allow,
        }))
        .unwrap();
    assert!(matches!(
        storage.export_snapshot(),
        Err(StorageError::Sqlite(_))
    ));
    storage
        .connection
        .authorizer(None::<fn(AuthContext<'_>) -> Authorization>)
        .unwrap();
    assert_eq!(storage.export_snapshot().unwrap(), original);
}
