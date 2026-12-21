use std::fs;
use std::fs::OpenOptions;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{STORAGE_KEY_BYTES, StorageKey, StorageScope};

static TEMP_DATABASE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub(crate) struct TempDatabase {
    pub(crate) path: PathBuf,
}

impl TempDatabase {
    pub(crate) fn new() -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let process = std::process::id();
        loop {
            let sequence = TEMP_DATABASE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let directory = std::env::temp_dir()
                .join(format!("siftivra-storage-{process}-{timestamp}-{sequence}"));
            match fs::create_dir(&directory) {
                Ok(()) => {
                    let path = directory.join("database.sqlite");
                    match OpenOptions::new().write(true).create_new(true).open(&path) {
                        Ok(file) => {
                            drop(file);
                            return Self { path };
                        }
                        Err(error) => {
                            let _ = fs::remove_dir(&directory);
                            panic!("create temporary database: {error}");
                        }
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create temporary database directory: {error}"),
            }
        }
    }
}

impl Drop for TempDatabase {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        let _ = fs::remove_file(self.path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(self.path.with_extension("sqlite-shm"));
        let _ = fs::remove_file(self.path.with_extension("sqlite-journal"));
        let _ = fs::remove_dir(&self.path);
        if let Some(parent) = self.path.parent() {
            let _ = fs::remove_dir(parent);
        }
    }
}

pub(crate) fn scope(node: &str, query: &str) -> StorageScope {
    StorageScope::new(node, "v1", "account", "profile", query).expect("valid scope")
}

pub(crate) fn encryption_key(byte: u8) -> StorageKey {
    StorageKey::from_bytes(&[byte; STORAGE_KEY_BYTES]).expect("valid encryption key")
}
