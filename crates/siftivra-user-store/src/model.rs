//! Typed inputs and results for the independent reading database.

use std::fmt;

use siftivra_core::vnext::{CanonicalArticleUrl, ReaderDecisions, ReadingDecision};
use url::Url;
use uuid::Uuid;

use crate::ReadingStoreError;

const MAX_ENDPOINT_BYTES: usize = 2_048;
const MAX_SCOPE_BYTES: usize = 256;
const MAX_NODE_UTF16_UNITS: usize = 160;

/// Five independently compared host supplied scope components.
#[derive(Clone, Eq, PartialEq)]
pub struct ReadingScope {
    endpoint: String,
    node: String,
    account: String,
    profile: String,
    namespace: String,
}

impl fmt::Debug for ReadingScope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ReadingScope(<redacted>)")
    }
}

impl ReadingScope {
    /// Normalizes the endpoint as node discovery does. Other fields retain
    /// their exact values. The host is responsible for obtaining the scope.
    pub fn new(
        endpoint: impl Into<String>,
        node: impl Into<String>,
        account: impl Into<String>,
        profile: impl Into<String>,
        namespace: impl Into<String>,
    ) -> Result<Self, ReadingStoreError> {
        let endpoint =
            normalize_endpoint(&endpoint.into()).ok_or(ReadingStoreError::InvalidScope)?;
        let scope = Self {
            endpoint,
            node: node.into(),
            account: account.into(),
            profile: profile.into(),
            namespace: namespace.into(),
        };
        // Preserve previously accepted node labels as well as node IDs
        // accepted by discovery, whose limit is measured in UTF-16 units.
        let valid_node = valid_scope_field(&scope.node)
            || (!scope.node.is_empty()
                && scope.node.encode_utf16().count() <= MAX_NODE_UTF16_UNITS
                && !scope
                    .node
                    .chars()
                    .any(|ch| ch.is_control() || ch.is_whitespace()));
        if !valid_node
            || [&scope.account, &scope.profile, &scope.namespace]
                .into_iter()
                .any(|value| !valid_scope_field(value))
        {
            return Err(ReadingStoreError::InvalidScope);
        }
        Ok(scope)
    }

    /// Version 1 accepted at most 256 UTF-8 bytes for the node field.
    pub(crate) fn requires_v2(&self) -> bool {
        self.node.len() > MAX_SCOPE_BYTES
    }

    /// Length prefixes keep distinct component combinations distinct.
    /// The encoding is five UTF-8 fields, each prefixed by a big endian u32.
    pub(crate) fn key(&self) -> Vec<u8> {
        let mut key = Vec::new();
        for field in [
            &self.endpoint,
            &self.node,
            &self.account,
            &self.profile,
            &self.namespace,
        ] {
            key.extend_from_slice(&(field.len() as u32).to_be_bytes());
            key.extend_from_slice(field.as_bytes());
        }
        key
    }
}

fn valid_scope_field(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_SCOPE_BYTES
        && value.trim() == value
        && !value.chars().any(char::is_control)
}

fn normalize_endpoint(value: &str) -> Option<String> {
    let (_, authority_and_path) = value.split_once("://")?;
    let authority = authority_and_path.split(['/', '?', '#']).next()?;
    if value.len() > MAX_ENDPOINT_BYTES
        || value
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
        || value.contains('\\')
        || authority.is_empty()
        || authority.contains('@')
    {
        return None;
    }
    let url = Url::parse(value).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let endpoint = url.as_str().trim_end_matches('/').to_owned();
    (endpoint.len() <= MAX_ENDPOINT_BYTES).then_some(endpoint)
}

/// An explicit, idempotent mutation of one independent reading field.
#[derive(Clone)]
pub struct ReadingCommand {
    pub(crate) operation_id: Uuid,
    pub(crate) scope: ReadingScope,
    pub(crate) article: CanonicalArticleUrl,
    pub(crate) expected_revision: u64,
    pub(crate) decision: ReadingDecision,
}

impl fmt::Debug for ReadingCommand {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ReadingCommand(<redacted>)")
    }
}

impl ReadingCommand {
    /// The next revision and any supplied timestamp must fit SQLite INTEGER.
    pub fn new(
        operation_id: Uuid,
        scope: ReadingScope,
        article: CanonicalArticleUrl,
        expected_revision: u64,
        decision: ReadingDecision,
    ) -> Result<Self, ReadingStoreError> {
        let value = match decision {
            ReadingDecision::Read(value)
            | ReadingDecision::Saved(value)
            | ReadingDecision::Later(value)
            | ReadingDecision::Hidden(value) => value,
        };
        if operation_id.is_nil()
            || expected_revision >= i64::MAX as u64
            || value.is_some_and(|time| time > i64::MAX as u64)
        {
            return Err(ReadingStoreError::InvalidCommand);
        }
        Ok(Self {
            operation_id,
            scope,
            article,
            expected_revision,
            decision,
        })
    }
}

/// Independent reading fields and the last applied revision.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ReadingState {
    pub revision: u64,
    pub decisions: ReaderDecisions,
}

/// The durable result of one exact operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReadingReceipt {
    pub operation_id: Uuid,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadingOutcome {
    Committed(ReadingReceipt),
    Replayed(ReadingReceipt),
}
