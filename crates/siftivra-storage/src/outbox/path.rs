use super::super::*;
use exacl::{AclEntryKind, Perm, getfacl};
use std::fs::{self, File};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

const PROFILE_MODE: u32 = 0o700;
const OUTBOX_FILE_MODE: u32 = 0o600;

pub(super) struct OutboxPaths {
    pub(super) storage_path: PathBuf,
    pub(super) outbox_path: PathBuf,
    pub(super) outbox_exists: bool,
}

#[derive(Clone, Copy)]
pub(super) struct FileIdentity {
    device: u64,
    inode: u64,
    owner: u32,
    mode: u32,
}

pub(super) fn prepare(storage_path: &Path) -> Result<OutboxPaths, StorageError> {
    let file_name = storage_path
        .file_name()
        .ok_or(StorageError::OutboxUnsafePath)?;
    let parent = storage_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    validate_profile_directory(parent)?;
    validate_main_path_type(storage_path)?;
    let canonical_parent = parent
        .canonicalize()
        .map_err(|_| StorageError::OutboxUnsafePath)?;
    let storage_path = canonical_parent.join(file_name);
    let mut outbox_name = file_name.to_owned();
    outbox_name.push(".reading-outbox.sqlite");
    let outbox_path = canonical_parent.join(outbox_name);
    let outbox_exists = match fs::symlink_metadata(&outbox_path) {
        Ok(_) => {
            validate_private_file(&outbox_path)?;
            true
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(_) => return Err(StorageError::OutboxUnsafePath),
    };
    validate_journal(&outbox_path)?;
    Ok(OutboxPaths {
        storage_path,
        outbox_path,
        outbox_exists,
    })
}

fn validate_main_path_type(path: &Path) -> Result<(), StorageError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() => Ok(()),
        Ok(_) => Err(StorageError::OutboxUnsafePath),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(StorageError::OutboxUnsafePath),
    }
}

pub(super) fn create_outbox_file(path: &Path) -> Result<(), StorageError> {
    match openat_file(path, true) {
        Ok(file) => {
            drop(file);
            validate_private_file(path)
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            validate_private_file(path)
        }
        Err(_) => Err(StorageError::OutboxUnsafePath),
    }
}

pub(super) fn open_verified(path: &Path) -> Result<(File, FileIdentity), StorageError> {
    let before = inspect_private_file(path)?;
    let file = openat_file(path, false).map_err(|_| StorageError::OutboxUnsafePath)?;
    let identity = identity_from_metadata(&file.metadata().map_err(StorageError::from)?)?;
    if identity.device != before.device || identity.inode != before.inode {
        return Err(StorageError::OutboxUnsafePath);
    }
    validate_identity(path, identity)?;
    Ok((file, identity))
}

pub(super) fn verify_identity(path: &Path, identity: FileIdentity) -> Result<(), StorageError> {
    validate_identity(path, identity)
}

pub(super) fn journal_path(database_path: &Path) -> Result<PathBuf, StorageError> {
    let mut file_name = database_path
        .file_name()
        .ok_or(StorageError::OutboxUnsafePath)?
        .to_owned();
    file_name.push("-journal");
    Ok(database_path.with_file_name(file_name))
}

pub(super) fn validate_journal(database_path: &Path) -> Result<(), StorageError> {
    let journal = journal_path(database_path)?;
    match fs::symlink_metadata(&journal) {
        Ok(_) => validate_private_file(&journal),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(StorageError::OutboxUnsafePath),
    }
}

pub(super) fn validate_private_file(path: &Path) -> Result<(), StorageError> {
    inspect_private_file(path).map(|_| ())
}

fn inspect_private_file(path: &Path) -> Result<FileIdentity, StorageError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| StorageError::OutboxUnsafePath)?;
    if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
        return Err(StorageError::OutboxUnsafePath);
    }
    let identity = identity_from_metadata(&metadata)?;
    validate_mode_owner(identity, OUTBOX_FILE_MODE)?;
    validate_acl(path)?;
    Ok(identity)
}

fn validate_profile_directory(path: &Path) -> Result<(), StorageError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| StorageError::OutboxUnsafePath)?;
    if metadata.file_type().is_symlink() || !metadata.file_type().is_dir() {
        return Err(StorageError::OutboxUnsafePath);
    }
    let identity = identity_from_metadata(&metadata)?;
    validate_mode_owner(identity, PROFILE_MODE)?;
    validate_acl(path)
}

fn identity_from_metadata(metadata: &fs::Metadata) -> Result<FileIdentity, StorageError> {
    Ok(FileIdentity {
        device: metadata.dev(),
        inode: metadata.ino(),
        owner: metadata.uid(),
        mode: metadata.mode(),
    })
}

fn validate_identity(path: &Path, expected: FileIdentity) -> Result<(), StorageError> {
    let file_metadata = fs::symlink_metadata(path).map_err(|_| StorageError::OutboxUnsafePath)?;
    if file_metadata.file_type().is_symlink() || !file_metadata.file_type().is_file() {
        return Err(StorageError::OutboxUnsafePath);
    }
    let actual = identity_from_metadata(&file_metadata)?;
    if actual.device != expected.device
        || actual.inode != expected.inode
        || actual.owner != expected.owner
        || actual.mode != expected.mode
    {
        return Err(StorageError::OutboxUnsafePath);
    }
    validate_mode_owner(actual, OUTBOX_FILE_MODE)?;
    validate_acl(path)
}

fn validate_mode_owner(identity: FileIdentity, expected_mode: u32) -> Result<(), StorageError> {
    if identity.owner != rustix::process::geteuid().as_raw()
        || identity.mode & 0o7777 != expected_mode
    {
        return Err(StorageError::OutboxUnsafePath);
    }
    Ok(())
}

fn openat_file(path: &Path, create: bool) -> std::io::Result<File> {
    let parent = path.parent().ok_or_else(|| {
        std::io::Error::from_raw_os_error(rustix::io::Errno::INVAL.raw_os_error())
    })?;
    let file_name = path.file_name().ok_or_else(|| {
        std::io::Error::from_raw_os_error(rustix::io::Errno::INVAL.raw_os_error())
    })?;
    let directory = File::open(parent)?;
    let mut flags =
        rustix::fs::OFlags::RDWR | rustix::fs::OFlags::CLOEXEC | rustix::fs::OFlags::NOFOLLOW;
    let mode = if create {
        flags |= rustix::fs::OFlags::CREATE | rustix::fs::OFlags::EXCL;
        rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR
    } else {
        rustix::fs::Mode::empty()
    };
    let descriptor = rustix::fs::openat(&directory, file_name, flags, mode)
        .map_err(|error| std::io::Error::from_raw_os_error(error.raw_os_error()))?;
    Ok(File::from(descriptor))
}

fn validate_acl(path: &Path) -> Result<(), StorageError> {
    let entries = getfacl(path, None).map_err(|_| StorageError::OutboxAclCheckFailed)?;
    let external_grant = entries.iter().any(|entry| {
        if entry.kind == AclEntryKind::Unknown {
            return true;
        }
        if !entry.allow
            || !entry
                .perms
                .intersects(Perm::READ | Perm::WRITE | Perm::EXECUTE)
        {
            return false;
        }
        match entry.kind {
            AclEntryKind::User | AclEntryKind::Group => !entry.name.is_empty(),
            AclEntryKind::Unknown => true,
            #[cfg(target_os = "freebsd")]
            AclEntryKind::Everyone => true,
            #[cfg(any(target_os = "linux", target_os = "freebsd"))]
            AclEntryKind::Mask | AclEntryKind::Other => false,
        }
    });
    if external_grant {
        return Err(StorageError::OutboxUnsafePath);
    }
    Ok(())
}
