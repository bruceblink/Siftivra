//! Versioned, bounded representation of reading commands for isolated recovery.

use serde::{Deserialize, Serialize};
use siftivra_core::vnext::{CanonicalArticleUrl, ReadingDecision};
use uuid::Uuid;

use crate::{ReadingCommand, ReadingScope, ReadingStoreError};

pub(super) const VERSION: u32 = 1;
pub(super) const MAX_LINE_BYTES: usize = 64 * 1024;
pub(super) const FORMAT: &str = "siftivra-url-reading";

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Record {
    Header { format: String, version: u32 },
    Operation { operation: Operation },
    End { count: u64, sha256: String },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Operation {
    pub id: Uuid,
    pub scope: [String; 5],
    pub url: String,
    pub expected_revision: u64,
    pub field: u8,
    #[serde(deserialize_with = "required_value")]
    pub value: Option<u64>,
}

fn required_value<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<u64>, D::Error> {
    Option::<u64>::deserialize(deserializer)
}

impl Operation {
    /// Uses the same input validation as a normal reading command.
    pub fn command(&self) -> Result<ReadingCommand, ReadingStoreError> {
        let invalid = ReadingStoreError::InvalidSnapshot;
        let [endpoint, node, account, profile, namespace] = &self.scope;
        let scope =
            ReadingScope::new(endpoint, node, account, profile, namespace).map_err(|_| invalid)?;
        if scope_parts(&scope.key())? != self.scope {
            return Err(invalid);
        }
        let article = CanonicalArticleUrl::parse(&self.url).map_err(|_| invalid)?;
        if article.as_str() != self.url {
            return Err(invalid);
        }
        let decision = match self.field {
            1 => ReadingDecision::Read(self.value),
            2 => ReadingDecision::Saved(self.value),
            3 => ReadingDecision::Later(self.value),
            4 => ReadingDecision::Hidden(self.value),
            _ => return Err(invalid),
        };
        ReadingCommand::new(self.id, scope, article, self.expected_revision, decision)
            .map_err(|_| invalid)
    }
}

/// Decodes the store's length-prefixed scope without accepting trailing bytes.
pub(super) fn scope_parts(mut key: &[u8]) -> Result<[String; 5], ReadingStoreError> {
    let invalid = ReadingStoreError::InvalidSnapshot;
    let mut parts = Vec::with_capacity(5);
    for _ in 0..5 {
        let (length, rest) = key.split_at_checked(4).ok_or(invalid)?;
        let length = u32::from_be_bytes(length.try_into().map_err(|_| invalid)?) as usize;
        let (value, rest) = rest.split_at_checked(length).ok_or(invalid)?;
        parts.push(std::str::from_utf8(value).map_err(|_| invalid)?.to_owned());
        key = rest;
    }
    if !key.is_empty() {
        return Err(invalid);
    }
    parts.try_into().map_err(|_| invalid)
}
