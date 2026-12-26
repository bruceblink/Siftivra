use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use siftivra_core::vnext::{CanonicalArticleUrl, ReadingDecision};
use siftivra_user_store::{READING_DB_FILE, ReadingCommand, ReadingScope, ReadingStore};
use uuid::Uuid;

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

/// Owns a fresh directory created exclusively for one test.
pub struct TestDirectory(PathBuf);

impl TestDirectory {
    pub fn new() -> Self {
        loop {
            let number = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "siftivra-user-store-test-{}-{number}",
                std::process::id()
            ));
            match fs::create_dir(&path) {
                Ok(()) => {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
                    }
                    return Self(path);
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("cannot create isolated test directory: {error}"),
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn profile(&self) -> PathBuf {
        self.0.join("new-profile")
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn scope(changed: usize) -> ReadingScope {
    let mut fields = [
        "https://service.example/api",
        "node-a",
        "account-a",
        "profile-a",
        "namespace-a",
    ];
    if changed < fields.len() {
        fields[changed] = if changed == 0 {
            "https://other.example/api"
        } else {
            "other"
        };
    }
    ReadingScope::new(fields[0], fields[1], fields[2], fields[3], fields[4]).unwrap()
}

pub fn article(path: &str) -> CanonicalArticleUrl {
    CanonicalArticleUrl::parse(&format!("https://articles.example/{path}")).unwrap()
}

pub fn command(
    id: u128,
    scope: ReadingScope,
    article: CanonicalArticleUrl,
    revision: u64,
    decision: ReadingDecision,
) -> ReadingCommand {
    ReadingCommand::new(Uuid::from_u128(id), scope, article, revision, decision).unwrap()
}

pub fn store(directory: &TestDirectory) -> ReadingStore {
    ReadingStore::create(directory.profile()).unwrap()
}

pub fn database(directory: &TestDirectory) -> PathBuf {
    directory.profile().join(READING_DB_FILE)
}
