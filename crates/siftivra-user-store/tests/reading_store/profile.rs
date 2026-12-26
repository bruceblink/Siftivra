use std::fs;

use super::*;

#[test]
fn create_is_exclusive_and_open_never_initializes_a_missing_profile() {
    let directory = TestDirectory::new();
    assert!(ReadingStore::open(directory.profile()).is_err());
    assert!(!directory.profile().exists());
    let created = store(&directory);
    drop(created);
    let before = fs::read(database(&directory)).unwrap();
    assert!(matches!(
        ReadingStore::create(directory.profile()),
        Err(ReadingStoreError::AlreadyExists)
    ));
    assert_eq!(fs::read(database(&directory)).unwrap(), before);
    let opened = ReadingStore::open(directory.profile()).unwrap();
    drop(opened);
}

#[test]
fn foreign_and_legacy_shaped_files_are_rejected_without_modification() {
    let directory = TestDirectory::new();
    fs::create_dir(directory.profile()).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(directory.profile(), fs::Permissions::from_mode(0o700)).unwrap();
    }
    let path = database(&directory);
    let foreign = rusqlite::Connection::open(&path).unwrap();
    foreign
        .execute_batch(
            "CREATE TABLE reading_state (article_key TEXT PRIMARY KEY, status TEXT NOT NULL);
         INSERT INTO reading_state VALUES ('legacy-id', 'saved');",
        )
        .unwrap();
    drop(foreign);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    }
    let before = fs::read(&path).unwrap();
    assert!(matches!(
        ReadingStore::open(directory.profile()),
        Err(ReadingStoreError::WrongStore)
    ));
    assert_eq!(fs::read(&path).unwrap(), before);
    let foreign = rusqlite::Connection::open(&path).unwrap();
    let status: String = foreign
        .query_row("SELECT status FROM reading_state", [], |row| row.get(0))
        .unwrap();
    assert_eq!(status, "saved");
    let new_tables: i64 = foreign
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name IN ('articles','decisions','receipts')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(new_tables, 0);
}

#[cfg(unix)]
#[test]
fn symlinked_profile_or_database_is_never_opened() {
    use std::os::unix::fs::symlink;

    let directory = TestDirectory::new();
    let created = store(&directory);
    drop(created);
    let before = fs::read(database(&directory)).unwrap();
    let link = directory.path().join("profile-link");
    symlink(directory.profile(), &link).unwrap();
    assert!(ReadingStore::open(&link).is_err());
    assert!(ReadingStore::create(&link).is_err());
    assert_eq!(fs::read(database(&directory)).unwrap(), before);

    let real_file = directory.path().join("original.sqlite3");
    fs::rename(database(&directory), &real_file).unwrap();
    symlink(&real_file, database(&directory)).unwrap();
    assert!(ReadingStore::open(directory.profile()).is_err());
    assert_eq!(fs::read(&real_file).unwrap(), before);
}
