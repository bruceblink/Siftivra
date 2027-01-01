//! Reviewed, directed links over a frozen grouping. A link is supplied by a
//! reviewer, with a traceable passage and rule version. Similarity and arrival
//! order never establish a relationship or its direction.
use super::{Grouping, PassageId};
use crate::local_filter::MAX_PASSAGES;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_RELATIONS: usize = 4096;

/// Direction is always from the new statement to the cited prior statement.
/// The first three kinds link distinct events. The last two address versions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelationKind {
    Response,
    Implementation,
    FollowUp,
    Correction,
    Withdrawal,
}

impl RelationKind {
    fn is_revision(self) -> bool {
        matches!(self, Self::Correction | Self::Withdrawal)
    }
}

/// An explicitly reviewed link. `evidence` locates the supporting passage,
/// and `observed_ms` records when this review became known. The type itself
/// denotes reviewed status. It never changes the referenced original versions.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReviewedRelation {
    pub from: PassageId,
    pub to: PassageId,
    pub evidence: PassageId,
    pub observed_ms: u64,
    pub kind: RelationKind,
    pub rule_version: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RelationError {
    TooMany,
    InvalidReference,
    InvalidRuleVersion,
    InvalidVersion,
    NotVisible,
    SelfReference,
    SameGroup,
    Cycle,
}

/// Resolve only reviews visible at the grouping's cutoff. Each endpoint and
/// evidence passage must belong to the snapshot and be known by review time.
/// Exact duplicates are idempotent. Errors return no partial graph.
pub fn resolve_relations(
    grouping: &Grouping,
    relations: &[ReviewedRelation],
) -> Result<Vec<ReviewedRelation>, RelationError> {
    if relations.len() > MAX_RELATIONS {
        return Err(RelationError::TooMany);
    }
    let membership = membership(grouping)?;
    let visible = relations
        .iter()
        .filter(|r| r.observed_ms <= grouping.as_of_ms)
        .collect::<BTreeSet<_>>();
    let mut passage_edges = BTreeSet::new();
    let mut group_edges = BTreeSet::new();
    for relation in &visible {
        validate_relation(
            relation,
            grouping,
            &membership,
            &mut passage_edges,
            &mut group_edges,
        )?;
    }
    if has_cycle(&passage_edges) || has_cycle(&group_edges) {
        return Err(RelationError::Cycle);
    }
    Ok(visible.into_iter().cloned().collect())
}

/// A public grouping can be constructed directly. Reject inconsistent snapshots
/// before interpreting a relation, including duplicate membership and orphan
/// timestamps. Map passage identities to stable group indexes for cycle checks.
pub(super) fn membership(
    grouping: &Grouping,
) -> Result<BTreeMap<&PassageId, usize>, RelationError> {
    if grouping.groups.len() > MAX_PASSAGES
        || grouping.first_seen.len() > MAX_PASSAGES
        || grouping
            .groups
            .iter()
            .fold(0_usize, |n, group| n.saturating_add(group.members.len()))
            > MAX_PASSAGES
    {
        return Err(RelationError::TooMany);
    }
    let mut membership = BTreeMap::new();
    for (index, group) in grouping.groups.iter().enumerate() {
        if group.members.is_empty() {
            return Err(RelationError::InvalidReference);
        }
        for passage in &group.members {
            if passage.source == 0
                || passage.version == 0
                || passage.start >= passage.end
                || membership.insert(passage, index).is_some()
                || !grouping.first_seen.contains_key(passage)
            {
                return Err(RelationError::InvalidReference);
            }
        }
    }
    if membership.len() != grouping.first_seen.len()
        || grouping
            .first_seen
            .values()
            .any(|&time| time > grouping.as_of_ms)
    {
        return Err(RelationError::InvalidReference);
    }
    Ok(membership)
}

fn validate_relation<'a>(
    relation: &'a ReviewedRelation,
    grouping: &Grouping,
    membership: &BTreeMap<&PassageId, usize>,
    passage_edges: &mut BTreeSet<(&'a PassageId, &'a PassageId)>,
    group_edges: &mut BTreeSet<(usize, usize)>,
) -> Result<(), RelationError> {
    if relation.rule_version == 0 {
        return Err(RelationError::InvalidRuleVersion);
    }
    if relation.from == relation.to {
        return Err(RelationError::SelfReference);
    }
    for passage in [&relation.from, &relation.to, &relation.evidence] {
        let first_seen = grouping
            .first_seen
            .get(passage)
            .ok_or(RelationError::InvalidReference)?;
        if *first_seen > relation.observed_ms {
            return Err(RelationError::NotVisible);
        }
    }
    if relation.kind.is_revision()
        && relation.from.source == relation.to.source
        && relation.from.url == relation.to.url
        && relation.from.version <= relation.to.version
    {
        return Err(RelationError::InvalidVersion);
    }
    let from = *membership
        .get(&relation.from)
        .ok_or(RelationError::InvalidReference)?;
    let to = *membership
        .get(&relation.to)
        .ok_or(RelationError::InvalidReference)?;
    if from == to && !relation.kind.is_revision() {
        return Err(RelationError::SameGroup);
    }
    passage_edges.insert((&relation.from, &relation.to));
    if from != to {
        group_edges.insert((from, to));
    }
    Ok(())
}

/// Kahn's algorithm checks all kinds together. Projecting cross-group edges
/// catches cycles introduced by grouping even when passage edges are acyclic.
fn has_cycle<T: Ord + Copy>(edges: &BTreeSet<(T, T)>) -> bool {
    let mut incoming = BTreeMap::<T, usize>::new();
    let mut outgoing = BTreeMap::<T, Vec<T>>::new();
    for &(from, to) in edges {
        incoming.entry(from).or_default();
        *incoming.entry(to).or_default() += 1;
        outgoing.entry(from).or_default().push(to);
    }
    let mut ready = incoming
        .iter()
        .filter_map(|(&node, &count)| (count == 0).then_some(node))
        .collect::<Vec<_>>();
    let mut visited = 0;
    while let Some(node) = ready.pop() {
        visited += 1;
        for &next in outgoing.get(&node).into_iter().flatten() {
            let count = incoming.get_mut(&next).expect("edge target exists");
            *count -= 1;
            if *count == 0 {
                ready.push(next);
            }
        }
    }
    visited != incoming.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event_groups::Group;
    use crate::vnext::CanonicalArticleUrl;

    fn passage(article: u32, version: u32, start: usize) -> PassageId {
        PassageId {
            source: article,
            url: CanonicalArticleUrl::parse(&format!("https://example.test/{article}")).unwrap(),
            version,
            start,
            end: start + 1,
        }
    }

    fn grouping(groups: Vec<Vec<PassageId>>) -> Grouping {
        let first_seen = groups.iter().flatten().cloned().map(|p| (p, 10)).collect();
        Grouping {
            as_of_ms: 30,
            groups: groups
                .into_iter()
                .map(|members| Group { members })
                .collect(),
            first_seen,
        }
    }

    fn link(from: &PassageId, to: &PassageId, kind: RelationKind) -> ReviewedRelation {
        ReviewedRelation {
            from: from.clone(),
            to: to.clone(),
            evidence: from.clone(),
            observed_ms: 20,
            kind,
            rule_version: 1,
        }
    }

    #[test]
    fn replay_keeps_review_direction_and_provenance_without_arrival_order_inference() {
        let a = passage(1, 1, 0);
        let b = passage(2, 1, 0);
        let mut snapshot = grouping(vec![vec![a.clone()], vec![b.clone()]]);
        // The cited article can be discovered later than the citing article.
        snapshot.first_seen.insert(a.clone(), 15);
        let review = link(&b, &a, RelationKind::Response);
        let mut future = link(&a, &b, RelationKind::FollowUp);
        future.observed_ms = 31;
        let input = vec![future, review.clone(), review.clone()];
        assert_eq!(resolve_relations(&snapshot, &input), Ok(vec![review]));
    }

    #[test]
    fn requires_visible_evidence_and_existing_endpoints() {
        let a = passage(1, 1, 0);
        let b = passage(2, 1, 0);
        let c = passage(3, 1, 0);
        let mut snapshot = grouping(vec![vec![a.clone()], vec![b.clone()], vec![c.clone()]]);
        let mut review = link(&a, &b, RelationKind::Implementation);
        review.evidence = c.clone();
        snapshot.first_seen.insert(c, 21);
        assert_eq!(
            resolve_relations(&snapshot, &[review.clone()]),
            Err(RelationError::NotVisible)
        );
        review.evidence = passage(4, 1, 0);
        assert_eq!(
            resolve_relations(&snapshot, &[review]),
            Err(RelationError::InvalidReference)
        );
    }

    #[test]
    fn rejects_self_and_followup_within_group_but_preserves_revision_versions() {
        let old = passage(1, 1, 0);
        let new = passage(1, 2, 0);
        let snapshot = grouping(vec![vec![old.clone(), new.clone()]]);
        let correction = link(&new, &old, RelationKind::Correction);
        assert_eq!(
            resolve_relations(&snapshot, std::slice::from_ref(&correction)),
            Ok(vec![correction])
        );
        assert_eq!(
            resolve_relations(&snapshot, &[link(&old, &new, RelationKind::Withdrawal)]),
            Err(RelationError::InvalidVersion)
        );
        assert_eq!(
            resolve_relations(&snapshot, &[link(&new, &old, RelationKind::FollowUp)]),
            Err(RelationError::SameGroup)
        );
        assert_eq!(
            resolve_relations(&snapshot, &[link(&old, &old, RelationKind::Correction)]),
            Err(RelationError::SelfReference)
        );
    }

    #[test]
    fn detects_mixed_cycles_in_passages_and_after_grouping() {
        let a = passage(1, 1, 0);
        let b = passage(2, 1, 0);
        let c = passage(3, 1, 0);
        let separate = grouping(vec![vec![a.clone()], vec![b.clone()], vec![c.clone()]]);
        let cycle = vec![
            link(&a, &b, RelationKind::Response),
            link(&b, &c, RelationKind::Correction),
            link(&c, &a, RelationKind::Withdrawal),
        ];
        assert_eq!(
            resolve_relations(&separate, &cycle),
            Err(RelationError::Cycle)
        );

        let d = passage(4, 1, 0);
        let grouped = grouping(vec![vec![a.clone(), d.clone()], vec![b.clone(), c.clone()]]);
        let projected = vec![
            link(&a, &b, RelationKind::Implementation),
            link(&c, &d, RelationKind::Correction),
        ];
        assert_eq!(
            resolve_relations(&grouped, &projected),
            Err(RelationError::Cycle)
        );
    }

    #[test]
    fn rejects_invalid_metadata_and_limits() {
        let a = passage(1, 1, 0);
        let b = passage(2, 1, 0);
        let snapshot = grouping(vec![vec![a.clone()], vec![b.clone()]]);
        let mut review = link(&a, &b, RelationKind::Response);
        review.rule_version = 0;
        assert_eq!(
            resolve_relations(&snapshot, &[review.clone()]),
            Err(RelationError::InvalidRuleVersion)
        );
        assert_eq!(
            resolve_relations(&snapshot, &vec![review; MAX_RELATIONS + 1]),
            Err(RelationError::TooMany)
        );
        let invalid = grouping(vec![vec![a.clone()], vec![a]]);
        assert_eq!(
            resolve_relations(&invalid, &[]),
            Err(RelationError::InvalidReference)
        );
    }
}
