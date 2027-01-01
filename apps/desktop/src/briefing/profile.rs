//! Explicit, isolated reader-state file. It contains identifiers and choices only.
//! An exclusive sibling lock protects cooperating instances. Existing content
//! is checked before replacement, and a new file is published without replacement.

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use siftivra_core::briefing::{FollowState, Reader, ReaderState, UpdateKey};

const MAX_BYTES: u64 = 512 * 1024;
type Result<T> = std::result::Result<T, &'static str>;

pub(super) struct Store {
    path: PathBuf,
    _lock: fs::File,
    scope: String,
    previous: Option<Vec<u8>>,
}

impl Store {
    pub(super) fn open(path: &Path, scope: &str) -> Result<(Self, Option<Reader>)> {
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
        let mut store = Self {
            path: path.to_owned(),
            _lock: lock,
            scope: scope.into(),
            previous: None,
        };
        let bytes = read_optional(path)?;
        let reader = bytes
            .as_deref()
            .map(|bytes| decode(bytes, scope))
            .transpose()?;
        store.previous = bytes;
        Ok((store, reader))
    }

    pub(super) fn save(&mut self, reader: &ReaderState) -> Result<()> {
        let bytes = encode(reader, &self.scope)?;
        if read_optional(&self.path)? != self.previous {
            return Err("Profile changed outside this session; it was left untouched");
        }
        let temp = suffix(&self.path, &format!(".{}.tmp", uuid::Uuid::new_v4()));
        let result = self.publish(&temp, &bytes);
        let _ = fs::remove_file(temp);
        result?;
        self.previous = Some(bytes);
        Ok(())
    }

    pub(super) fn exists(&self) -> bool {
        self.previous.is_some()
    }

    fn publish(&self, temp: &Path, bytes: &[u8]) -> Result<()> {
        let mut file = private_options()
            .create_new(true)
            .open(temp)
            .map_err(|_| "Cannot create profile update")?;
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

fn encode(reader: &ReaderState, scope: &str) -> Result<Vec<u8>> {
    let follows: Vec<_> = reader.follows.iter().map(|(id, state)| json!({
        "event": id, "state": match state { FollowState::Active => "active", FollowState::Paused => "paused" }
    })).collect();
    let seen: Vec<_> = reader
        .seen
        .iter()
        .map(|key| {
            json!({
                "event": key.event, "node": key.node, "version": key.version
            })
        })
        .collect();
    let bytes = serde_json::to_vec(&json!({"schema_version": 1, "scope": scope,
        "personalization": reader.personalization, "follows": follows, "seen": seen}))
    .map_err(|_| "Cannot encode profile")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Profile exceeds its size limit");
    }
    Ok(bytes)
}

fn decode(bytes: &[u8], scope: &str) -> Result<Reader> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| "Profile is not valid JSON")?;
    let obj = value.as_object().ok_or("Invalid profile")?;
    if obj.len() != 5
        || value["schema_version"].as_u64() != Some(1)
        || value["scope"].as_str() != Some(scope)
    {
        return Err("Profile has an unsupported version or belongs to another dataset");
    }
    let personalization = value["personalization"]
        .as_bool()
        .ok_or("Invalid profile")?;
    let mut state = ReaderState {
        personalization,
        follows: Default::default(),
        seen: Default::default(),
    };
    let follows = value["follows"].as_array().ok_or("Invalid profile")?;
    let seen = value["seen"].as_array().ok_or("Invalid profile")?;
    if follows.len() > 1024 || seen.len() > 4096 {
        return Err("Profile exceeds its limits");
    }
    for entry in follows {
        let id = entry["event"].as_u64().ok_or("Invalid profile")?;
        let status = match entry["state"].as_str() {
            Some("active") => FollowState::Active,
            Some("paused") => FollowState::Paused,
            _ => return Err("Invalid profile"),
        };
        if !entry.as_object().is_some_and(|o| o.len() == 2)
            || state.follows.insert(id, status).is_some()
        {
            return Err("Invalid profile");
        }
    }
    for entry in seen {
        let key = UpdateKey {
            event: entry["event"].as_u64().ok_or("Invalid profile")?,
            node: entry["node"].as_u64().ok_or("Invalid profile")?,
            version: entry["version"]
                .as_u64()
                .and_then(|n| n.try_into().ok())
                .ok_or("Invalid profile")?,
        };
        if !entry.as_object().is_some_and(|o| o.len() == 3) || !state.seen.insert(key) {
            return Err("Invalid profile");
        }
    }
    Reader::from_state(state).map_err(|_| "Invalid profile")
}
