//! Scoped in-memory cache policy for S2.
//!
//! This module owns cache scope isolation and freshness decisions. It does not
//! persist data, perform I/O, or claim cross-process snapshot consistency.

use std::collections::BTreeMap;

pub const DEFAULT_FRESH_FOR_MS: u64 = 7 * 24 * 60 * 60 * 1_000;
pub const DEFAULT_RELOAD_AFTER_MS: u64 = 30 * 60 * 1_000;
pub const DEFAULT_FUTURE_SKEW_MS: u64 = 60 * 1_000;

/// All fields participate in cache identity. A value from one node, account,
/// API scope, or query must never be read through another scope.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct CacheScope {
    node_scope: String,
    api_scope: String,
    account_scope: String,
    query_fingerprint: String,
}

impl CacheScope {
    pub fn new(
        node_scope: impl Into<String>,
        api_scope: impl Into<String>,
        account_scope: impl Into<String>,
        query_fingerprint: impl Into<String>,
    ) -> Self {
        Self {
            node_scope: node_scope.into(),
            api_scope: api_scope.into(),
            account_scope: account_scope.into(),
            query_fingerprint: query_fingerprint.into(),
        }
    }

    pub fn node_scope(&self) -> &str {
        &self.node_scope
    }

    pub fn api_scope(&self) -> &str {
        &self.api_scope
    }

    pub fn account_scope(&self) -> &str {
        &self.account_scope
    }

    pub fn query_fingerprint(&self) -> &str {
        &self.query_fingerprint
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CachePolicy {
    fresh_for_ms: u64,
    reload_after_ms: u64,
    future_skew_ms: u64,
}

impl Default for CachePolicy {
    fn default() -> Self {
        Self {
            fresh_for_ms: DEFAULT_FRESH_FOR_MS,
            reload_after_ms: DEFAULT_RELOAD_AFTER_MS,
            future_skew_ms: DEFAULT_FUTURE_SKEW_MS,
        }
    }
}

impl CachePolicy {
    pub const fn new(fresh_for_ms: u64, reload_after_ms: u64, future_skew_ms: u64) -> Self {
        Self {
            fresh_for_ms,
            reload_after_ms,
            future_skew_ms,
        }
    }

    pub const fn fresh_for_ms(self) -> u64 {
        self.fresh_for_ms
    }

    pub const fn reload_after_ms(self) -> u64 {
        self.reload_after_ms
    }

    pub const fn future_skew_ms(self) -> u64 {
        self.future_skew_ms
    }

    pub fn classify(
        self,
        now_ms: i64,
        fetched_at_ms: i64,
    ) -> Result<CacheObservation, CacheTimeError> {
        if now_ms < 0 || fetched_at_ms < 0 {
            return Err(CacheTimeError::NegativeTimestamp {
                now_ms,
                fetched_at_ms,
            });
        }

        let now = i128::from(now_ms);
        let fetched_at = i128::from(fetched_at_ms);
        if fetched_at > now {
            let future_ms = (fetched_at - now) as u128;
            return Ok(if future_ms > u128::from(self.future_skew_ms) {
                CacheObservation {
                    freshness: CacheFreshness::Invalid,
                    age_ms: 0,
                    should_reload: true,
                }
            } else {
                CacheObservation {
                    freshness: CacheFreshness::Fresh,
                    age_ms: 0,
                    should_reload: false,
                }
            });
        }

        let age_ms = (now - fetched_at) as u128;
        let freshness = if age_ms <= u128::from(self.fresh_for_ms) {
            CacheFreshness::Fresh
        } else {
            CacheFreshness::Stale
        };
        Ok(CacheObservation {
            freshness,
            age_ms,
            should_reload: age_ms >= u128::from(self.reload_after_ms),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CacheFreshness {
    Fresh,
    Stale,
    Invalid,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CacheObservation {
    pub freshness: CacheFreshness,
    pub age_ms: u128,
    pub should_reload: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CacheTimeError {
    NegativeTimestamp { now_ms: i64, fetched_at_ms: i64 },
}

#[derive(Debug, Eq, PartialEq)]
pub enum CacheUpdate<T> {
    Complete { value: T, fetched_at_ms: i64 },
    Empty { value: T, fetched_at_ms: i64 },
    Partial,
    Failure,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CacheApplyOutcome {
    Replaced,
    Retained,
    Rejected,
}

#[derive(Debug)]
struct CacheRecord<T> {
    value: T,
    fetched_at_ms: i64,
}

/// An in-memory cache keyed by the complete [`CacheScope`]. Persistence and
/// cross-process recovery are intentionally outside this S2 pre-layer.
#[derive(Debug)]
pub struct CacheStore<T> {
    policy: CachePolicy,
    entries: BTreeMap<CacheScope, CacheRecord<T>>,
}

impl<T> Default for CacheStore<T> {
    fn default() -> Self {
        Self::new(CachePolicy::default())
    }
}

impl<T> CacheStore<T> {
    pub fn new(policy: CachePolicy) -> Self {
        Self {
            policy,
            entries: BTreeMap::new(),
        }
    }

    pub const fn policy(&self) -> CachePolicy {
        self.policy
    }

    pub fn apply(&mut self, scope: CacheScope, update: CacheUpdate<T>) -> CacheApplyOutcome {
        let (value, fetched_at_ms) = match update {
            CacheUpdate::Complete {
                value,
                fetched_at_ms,
            }
            | CacheUpdate::Empty {
                value,
                fetched_at_ms,
            } if fetched_at_ms >= 0 => (value, fetched_at_ms),
            CacheUpdate::Complete { .. } | CacheUpdate::Empty { .. } => {
                return CacheApplyOutcome::Rejected;
            }
            CacheUpdate::Partial | CacheUpdate::Failure => return CacheApplyOutcome::Retained,
        };
        self.entries.insert(
            scope,
            CacheRecord {
                value,
                fetched_at_ms,
            },
        );
        CacheApplyOutcome::Replaced
    }

    pub fn lookup(
        &self,
        scope: &CacheScope,
        now_ms: i64,
    ) -> Result<Option<CacheView<'_, T>>, CacheTimeError> {
        let Some(record) = self.entries.get(scope) else {
            return Ok(None);
        };
        let observation = self.policy.classify(now_ms, record.fetched_at_ms)?;
        Ok(Some(CacheView {
            value: &record.value,
            fetched_at_ms: record.fetched_at_ms,
            observation,
        }))
    }

    pub fn remove(&mut self, scope: &CacheScope) -> bool {
        self.entries.remove(scope).is_some()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug)]
pub struct CacheView<'a, T> {
    pub value: &'a T,
    pub fetched_at_ms: i64,
    pub observation: CacheObservation,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(node: &str, query: &str) -> CacheScope {
        CacheScope::new(node, "v1", "profile-a", query)
    }

    #[test]
    fn default_policy_marks_fresh_and_reload_thresholds() {
        let policy = CachePolicy::default();
        let fresh = policy.classify(3_600_000, 0).unwrap();
        assert_eq!(fresh.freshness, CacheFreshness::Fresh);
        assert!(fresh.should_reload);

        let stale = policy.classify(DEFAULT_FRESH_FOR_MS as i64 + 1, 0).unwrap();
        assert_eq!(stale.freshness, CacheFreshness::Stale);
        assert!(stale.should_reload);
    }

    #[test]
    fn future_timestamps_allow_small_skew_and_reject_large_skew() {
        let policy = CachePolicy::default();
        assert_eq!(
            policy.classify(1_000, 1_000 + DEFAULT_FUTURE_SKEW_MS as i64),
            Ok(CacheObservation {
                freshness: CacheFreshness::Fresh,
                age_ms: 0,
                should_reload: false,
            })
        );
        assert_eq!(
            policy.classify(1_000, 1_000 + DEFAULT_FUTURE_SKEW_MS as i64 + 1),
            Ok(CacheObservation {
                freshness: CacheFreshness::Invalid,
                age_ms: 0,
                should_reload: true,
            })
        );
        assert_eq!(
            policy.classify(-1, 0),
            Err(CacheTimeError::NegativeTimestamp {
                now_ms: -1,
                fetched_at_ms: 0,
            })
        );
    }

    #[test]
    fn clock_rollback_marks_a_retained_snapshot_invalid_until_time_recovers() {
        let policy = CachePolicy::default();
        let fetched_at_ms = 10_000_000_i64;
        let key = scope("node", "feed");
        let mut store = CacheStore::new(policy);
        assert_eq!(
            store.apply(
                key.clone(),
                CacheUpdate::Complete {
                    value: vec!["complete-feed"],
                    fetched_at_ms,
                },
            ),
            CacheApplyOutcome::Replaced
        );

        let before_rollback = store
            .lookup(&key, fetched_at_ms + 1_000)
            .unwrap()
            .expect("complete snapshot remains cached");
        assert_eq!(before_rollback.value, &["complete-feed"]);
        assert_eq!(before_rollback.observation.freshness, CacheFreshness::Fresh);

        for rolled_back_now in [
            fetched_at_ms - policy.future_skew_ms() as i64 - 1,
            fetched_at_ms - 5 * policy.future_skew_ms() as i64,
        ] {
            let invalid = store
                .lookup(&key, rolled_back_now)
                .unwrap()
                .expect("clock rollback does not delete cached data");
            assert_eq!(invalid.value, &["complete-feed"]);
            assert_eq!(invalid.fetched_at_ms, fetched_at_ms);
            assert_eq!(invalid.observation.freshness, CacheFreshness::Invalid);
            assert!(invalid.observation.should_reload);
        }

        let recovered = store
            .lookup(&key, fetched_at_ms - policy.future_skew_ms() as i64)
            .unwrap()
            .expect("snapshot stays cached while the clock recovers");
        assert_eq!(recovered.value, &["complete-feed"]);
        assert_eq!(recovered.observation.freshness, CacheFreshness::Fresh);
        assert_eq!(
            store
                .lookup(&key, fetched_at_ms + policy.fresh_for_ms() as i64 + 1)
                .unwrap()
                .expect("snapshot is available after clock recovery")
                .observation
                .freshness,
            CacheFreshness::Stale
        );
    }

    #[test]
    fn scopes_are_isolated_and_remove_only_one_scope() {
        let mut store = CacheStore::default();
        let first = scope("node-a", "feed");
        let second = scope("node-b", "feed");
        assert_eq!(
            store.apply(
                first.clone(),
                CacheUpdate::Complete {
                    value: "a",
                    fetched_at_ms: 0,
                },
            ),
            CacheApplyOutcome::Replaced
        );
        store.apply(
            second.clone(),
            CacheUpdate::Complete {
                value: "b",
                fetched_at_ms: 0,
            },
        );
        assert_eq!(store.lookup(&first, 1).unwrap().unwrap().value, &"a");
        assert_eq!(store.lookup(&second, 1).unwrap().unwrap().value, &"b");
        assert!(store.remove(&first));
        assert!(store.lookup(&first, 1).unwrap().is_none());
        assert_eq!(store.lookup(&second, 1).unwrap().unwrap().value, &"b");
    }

    #[test]
    fn partial_and_failure_retain_complete_value_and_empty_replaces() {
        let mut store = CacheStore::default();
        let key = scope("node", "feed");
        store.apply(
            key.clone(),
            CacheUpdate::Complete {
                value: vec![1, 2],
                fetched_at_ms: 10,
            },
        );
        assert_eq!(
            store.apply(key.clone(), CacheUpdate::Partial),
            CacheApplyOutcome::Retained
        );
        assert_eq!(
            store.apply(key.clone(), CacheUpdate::Failure),
            CacheApplyOutcome::Retained
        );
        assert_eq!(store.lookup(&key, 10).unwrap().unwrap().value, &vec![1, 2]);
        assert_eq!(
            store.apply(
                key.clone(),
                CacheUpdate::Empty {
                    value: Vec::<i32>::new(),
                    fetched_at_ms: 20,
                },
            ),
            CacheApplyOutcome::Replaced
        );
        assert!(store.lookup(&key, 20).unwrap().unwrap().value.is_empty());
    }

    #[test]
    fn invalid_timestamp_does_not_replace_existing_value() {
        let mut store = CacheStore::default();
        let key = scope("node", "feed");
        store.apply(
            key.clone(),
            CacheUpdate::Complete {
                value: 1,
                fetched_at_ms: 10,
            },
        );
        assert_eq!(
            store.apply(
                key.clone(),
                CacheUpdate::Complete {
                    value: 2,
                    fetched_at_ms: -1,
                },
            ),
            CacheApplyOutcome::Rejected
        );
        assert_eq!(store.lookup(&key, 10).unwrap().unwrap().value, &1);
    }

    #[test]
    fn large_integer_timestamps_do_not_overflow() {
        let policy = CachePolicy::default();
        let observation = policy.classify(i64::MAX, 0).unwrap();
        assert_eq!(observation.freshness, CacheFreshness::Stale);
        assert!(observation.should_reload);
        assert_eq!(observation.age_ms, i64::MAX as u128);
    }
}
