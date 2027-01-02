//! An isolated profile choice, never a source of network policy.
use crate::{CrawlerSourceKind, SourceRegistry, SubscriptionState};
use serde::{Deserialize, Serialize};

/// Store only in a private, size-bounded profile. The address is not for logging.
/// Deserialization alone does not authorize access or register a source.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeedChoice {
    scope: String,
    source: String,
    endpoint: String,
    address: String,
    revision: u64,
    format: String,
}

impl FeedChoice {
    /// Stage from the current IDs and exact input address; persist only in the
    /// save callback. This does not itself confirm or fetch a feed.
    pub fn capture(
        registry: &SourceRegistry,
        scope: &str,
        source: &str,
        endpoint: &str,
        address: &str,
        now: u64,
    ) -> Option<Self> {
        if scope.trim().is_empty() {
            return None;
        }
        let target = registry.preview_target(address, now)?;
        if target.source_id() != source || target.endpoint_id() != endpoint {
            return None;
        }
        let format = match target.kind() {
            CrawlerSourceKind::Rss => "rss",
            CrawlerSourceKind::Atom => "atom",
            _ => return None,
        };
        Some(Self {
            scope: scope.into(),
            source: source.into(),
            endpoint: endpoint.into(),
            address: address.into(),
            revision: registry.source(source)?.policy_revision(),
            format: format.into(),
        })
    }

    /// Restore into the selected profile at startup only. A stale or ambiguous
    /// choice requires a new preview; never override a later explicit opt-out.
    #[must_use]
    pub fn restore(&self, registry: &mut SourceRegistry, scope: &str, now: u64) -> bool {
        if registry.subscription_state(&self.source, &self.endpoint)
            == Some(SubscriptionState::OptedOut)
            || Self::capture(
                registry,
                scope,
                &self.source,
                &self.endpoint,
                &self.address,
                now,
            )
            .as_ref()
                != Some(self)
        {
            return false;
        }
        registry.opt_in(&self.source, &self.endpoint, now).is_ok()
    }
}
