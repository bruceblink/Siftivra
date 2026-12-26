//! Identity of the host context that owns a VNext Feed snapshot.

use std::fmt;

const MAX_SCOPE_FIELD_BYTES: usize = 256;

/// Separates endpoint/node identity, account and profile without joining strings.
/// The host supplies the validated node scope key and the active account/profile.
#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
pub struct FeedScope {
    node_scope: String,
    account_scope: String,
    profile: String,
}

impl FeedScope {
    /// Rejects empty, oversized or ambiguous fields. Values are compared exactly.
    pub fn new(
        node_scope: impl Into<String>,
        account_scope: impl Into<String>,
        profile: impl Into<String>,
    ) -> Option<Self> {
        let scope = Self {
            node_scope: node_scope.into(),
            account_scope: account_scope.into(),
            profile: profile.into(),
        };
        let valid = [&scope.node_scope, &scope.account_scope, &scope.profile]
            .into_iter()
            .all(|field| valid_field(field));
        valid.then_some(scope)
    }

    /// Returns the host-provided account scope label.
    pub fn account_scope(&self) -> &str {
        &self.account_scope
    }

    /// Returns the host-provided profile scope label.
    pub fn profile(&self) -> &str {
        &self.profile
    }
}

impl fmt::Debug for FeedScope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("FeedScope(<redacted>)")
    }
}

fn valid_field(field: &str) -> bool {
    !field.is_empty()
        && field.len() <= MAX_SCOPE_FIELD_BYTES
        && field.trim() == field
        && !field.chars().any(char::is_control)
}
