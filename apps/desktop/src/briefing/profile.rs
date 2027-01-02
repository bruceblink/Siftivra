//! Explicit, isolated reader-state file. It contains identifiers and choices only.
//! An exclusive sibling lock protects cooperating instances. Existing content
//! is checked before replacement, and a new file is published without replacement.

use std::path::Path;
mod private_file;
use private_file::PrivateFile;
use serde_json::{Value, json};
use siftivra_core::briefing::{
    FollowState, MAX_TOPIC_RULES, Reader, ReaderState, TopicRule, UpdateKey,
};

const MAX_BYTES: u64 = 512 * 1024;
type Result<T> = std::result::Result<T, &'static str>;

#[cfg(test)]
#[path = "profile_topic_tests.rs"]
mod topic_tests;

pub(super) struct Store {
    file: PrivateFile,
    scope: String,
}

impl Store {
    pub(super) fn open(path: &Path, scope: &str) -> Result<(Self, Option<Reader>)> {
        let file = PrivateFile::open(path)?;
        let reader = file
            .contents()
            .map(|bytes| decode(bytes, scope))
            .transpose()?;
        Ok((
            Self {
                file,
                scope: scope.into(),
            },
            reader,
        ))
    }

    pub(super) fn save(&mut self, reader: &ReaderState) -> Result<()> {
        self.file.save(encode(reader, &self.scope)?)
    }

    pub(super) fn exists(&self) -> bool {
        self.file.contents().is_some()
    }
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
    let rules: Vec<_> = reader
        .rules
        .values()
        .map(|r| {
            json!({
                "id": r.id, "name": r.name, "topic": r.topic, "aliases": r.aliases,
                "exclusions": r.exclusions, "paused": r.paused
            })
        })
        .collect();
    let mut value = json!({"schema_version": 1, "scope": scope,
        "personalization": reader.personalization, "follows": follows, "seen": seen,
        "rules": rules, "dismissed": reader.dismissed});
    if reader.rules.is_empty() && reader.dismissed.is_empty() {
        let object = value.as_object_mut().expect("profile is an object");
        object.remove("rules");
        object.remove("dismissed");
    }
    let bytes = serde_json::to_vec(&value).map_err(|_| "Cannot encode profile")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Profile exceeds its size limit");
    }
    Ok(bytes)
}

fn decode(bytes: &[u8], scope: &str) -> Result<Reader> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| "Profile is not valid JSON")?;
    let obj = value.as_object().ok_or("Invalid profile")?;
    if obj.keys().any(|k| {
        ![
            "schema_version",
            "scope",
            "personalization",
            "follows",
            "seen",
            "rules",
            "dismissed",
        ]
        .contains(&k.as_str())
    }) || value["schema_version"].as_u64() != Some(1)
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
        rules: Default::default(),
        dismissed: Default::default(),
    };
    if let Some(rules) = obj.get("rules") {
        let rules = rules.as_array().ok_or("Invalid profile")?;
        if rules.len() > MAX_TOPIC_RULES {
            return Err("Profile exceeds its limits");
        }
        for value in rules {
            if !value.as_object().is_some_and(|o| o.len() == 6) {
                return Err("Invalid profile");
            }
            let strings = |key: &str| -> Result<Vec<String>> {
                value[key]
                    .as_array()
                    .ok_or("Invalid profile")?
                    .iter()
                    .map(|v| v.as_str().map(str::to_owned).ok_or("Invalid profile"))
                    .collect()
            };
            let rule = TopicRule {
                id: value["id"].as_u64().ok_or("Invalid profile")?,
                name: value["name"].as_str().ok_or("Invalid profile")?.into(),
                topic: value["topic"].as_str().ok_or("Invalid profile")?.into(),
                aliases: strings("aliases")?,
                exclusions: strings("exclusions")?,
                paused: value["paused"].as_bool().ok_or("Invalid profile")?,
            };
            if !rule.valid() || state.rules.insert(rule.id, rule).is_some() {
                return Err("Invalid profile");
            }
        }
    }
    if let Some(dismissed) = obj.get("dismissed") {
        let dismissed = dismissed.as_array().ok_or("Invalid profile")?;
        if dismissed.len() > 1024 {
            return Err("Profile exceeds its limits");
        }
        for id in dismissed {
            if !state
                .dismissed
                .insert(id.as_u64().ok_or("Invalid profile")?)
            {
                return Err("Invalid profile");
            }
        }
    }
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
