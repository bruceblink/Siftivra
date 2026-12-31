use super::*;
use ReviewOutcome::*;

fn setup() -> (SourceRegistry, CrawlerScheduler, SourcePool) {
    let ids = ["alpha", "beta", "gamma"];
    let registry = registry(&ids, &ids);
    let mut scheduler = CrawlerScheduler::default();
    let mut pool = SourcePool::default();
    for id in ids {
        scheduler
            .add_from_registry(&registry, id, "rss", NOW)
            .unwrap();
        pool.include(&registry, id, "rss", NOW).unwrap();
    }
    (registry, scheduler, pool)
}

#[test]
fn reposts_revisions_and_unknowns_are_not_independent_trials() {
    let (_, _, mut pool) = setup();
    assert_eq!(pool.estimate("alpha").unwrap().mean(), 0.5);
    for _ in 0..100 {
        pool.review("alpha", 1, 1, Confirmed).unwrap();
    }
    assert_eq!(pool.estimate("alpha").unwrap().mean(), 3.0 / 5.0);
    assert_eq!(
        pool.review("alpha", 1, 1, Contradicted),
        Err(ReviewError::Conflict)
    );
    pool.review("alpha", 1, 2, Contradicted).unwrap();
    assert_eq!(pool.estimate("alpha").unwrap().mean(), 2.0 / 5.0);
    pool.review("alpha", 1, 3, Unresolved).unwrap();
    assert_eq!(
        pool.review("alpha", 1, 2, Confirmed),
        Err(ReviewError::Stale)
    );
    assert_eq!(pool.estimate("alpha").unwrap().trials(), 0);
    assert_eq!(
        pool.review("absent", 1, 1, Confirmed),
        Err(ReviewError::UnknownSource)
    );
}

#[test]
fn correction_changes_the_next_pick_but_never_bypasses_the_scheduler() {
    let (mut registry, mut scheduler, mut pool) = setup();
    pool.review("beta", 1, 1, Confirmed).unwrap();
    let first = pool
        .start_next(&mut scheduler, &registry, NOW)
        .unwrap()
        .unwrap();
    assert_eq!(first.endpoint().source_id, "beta");
    let second = pool
        .start_next(&mut scheduler, &registry, NOW)
        .unwrap()
        .unwrap();
    assert_ne!(second.endpoint().source_id, "beta");
    scheduler.cancel(first, NOW).unwrap();
    scheduler.cancel(second, NOW).unwrap();
    registry.opt_out("gamma", "rss").unwrap();
    assert!(
        pool.start_next(&mut scheduler, &registry, NOW)
            .unwrap()
            .is_none()
    );
    pool.review("beta", 1, 2, Contradicted).unwrap();
    let later = NOW + 86_400_000;
    let selected = pool
        .start_next(&mut scheduler, &registry, later)
        .unwrap()
        .unwrap();
    assert_eq!(selected.endpoint().source_id, "alpha");
    scheduler.cancel(selected, later).unwrap();
    registry
        .transition_status("beta", SourceRightsStatus::Revoked)
        .unwrap();
    assert!(
        pool.start_next(&mut scheduler, &registry, later)
            .unwrap()
            .is_none()
    );
}

#[test]
fn exploration_reaches_both_lower_ranked_sources_without_clicks() {
    let (registry, mut scheduler, mut pool) = setup();
    pool.review("alpha", 1, 1, Confirmed).unwrap();
    let mut picked = vec![];
    for day in 0..10 {
        let now = NOW + day * 86_400_000;
        let lease = pool
            .start_next(&mut scheduler, &registry, now)
            .unwrap()
            .unwrap();
        picked.push(lease.endpoint().source_id.clone());
        scheduler.cancel(lease, now).unwrap();
    }
    assert_eq!(
        picked,
        [
            "alpha", "alpha", "alpha", "alpha", "beta", "alpha", "alpha", "alpha", "alpha", "gamma"
        ]
    );
    assert_eq!(pool.estimate("alpha").unwrap().trials(), 1);
    assert_eq!(pool.estimate("beta").unwrap().trials(), 0);
}

#[test]
fn unapproved_or_expired_sources_cannot_enter_or_win_a_pool() {
    let mut registry = registry(&["idle"], &[]);
    let mut pool = SourcePool::default();
    assert!(matches!(
        pool.include(&registry, "idle", "rss", NOW),
        Err(ReviewError::Registry(_))
    ));
    let mut source = SourcePolicy::new("limited", "Limited");
    source
        .add_endpoint(endpoint_policy("limited", "rss"))
        .unwrap();
    source.set_review_expires_at_millis(Some(NOW + 1));
    registry.register(source).unwrap();
    for state in [SourceRightsStatus::Reviewed, SourceRightsStatus::Approved] {
        registry.transition_status("limited", state).unwrap();
    }
    registry.opt_in("limited", "rss", NOW).unwrap();
    let mut scheduler = CrawlerScheduler::from_registry(&registry, "limited", "rss", NOW).unwrap();
    pool.include(&registry, "limited", "rss", NOW).unwrap();
    pool.review("limited", 1, 1, Confirmed).unwrap();
    assert!(
        pool.start_next(&mut scheduler, &registry, NOW + 1)
            .unwrap()
            .is_none()
    );
    assert_eq!(scheduler.next_allowed_at_millis("limited", "rss"), None);
}

#[test]
fn separate_topics_and_bounded_revisions_do_not_silently_forget_evidence() {
    let (_, _, mut tech) = setup();
    let (_, _, economy) = setup();
    for event in 1..=512 {
        tech.review("alpha", event, 1, Confirmed).unwrap();
    }
    assert_eq!(
        tech.review("alpha", 513, 1, Confirmed),
        Err(ReviewError::Capacity)
    );
    tech.review("alpha", 1, 2, Contradicted).unwrap();
    let estimate = tech.estimate("alpha").unwrap();
    assert_eq!((estimate.confirmed, estimate.contradicted), (511, 1));
    assert_eq!(economy.estimate("alpha").unwrap().mean(), 0.5);
}
