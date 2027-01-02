//! Bounded, single-writer storage shared by independent profile formats.
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use super::{MAX_BYTES, Result};
pub(super) struct PrivateFile {
    path: PathBuf,
    _lock: fs::File,
    previous: Option<Vec<u8>>,
}

impl PrivateFile {
    pub(super) fn open(path: &Path) -> Result<Self> {
        if !path.is_absolute()
            || path.file_name().is_none()
            || !path.parent().is_some_and(Path::is_dir)
        {
            return Err("Profile requires an absolute path in an existing directory");
        }
        let lock = suffix(path, ".lock");
        validate_private_file(&lock)?;
        let lock = private_options()
            .read(true)
            .create(true)
            .truncate(false)
            .open(&lock)
            .map_err(|_| "Profile lock cannot be opened")?;
        lock.try_lock()
            .map_err(|_| "Profile is in use by another session")?;
        Ok(Self {
            path: path.to_owned(),
            _lock: lock,
            previous: read_optional(path)?,
        })
    }

    pub(super) fn contents(&self) -> Option<&[u8]> {
        self.previous.as_deref()
    }

    pub(super) fn save(&mut self, bytes: Vec<u8>) -> Result<()> {
        if bytes.len() as u64 > MAX_BYTES {
            return Err("Profile exceeds its size limit");
        }
        if read_optional(&self.path)? != self.previous {
            return Err("Profile changed outside this session; it was left untouched");
        }
        let temp = suffix(&self.path, &format!(".{}.tmp", uuid::Uuid::new_v4()));
        self.commit(bytes, temp)
    }

    fn commit(&mut self, bytes: Vec<u8>, temp: PathBuf) -> Result<()> {
        let file = private_options()
            .create_new(true)
            .open(&temp)
            .map_err(|_| "Cannot create profile update")?;
        let result = self.publish(file, &temp, &bytes);
        // A successful replacement already moved the temporary file.
        if result.is_err() || self.previous.is_none() {
            let _ = fs::remove_file(temp);
        }
        result?;
        self.previous = Some(bytes);
        Ok(())
    }

    fn publish(&self, mut file: fs::File, temp: &Path, bytes: &[u8]) -> Result<()> {
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|_| "Cannot write profile update")?;
        drop(file);
        if self.previous.is_some() {
            fs::rename(temp, &self.path).map_err(|_| "Cannot replace profile")
        } else {
            fs::hard_link(temp, &self.path)
                .map_err(|_| "Cannot publish new profile without replacement")
        }
    }
}

fn suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

fn private_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>> {
    validate_private_file(path)?;
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("Cannot inspect the profile"),
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > MAX_BYTES {
        return Err("Profile must be a regular file of at most 512 KiB");
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| "Cannot read the profile")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Profile exceeds its size limit");
    }
    Ok(Some(bytes))
}

fn validate_private_file(path: &Path) -> Result<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err("Cannot inspect the profile"),
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err("Profile and lock must be regular files");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err("Profile and lock must be private to the current user");
        }
    }
    Ok(())
}

#[test]
fn occupied_update_path_is_not_ours_to_remove() {
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&dir).unwrap();
    let path = dir.join("profile");
    let temp = dir.join("occupied");
    fs::write(&temp, b"unrelated").unwrap();
    let mut store = PrivateFile::open(&path).unwrap();
    assert!(store.commit(vec![1], temp.clone()).is_err());
    let preserved = fs::read(temp).ok();
    assert!(!path.exists() && store.contents().is_none());
    drop(store);
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(preserved.as_deref(), Some(b"unrelated".as_slice()));
}
