//! VNext domain experiment. Not wired to the existing desktop or databases.
//! The original reading store and Outbox remain untouched.

use std::fmt;

use sha2::{Digest, Sha256};
use url::Url;

pub mod feed;

const MAX_URL_BYTES: usize = 4096;
const URL_V1_DOMAIN: &[u8] = b"siftivra:article:url:v1\0";

/// The caller supplies the source's verified canonical URL, not a remote ID.
/// Parser normalization is deliberately conservative: no global aliasing of
/// subdomains, query parameters, fragments or trailing slashes.
#[derive(Clone, Eq, PartialEq)]
pub struct CanonicalArticleUrl(String);

impl fmt::Debug for CanonicalArticleUrl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("CanonicalArticleUrl(<redacted>)")
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidArticleUrl {
    Invalid,
    TooLong,
}

impl CanonicalArticleUrl {
    pub fn parse(raw: &str) -> Result<Self, InvalidArticleUrl> {
        if raw.len() > MAX_URL_BYTES {
            return Err(InvalidArticleUrl::TooLong);
        }
        let (scheme, remainder) = raw.split_once("://").ok_or(InvalidArticleUrl::Invalid)?;
        if !(scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
            || raw.contains('\\')
            || raw.chars().any(|ch| ch.is_control() || ch.is_whitespace())
        {
            return Err(InvalidArticleUrl::Invalid);
        }
        let authority = remainder.split(['/', '?', '#']).next().unwrap_or_default();
        if authority.is_empty() || authority.contains('@') {
            return Err(InvalidArticleUrl::Invalid);
        }
        let url = Url::parse(raw).map_err(|_| InvalidArticleUrl::Invalid)?;
        if url.host().is_none() || !url.username().is_empty() || url.password().is_some() {
            return Err(InvalidArticleUrl::Invalid);
        }
        let canonical: String = url.into();
        if canonical.len() > MAX_URL_BYTES {
            return Err(InvalidArticleUrl::TooLong);
        }
        Ok(Self(canonical))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn identity(&self) -> ArticleIdentity {
        let mut hash = Sha256::new();
        hash.update(URL_V1_DOMAIN);
        hash.update(self.0.as_bytes());
        ArticleIdentity {
            version: IdentityVersion::UrlV1,
            digest: hash.finalize().into(),
        }
    }
}

/// An independently typed version and fixed-size digest. This type is not
/// convertible from a legacy article ID. Persist version and digest in
/// distinct fields of a NEW store. Verify the canonical URL on digest matches.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum IdentityVersion {
    UrlV1 = 1,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ArticleIdentity {
    version: IdentityVersion,
    digest: [u8; 32],
}

impl ArticleIdentity {
    pub fn version(&self) -> IdentityVersion {
        self.version
    }

    pub fn digest(&self) -> &[u8; 32] {
        &self.digest
    }
}

/// Separate reader decisions: toggling one never implicitly alters another.
/// Times are explicit application inputs, not wall-clock reads from domain.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ReaderDecisions {
    pub read_at_ms: Option<u64>,
    pub saved_at_ms: Option<u64>,
    pub later_at_ms: Option<u64>,
    pub hidden_at_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadingDecision {
    Read(Option<u64>),
    Saved(Option<u64>),
    Later(Option<u64>),
    Hidden(Option<u64>),
}

impl ReaderDecisions {
    pub fn apply(&mut self, decision: ReadingDecision) {
        match decision {
            ReadingDecision::Read(value) => self.read_at_ms = value,
            ReadingDecision::Saved(value) => self.saved_at_ms = value,
            ReadingDecision::Later(value) => self.later_at_ms = value,
            ReadingDecision::Hidden(value) => self.hidden_at_ms = value,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn article(value: &str) -> CanonicalArticleUrl {
        CanonicalArticleUrl::parse(value).unwrap()
    }

    #[test]
    fn url_identity_is_independent_of_upstream_id() {
        let observations = [
            ("feed-id-1", "https://EXAMPLE.test:443/release"),
            ("history-id-7", "https://example.test/release"),
            ("event-id-3", "https://example.test/release"),
        ];
        let identities = observations.map(|(_, url)| article(url).identity());
        assert_eq!(identities[0], identities[1]);
        assert_eq!(identities[1], identities[2]);
        assert_eq!(identities[0].version(), IdentityVersion::UrlV1);
    }

    #[test]
    fn reused_upstream_id_cannot_transfer_state_between_distinct_urls() {
        let observations = [
            ("same-id", "https://example.test/first"),
            ("same-id", "https://example.test/second"),
        ];
        assert_ne!(
            article(observations[0].1).identity(),
            article(observations[1].1).identity()
        );
    }

    #[test]
    fn potentially_semantic_variations_remain_distinct() {
        let base = article("https://example.test/path");
        for variant in [
            "http://example.test/path",
            "https://www.example.test/path",
            "https://m.example.test/path",
            "https://example.test/path/",
            "https://example.test/path?source=one",
            "https://example.test/path#section",
            "https://example.test:8443/path",
        ] {
            assert_ne!(base.identity(), article(variant).identity(), "{variant}");
        }
    }

    #[test]
    fn invalid_and_oversize_urls_are_rejected() {
        for value in [
            "",
            "file:///tmp/article",
            "javascript:alert(1)",
            "https:///example.test/a",
            "https://user@example.test/a",
            "https://@example.test/a",
            "https://example.test/a b",
            "https://example.test/a\n",
            "https://example.test\\a",
            " https://example.test/a",
        ] {
            assert_eq!(
                CanonicalArticleUrl::parse(value),
                Err(InvalidArticleUrl::Invalid),
                "{value}"
            );
        }
        assert_eq!(
            CanonicalArticleUrl::parse(&format!(
                "https://example.test/{}",
                "a".repeat(MAX_URL_BYTES)
            )),
            Err(InvalidArticleUrl::TooLong)
        );
    }

    #[test]
    fn versioned_digest_has_a_fixed_vector_and_debug_redacts_url() {
        let identity = article("https://example.test/release").identity();
        assert_eq!(
            *identity.digest(),
            [
                0x8a, 0x77, 0x3d, 0x52, 0x7a, 0xb4, 0xc4, 0x00, 0x63, 0x4d, 0x48, 0x70, 0x06, 0x95,
                0xaa, 0x87, 0xf8, 0xab, 0x4d, 0x03, 0x29, 0x2e, 0x85, 0x04, 0x63, 0x42, 0x92, 0x44,
                0xf7, 0x93, 0x28, 0x45,
            ]
        );
        let sensitive = article("https://example.test/path?token=synthetic-test");
        assert_eq!(format!("{sensitive:?}"), "CanonicalArticleUrl(<redacted>)");
    }

    #[test]
    fn scopes_and_versioned_identity_are_independent_from_legacy_keys() {
        use crate::reading::{ArticleKey, ReadingScope};
        use std::collections::BTreeMap;
        let first = ReadingScope::new("node-a", "local", "default").unwrap();
        let second = ReadingScope::new("node-b", "local", "default").unwrap();
        let identity = article("https://example.test/one").identity();
        let other = article("https://example.test/two").identity();
        let legacy_id = ArticleKey::new("reused-id").unwrap();
        let legacy = BTreeMap::from([((first.clone(), legacy_id), "legacy state")]);
        let mut current = BTreeMap::new();
        current
            .entry((first.clone(), identity))
            .or_insert_with(ReaderDecisions::default)
            .apply(ReadingDecision::Saved(Some(9)));
        assert!(current.contains_key(&(first.clone(), identity)));
        assert!(!current.contains_key(&(first, other)));
        assert!(!current.contains_key(&(second, identity)));
        assert_eq!(legacy.len(), 1);
    }

    #[test]
    fn reading_decisions_are_independent_and_idempotent() {
        let mut state = ReaderDecisions::default();
        state.apply(ReadingDecision::Read(Some(10)));
        state.apply(ReadingDecision::Saved(Some(11)));
        state.apply(ReadingDecision::Later(Some(12)));
        state.apply(ReadingDecision::Hidden(Some(13)));
        state.apply(ReadingDecision::Saved(None));
        state.apply(ReadingDecision::Saved(None));
        assert_eq!(
            state,
            ReaderDecisions {
                read_at_ms: Some(10),
                saved_at_ms: None,
                later_at_ms: Some(12),
                hidden_at_ms: Some(13)
            }
        );
    }
}
