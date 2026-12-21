use std::fs;
use std::fs::OpenOptions;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use siftivra_core::reading::ReadingStatus;
use siftivra_storage::{STORAGE_KEY_BYTES, StorageError, StorageKey, StorageScope};

use crate::reading_persistence::ReadingPersistence;

static TEMP_DATABASE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

struct TempDatabase {
    path: PathBuf,
}

impl TempDatabase {
    fn new() -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let process = std::process::id();
        loop {
            let sequence = TEMP_DATABASE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "siftivra-desktop-reading-{process}-{timestamp}-{sequence}.sqlite"
            ));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    drop(file);
                    return Self { path };
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create temporary reading database: {error}"),
            }
        }
    }
}

impl Drop for TempDatabase {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        let _ = fs::remove_file(self.path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(self.path.with_extension("sqlite-shm"));
    }
}

fn scope() -> StorageScope {
    StorageScope::new("desktop", "v1", "local", "default", "reading")
        .expect("valid desktop reading scope")
}

fn encryption_key(byte: u8) -> StorageKey {
    StorageKey::from_bytes(&[byte; STORAGE_KEY_BYTES]).expect("valid encryption key")
}

#[test]
fn explicit_reading_adapter_persists_statuses_after_reopen() {
    let database = TempDatabase::new();
    {
        let mut persistence = ReadingPersistence::open(&database.path, scope()).unwrap();
        persistence
            .set("article-saved", ReadingStatus::Saved, 10)
            .unwrap();
        persistence
            .set("article-read", ReadingStatus::Read, 20)
            .unwrap();
        persistence
            .set("article-hidden", ReadingStatus::Hidden, 30)
            .unwrap();
        assert_eq!(
            persistence.status("article-saved").unwrap(),
            ReadingStatus::Saved
        );
    }

    let reopened = ReadingPersistence::open(&database.path, scope()).unwrap();
    assert_eq!(
        reopened.status("article-saved").unwrap(),
        ReadingStatus::Saved
    );
    assert_eq!(reopened.status("article-read").unwrap(), ReadingStatus::Read);
    assert_eq!(
        reopened.status("article-hidden").unwrap(),
        ReadingStatus::Hidden
    );
}

#[test]
fn explicit_reading_adapter_opens_encrypted_storage() {
    let database = TempDatabase::new();
    let key = encryption_key(0x55);
    {
        let mut persistence =
            ReadingPersistence::open_encrypted(&database.path, scope(), &key).unwrap();
        persistence
            .set("article-encrypted", ReadingStatus::Saved, 10)
            .unwrap();
    }

    let reopened = ReadingPersistence::open_encrypted(&database.path, scope(), &key).unwrap();
    assert_eq!(
        reopened.status("article-encrypted").unwrap(),
        ReadingStatus::Saved
    );

    let wrong_key = encryption_key(0x66);
    assert!(matches!(
        ReadingPersistence::open_encrypted(&database.path, scope(), &wrong_key),
        Err(StorageError::EncryptedDatabaseRejected)
    ));
}

#[test]
fn explicit_reading_adapter_import_replaces_target_and_survives_reopen() {
    let source_database = TempDatabase::new();
    let target_database = TempDatabase::new();
    let exported = {
        let mut source = ReadingPersistence::open(&source_database.path, scope()).unwrap();
        source
            .set("article-imported", ReadingStatus::Saved, 10)
            .unwrap();
        source.export_snapshot().unwrap()
    };

    {
        let mut target = ReadingPersistence::open(&target_database.path, scope()).unwrap();
        target
            .set("article-old", ReadingStatus::Read, 20)
            .unwrap();
        target.import_snapshot(&exported).unwrap();
        assert_eq!(
            target.status("article-old").unwrap(),
            ReadingStatus::Unread
        );
        assert_eq!(
            target.status("article-imported").unwrap(),
            ReadingStatus::Saved
        );
        assert_eq!(target.export_snapshot().unwrap(), exported);
    }

    let reopened = ReadingPersistence::open(&target_database.path, scope()).unwrap();
    assert_eq!(
        reopened.status("article-old").unwrap(),
        ReadingStatus::Unread
    );
    assert_eq!(
        reopened.status("article-imported").unwrap(),
        ReadingStatus::Saved
    );
    assert_eq!(reopened.export_snapshot().unwrap(), exported);
}

#[test]
fn explicit_reading_adapter_keeps_validation_errors_structured() {
    let database = TempDatabase::new();
    let mut persistence = ReadingPersistence::open(&database.path, scope()).unwrap();
    assert!(matches!(
        persistence.set("bad article key", ReadingStatus::Saved, 10),
        Err(StorageError::InvalidArticleKey)
    ));
}
