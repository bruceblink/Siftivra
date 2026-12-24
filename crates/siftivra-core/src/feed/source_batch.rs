use super::{
    ApplyOutcome, MAX_BATCH_ITEMS, MAX_SOURCE_ITEMS, Reducer, Scope, Snapshot, SourceResult,
    SourceStatus, canonicalize_item, reduce_items,
};

const MAX_BATCH_SOURCES: usize = 100;
const MAX_SOURCE_BATCH_ITEMS: usize = MAX_BATCH_SOURCES * MAX_SOURCE_ITEMS;

impl Reducer {
    pub fn apply<S>(&mut self, scope: S, result: SourceResult) -> ApplyOutcome
    where
        S: Into<Scope>,
    {
        self.apply_batch(scope, std::iter::once(result))
    }

    pub fn apply_batch<S, I>(&mut self, scope: S, results: I) -> ApplyOutcome
    where
        S: Into<Scope>,
        I: IntoIterator<Item = SourceResult>,
    {
        self.apply_limited_batch(scope, results, MAX_BATCH_ITEMS, None)
    }

    /// Applies one bounded response containing at most 100 sources and 30 rows
    /// per source. The snapshot changes only after all rows have been checked.
    pub fn apply_source_batch<S, I>(&mut self, scope: S, results: I) -> ApplyOutcome
    where
        S: Into<Scope>,
        I: IntoIterator<Item = SourceResult>,
    {
        self.apply_limited_batch(
            scope,
            results,
            MAX_SOURCE_BATCH_ITEMS,
            Some(MAX_BATCH_SOURCES),
        )
    }

    fn apply_limited_batch<S, I>(
        &mut self,
        scope: S,
        results: I,
        max_items: usize,
        max_sources: Option<usize>,
    ) -> ApplyOutcome
    where
        S: Into<Scope>,
        I: IntoIterator<Item = SourceResult>,
    {
        let scope = scope.into();
        let results: Vec<SourceResult> = results
            .into_iter()
            .take(max_sources.map_or(usize::MAX, |limit| limit + 1))
            .collect();
        if max_sources.is_some_and(|limit| results.len() > limit) {
            return ApplyOutcome::Rejected;
        }
        let total_items = results
            .iter()
            .map(|result| result.items.len())
            .sum::<usize>();
        if total_items > max_items
            || results
                .iter()
                .any(|result| result.items.len() > MAX_SOURCE_ITEMS)
        {
            return ApplyOutcome::Rejected;
        }
        if results.is_empty()
            || results.iter().any(|result| {
                matches!(result.status, SourceStatus::Partial | SourceStatus::Failure)
            })
        {
            return ApplyOutcome::Retained;
        }

        let mut items = Vec::new();
        let mut invalid_count = 0;
        for result in results {
            if matches!(result.status, SourceStatus::Empty) {
                if !result.items.is_empty() {
                    return ApplyOutcome::Rejected;
                }
                continue;
            }
            for item in result.items {
                match canonicalize_item(item) {
                    Some(item) => items.push(item),
                    None => invalid_count += 1,
                }
            }
        }
        if items.is_empty() && invalid_count > 0 {
            return ApplyOutcome::Rejected;
        }

        let snapshot = Snapshot {
            scope: scope.clone(),
            items: reduce_items(items),
        };
        self.snapshots.insert(scope, snapshot);
        ApplyOutcome::Applied
    }

    pub fn snapshot<S>(&self, scope: S) -> Option<&Snapshot>
    where
        S: Into<Scope>,
    {
        self.snapshots.get(&scope.into())
    }

    pub fn clear<S>(&mut self, scope: S) -> bool
    where
        S: Into<Scope>,
    {
        self.snapshots.remove(&scope.into()).is_some()
    }
}
