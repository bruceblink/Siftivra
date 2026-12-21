use super::StorageError;
use super::test_support::TempDatabase;
use std::fs;

#[test]
fn migration_publish_does_not_replace_destination_created_after_preflight() {
    let destination = TempDatabase::new();
    fs::remove_file(&destination.path).unwrap();
    let temporary = destination.path.with_extension("migration-temp.sqlite");
    fs::write(&temporary, b"verified migration").unwrap();

    // Simulate a destination appearing after the caller's initial existence
    // check. The no-replace publish must keep those bytes and the temp file.
    fs::write(&destination.path, b"existing destination").unwrap();
    let result = crate::encrypted_file::install_migration_temp(&temporary, &destination.path);

    assert!(matches!(
        result,
        Err(StorageError::Io(error))
            if error.kind() == std::io::ErrorKind::AlreadyExists
    ));
    assert_eq!(
        fs::read(&destination.path).unwrap(),
        b"existing destination"
    );
    assert_eq!(fs::read(&temporary).unwrap(), b"verified migration");
    fs::remove_file(temporary).unwrap();
}
