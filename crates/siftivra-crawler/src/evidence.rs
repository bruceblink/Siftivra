//! A bounded, in-memory acquisition policy. Each owner creates a separate
//! pool per profile, topic and evaluation window. No networking or approval.
use crate::{
    CrawlLease, CrawlerEndpoint, CrawlerScheduler, RegistryError, SchedulerError, SourceRegistry,
};
use std::collections::BTreeMap;

const MAX_SOURCES: usize = 128;
const MAX_REVIEWS: usize = 512;
const EXPLORE_EVERY: u64 = 5;

/// A trusted external adjudication, not a vote by an article, user click or model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReviewOutcome {
    Confirmed,
    Contradicted,
    Unresolved,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReviewError {
    Registry(RegistryError),
    DuplicateSource,
    UnknownSource,
    Capacity,
    Conflict,
    Stale,
}

/// The observed sample is conditional on review; it is not a truth score.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Estimate {
    pub confirmed: u32,
    pub contradicted: u32,
}

impl Estimate {
    pub fn trials(self) -> u64 {
        u64::from(self.confirmed) + u64::from(self.contradicted)
    }

    /// Beta(2, 2) prior, one Bernoulli outcome per resolved event.
    pub fn mean(self) -> f64 {
        (2.0 + f64::from(self.confirmed)) / (4.0 + self.trials() as f64)
    }
}

struct Member {
    endpoint: CrawlerEndpoint,
    policy_revision: u64,
    last_pick: u64,
    reviews: BTreeMap<u64, (u64, ReviewOutcome)>,
}

impl Member {
    fn estimate(&self) -> Estimate {
        let mut estimate = Estimate::default();
        for (_, verdict) in self.reviews.values() {
            match verdict {
                ReviewOutcome::Confirmed => estimate.confirmed += 1,
                ReviewOutcome::Contradicted => estimate.contradicted += 1,
                ReviewOutcome::Unresolved => {}
            }
        }
        estimate
    }
}

/// Single representative endpoint per source, so adding mirrors does not
/// multiply that source's allocation. Rebuild on policy or scope changes.
#[derive(Default)]
pub struct SourcePool {
    members: BTreeMap<String, Member>,
    picks: u64,
}

impl SourcePool {
    pub fn include(
        &mut self,
        registry: &SourceRegistry,
        source: &str,
        endpoint: &str,
        now: u64,
    ) -> Result<(), ReviewError> {
        let endpoint = registry
            .endpoint_for_schedule(source, endpoint, now)
            .map_err(ReviewError::Registry)?;
        if self.members.contains_key(source) {
            return Err(ReviewError::DuplicateSource);
        }
        if self.members.len() >= MAX_SOURCES {
            return Err(ReviewError::Capacity);
        }
        let policy_revision = registry
            .source(source)
            .ok_or(ReviewError::UnknownSource)?
            .policy_revision();
        self.members.insert(
            source.to_owned(),
            Member {
                endpoint,
                policy_revision,
                last_pick: 0,
                reviews: BTreeMap::new(),
            },
        );
        Ok(())
    }

    /// The caller supplies a stable event key, shared by all its reprints.
    /// Keep withdrawals as tombstones so replay cannot resurrect old evidence.
    pub fn review(
        &mut self,
        source: &str,
        event: u64,
        revision: u64,
        outcome: ReviewOutcome,
    ) -> Result<bool, ReviewError> {
        let member = self
            .members
            .get_mut(source)
            .ok_or(ReviewError::UnknownSource)?;
        if let Some(&(version, old)) = member.reviews.get(&event) {
            if revision < version {
                return Err(ReviewError::Stale);
            }
            if revision == version {
                return if outcome == old {
                    Ok(false)
                } else {
                    Err(ReviewError::Conflict)
                };
            }
        } else if member.reviews.len() >= MAX_REVIEWS {
            return Err(ReviewError::Capacity);
        }
        member.reviews.insert(event, (revision, outcome));
        Ok(true)
    }

    pub fn estimate(&self, source: &str) -> Option<Estimate> {
        self.members.get(source).map(Member::estimate)
    }

    /// Reserve at most one normal scheduler lease. Every fifth successful
    /// reservation prefers the least recently selected eligible source.
    /// The caller must still finish or cancel the lease on this scheduler.
    pub fn start_next(
        &mut self,
        scheduler: &mut CrawlerScheduler,
        registry: &SourceRegistry,
        now: u64,
    ) -> Result<Option<CrawlLease>, SchedulerError> {
        let next = self
            .picks
            .checked_add(1)
            .ok_or(SchedulerError::GenerationOverflow)?;
        let explore = next.is_multiple_of(EXPLORE_EVERY);
        let mut order: Vec<_> = self
            .members
            .values_mut()
            .map(|m| {
                let score = if explore { 0.0 } else { m.estimate().mean() };
                (score, m)
            })
            .collect();
        order.sort_by(|(a, x), (b, y)| {
            b.total_cmp(a)
                .then_with(|| x.last_pick.cmp(&y.last_pick))
                .then_with(|| x.endpoint.source_id.cmp(&y.endpoint.source_id))
        });
        for (_, member) in order {
            let source = &member.endpoint.source_id;
            let endpoint = &member.endpoint.endpoint_id;
            if registry.source(source).map(|s| s.policy_revision()) != Some(member.policy_revision)
                || registry
                    .endpoint_for_schedule(source, endpoint, now)
                    .as_ref()
                    != Ok(&member.endpoint)
            {
                continue;
            }
            match scheduler.try_start(registry, source, endpoint, now) {
                Ok(lease) => {
                    member.last_pick = next;
                    self.picks = next;
                    return Ok(Some(lease));
                }
                Err(SchedulerError::InFlight | SchedulerError::NotDue { .. }) => continue,
                Err(error) => return Err(error),
            }
        }
        Ok(None)
    }
}
