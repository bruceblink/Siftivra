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

const MAX_PROFILE_BYTES: usize = 512 * 1024;
const INVALID: &str = "Invalid feed choices";

/// Only decode from the matching private profile, never from imported data.
#[derive(Clone, Serialize)]
pub struct FeedChoices {
    schema_version: u8,
    scope: String,
    choices: Vec<FeedChoice>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    schema_version: u8,
    scope: String,
    choices: Vec<FeedChoice>,
}

impl FeedChoices {
    pub fn empty(scope: &str) -> Result<Self, &'static str> {
        if scope.trim().is_empty() || scope.len() > MAX_PROFILE_BYTES {
            return Err(INVALID);
        }
        Ok(Self {
            schema_version: 1,
            scope: scope.into(),
            choices: vec![],
        })
    }

    pub fn decode(bytes: &[u8], scope: &str) -> Result<Self, &'static str> {
        if bytes.len() > MAX_PROFILE_BYTES {
            return Err(INVALID);
        }
        let stored: Stored = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        if stored.schema_version != 1 || stored.scope != scope {
            return Err(INVALID);
        }
        let mut profile = Self::empty(scope)?;
        let mut seen = std::collections::BTreeSet::new();
        for item in &stored.choices {
            if item.scope != scope || !seen.insert((&item.source, &item.endpoint)) {
                return Err(INVALID);
            }
        }
        profile.choices = stored.choices;
        Ok(profile)
    }

    /// Restore into this profile's freshly loaded catalog. Return the number
    /// left inactive; keep those entries for explicit review, never schedule them here.
    #[must_use]
    pub fn restore(&self, registry: &mut SourceRegistry, now: u64) -> usize {
        self.choices
            .iter()
            .filter(|item| !item.restore(registry, &self.scope, now))
            .count()
    }

    /// Call only inside the matching preview confirmation callback on a worker.
    /// Keep the previous in-memory version until the private file is replaced.
    pub fn save(
        &mut self,
        choice: FeedChoice,
        write: impl FnOnce(Vec<u8>) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        if choice.scope != self.scope {
            return Err(INVALID);
        }
        let mut next = self.clone();
        if let Some(old) = next
            .choices
            .iter_mut()
            .find(|c| c.source == choice.source && c.endpoint == choice.endpoint)
        {
            if *old == choice {
                return Ok(());
            }
            *old = choice;
        } else {
            next.choices.push(choice);
        }
        let bytes = serde_json::to_vec(&next).map_err(|_| INVALID)?;
        if bytes.len() > MAX_PROFILE_BYTES {
            return Err(INVALID);
        }
        write(bytes)?;
        *self = next;
        Ok(())
    }
}
