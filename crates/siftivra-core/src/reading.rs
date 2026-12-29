//! Scope-isolated reading state for S2.
//!
//! This module is an in-memory state machine. It does not perform I/O, write
//! SQLite, or imply cross-process persistence. The exported records are stable
//! pure data that a later storage and recovery layer can serialize.

use std::collections::BTreeMap;
use std::str::FromStr;

const MAX_SCOPE_FIELD_LENGTH: usize = 160;
const MAX_ARTICLE_KEY_LENGTH: usize = 512;

/// A validated article identity.
///
/// The caller supplies either a canonical HTTP(S) URL or a stable upstream
/// identifier. This boundary rejects values that could not be used as a
/// deterministic map key.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ArticleKey(String);

impl ArticleKey {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        valid_key(&value, MAX_ARTICLE_KEY_LENGTH).then_some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for ArticleKey {
    type Err = ReadingKeyError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value.to_owned()).ok_or(ReadingKeyError::InvalidArticleKey)
    }
}

impl TryFrom<&str> for ArticleKey {
    type Error = ReadingKeyError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        value.parse()
    }
}

/// The identity boundary for a user's reading state.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ReadingScope {
    node_scope: String,
    account_scope: String,
    profile: String,
}

impl ReadingScope {
    pub fn new(
        node_scope: impl Into<String>,
        account_scope: impl Into<String>,
        profile: impl Into<String>,
    ) -> Option<Self> {
        let node_scope = node_scope.into();
        let account_scope = account_scope.into();
        let profile = profile.into();
        (valid_key(&node_scope, MAX_SCOPE_FIELD_LENGTH)
            && valid_key(&account_scope, MAX_SCOPE_FIELD_LENGTH)
            && valid_key(&profile, MAX_SCOPE_FIELD_LENGTH))
        .then_some(Self {
            node_scope,
            account_scope,
            profile,
        })
    }

    pub fn node_scope(&self) -> &str {
        &self.node_scope
    }

    pub fn account_scope(&self) -> &str {
        &self.account_scope
    }

    pub fn profile(&self) -> &str {
        &self.profile
    }
}

/// User-visible reading state. `Unread` is the default for an absent key.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ReadingStatus {
    Unread,
    Read,
    Saved,
    Hidden,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadingKeyError {
    InvalidArticleKey,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadingApplyOutcome {
    Changed,
    Unchanged,
}

/// One deterministic record suitable for a later export or recovery layer.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ReadingRecord {
    pub scope: ReadingScope,
    pub article: ArticleKey,
    pub status: ReadingStatus,
}

/// In-memory reading state partitioned by node, account, and profile.
#[derive(Debug, Default)]
pub struct ReadingStore {
    entries: BTreeMap<ReadingScope, BTreeMap<ArticleKey, ReadingStatus>>,
}

impl ReadingStore {
    pub fn status(&self, scope: &ReadingScope, article: &ArticleKey) -> ReadingStatus {
        self.entries
            .get(scope)
            .and_then(|articles| articles.get(article).copied())
            .unwrap_or(ReadingStatus::Unread)
    }

    /// Applies one state transition. `Unread` removes the stored override and
    /// returns the article to the default state.
    pub fn set(
        &mut self,
        scope: ReadingScope,
        article: ArticleKey,
        status: ReadingStatus,
    ) -> ReadingApplyOutcome {
        let previous = self.status(&scope, &article);
        if previous == status {
            return ReadingApplyOutcome::Unchanged;
        }

        if status == ReadingStatus::Unread {
            if let Some(articles) = self.entries.get_mut(&scope) {
                articles.remove(&article);
                if articles.is_empty() {
                    self.entries.remove(&scope);
                }
            }
        } else {
            self.entries
                .entry(scope)
                .or_default()
                .insert(article, status);
        }
        ReadingApplyOutcome::Changed
    }

    pub fn apply_batch<I>(&mut self, scope: ReadingScope, updates: I) -> usize
    where
        I: IntoIterator<Item = (ArticleKey, ReadingStatus)>,
    {
        updates
            .into_iter()
            .filter(|(article, status)| {
                self.set(scope.clone(), article.clone(), *status) == ReadingApplyOutcome::Changed
            })
            .count()
    }

    /// Returns records in stable scope/article order for export or recovery.
    pub fn export(&self) -> Vec<ReadingRecord> {
        self.entries
            .iter()
            .flat_map(|(scope, articles)| {
                articles.iter().map(|(article, status)| ReadingRecord {
                    scope: scope.clone(),
                    article: article.clone(),
                    status: *status,
                })
            })
            .collect()
    }

    pub fn clear_scope(&mut self, scope: &ReadingScope) -> bool {
        self.entries.remove(scope).is_some()
    }

    pub fn scope_len(&self, scope: &ReadingScope) -> usize {
        self.entries.get(scope).map_or(0, BTreeMap::len)
    }

    pub fn saved_count(&self, scope: &ReadingScope) -> usize {
        self.entries.get(scope).map_or(0, |articles| {
            articles
                .values()
                .filter(|status| **status == ReadingStatus::Saved)
                .count()
        })
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn valid_key(value: &str, max_length: usize) -> bool {
    !value.is_empty()
        && value == value.trim()
        && value.chars().count() <= max_length
        && value
            .chars()
            .all(|character| !character.is_control() && !character.is_whitespace())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(node: &str, account: &str, profile: &str) -> ReadingScope {
        ReadingScope::new(node, account, profile).expect("valid reading scope")
    }

    fn article(value: &str) -> ArticleKey {
        ArticleKey::new(value).expect("valid article key")
    }

    #[test]
    fn state_transitions_are_deterministic_and_idempotent() {
        let scope = scope("node", "account", "profile");
        let article = article("https://example.test/article");
        let mut store = ReadingStore::default();

        assert_eq!(store.status(&scope, &article), ReadingStatus::Unread);
        assert_eq!(
            store.set(scope.clone(), article.clone(), ReadingStatus::Read),
            ReadingApplyOutcome::Changed
        );
        assert_eq!(store.status(&scope, &article), ReadingStatus::Read);
        assert_eq!(
            store.set(scope.clone(), article.clone(), ReadingStatus::Read),
            ReadingApplyOutcome::Unchanged
        );
        assert_eq!(
            store.set(scope.clone(), article.clone(), ReadingStatus::Unread),
            ReadingApplyOutcome::Changed
        );
        assert_eq!(store.status(&scope, &article), ReadingStatus::Unread);
    }

    #[test]
    fn invalid_keys_and_scopes_are_rejected() {
        assert!(ArticleKey::new("").is_none());
        assert!(ArticleKey::new(" https://example.test/article").is_none());
        assert!(ArticleKey::new("https://example.test/article\nnext").is_none());
        assert!(ReadingScope::new("node", "", "profile").is_none());
        assert_eq!(
            ArticleKey::try_from("bad key"),
            Err(ReadingKeyError::InvalidArticleKey)
        );
    }

    #[test]
    fn article_key_parsing_matches_try_from() {
        for value in ["stable-id", "https://example.test/article"] {
            let parsed = value.parse::<ArticleKey>();
            assert_eq!(parsed, ArticleKey::try_from(value));
            assert_eq!(parsed.expect("valid article key").as_str(), value);
        }
        for value in ["", "bad key", " leading", "line\nnext"] {
            assert_eq!(
                value.parse::<ArticleKey>(),
                Err(ReadingKeyError::InvalidArticleKey)
            );
            assert_eq!(value.parse::<ArticleKey>(), ArticleKey::try_from(value));
        }
    }

    #[test]
    fn scopes_are_isolated() {
        let first = scope("node", "account-a", "profile");
        let second = scope("node", "account-b", "profile");
        let article = article("stable-id");
        let mut store = ReadingStore::default();

        store.set(first.clone(), article.clone(), ReadingStatus::Saved);
        assert_eq!(store.status(&first, &article), ReadingStatus::Saved);
        assert_eq!(store.status(&second, &article), ReadingStatus::Unread);
        assert!(store.clear_scope(&first));
        assert_eq!(store.status(&first, &article), ReadingStatus::Unread);
        assert_eq!(store.status(&second, &article), ReadingStatus::Unread);
    }

    #[test]
    fn batch_updates_and_export_are_stable() {
        let first = scope("node-b", "account", "profile");
        let second = scope("node-a", "account", "profile");
        let mut store = ReadingStore::default();
        assert_eq!(
            store.apply_batch(
                first.clone(),
                [
                    (article("z-key"), ReadingStatus::Hidden),
                    (article("a-key"), ReadingStatus::Read),
                ],
            ),
            2
        );
        store.set(second.clone(), article("m-key"), ReadingStatus::Saved);

        let export = store.export();
        assert_eq!(export.len(), 3);
        assert_eq!(export[0].scope, second);
        assert_eq!(export[0].article.as_str(), "m-key");
        assert_eq!(export[1].article.as_str(), "a-key");
        assert_eq!(export[2].article.as_str(), "z-key");
    }

    #[test]
    fn clearing_one_scope_preserves_another() {
        let first = scope("node", "account", "profile-a");
        let second = scope("node", "account", "profile-b");
        let article = article("article");
        let mut store = ReadingStore::default();
        store.apply_batch(first.clone(), [(article.clone(), ReadingStatus::Read)]);
        store.apply_batch(second.clone(), [(article.clone(), ReadingStatus::Hidden)]);
        assert_eq!(store.scope_len(&first), 1);
        assert_eq!(store.scope_len(&second), 1);
        assert!(store.clear_scope(&first));
        assert_eq!(store.scope_len(&first), 0);
        assert_eq!(store.status(&second, &article), ReadingStatus::Hidden);
    }

    #[test]
    fn saved_count_only_counts_saved_articles_in_the_requested_scope() {
        let first = scope("node-a", "account", "profile");
        let second = scope("node-b", "account", "profile");
        let mut store = ReadingStore::default();

        assert_eq!(store.saved_count(&first), 0);
        store.set(first.clone(), article("shared"), ReadingStatus::Saved);
        store.set(second.clone(), article("shared"), ReadingStatus::Hidden);
        store.set(first.clone(), article("read"), ReadingStatus::Read);

        assert_eq!(store.saved_count(&first), 1);
        assert_eq!(store.saved_count(&second), 0);
    }
}
