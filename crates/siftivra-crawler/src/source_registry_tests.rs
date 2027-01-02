use super::*;

const NOW: u64 = 1_700_000_000_000;

fn endpoint(source_id: &str, endpoint_id: &str, kind: CrawlerSourceKind) -> SourceEndpointPolicy {
    SourceEndpointPolicy::new(
        source_id,
        endpoint_id,
        format!("https://{source_id}.example.test/feed/{endpoint_id}"),
        kind,
    )
}

fn approved_registry() -> SourceRegistry {
    let mut source = SourcePolicy::new("source-a", "Source A");
    source
        .add_endpoint(endpoint("source-a", "rss", CrawlerSourceKind::Rss))
        .expect("endpoint policy is valid");
    let mut registry = SourceRegistry::default();
    registry.register(source).expect("source policy is valid");
    registry
        .transition_status("source-a", SourceRightsStatus::Reviewed)
        .expect("review transition is valid");
    registry
        .transition_status("source-a", SourceRightsStatus::Approved)
        .expect("approval transition is valid");
    registry
}

#[test]
fn rights_status_requires_review_before_approval() {
    let mut source = SourcePolicy::new("source-a", "Source A");
    source
        .add_endpoint(endpoint("source-a", "rss", CrawlerSourceKind::Rss))
        .expect("endpoint policy is valid");
    assert_eq!(source.status(), SourceRightsStatus::Candidate);
    assert_eq!(source.policy_revision(), 0);
    assert_eq!(
        source.transition_status(SourceRightsStatus::Approved),
        Err(RegistryError::InvalidStatusTransition {
            from: SourceRightsStatus::Candidate,
            to: SourceRightsStatus::Approved,
        })
    );
    source
        .transition_status(SourceRightsStatus::Reviewed)
        .expect("candidate can enter review");
    source
        .transition_status(SourceRightsStatus::Approved)
        .expect("reviewed source can be approved");
    assert_eq!(source.status(), SourceRightsStatus::Approved);
    assert_eq!(source.policy_revision(), 2);
    assert_eq!(
        source.transition_status(SourceRightsStatus::Candidate),
        Err(RegistryError::InvalidStatusTransition {
            from: SourceRightsStatus::Approved,
            to: SourceRightsStatus::Candidate,
        })
    );
}

#[test]
fn candidate_and_reviewed_sources_cannot_opt_in() {
    let mut source = SourcePolicy::new("source-a", "Source A");
    source
        .add_endpoint(endpoint("source-a", "rss", CrawlerSourceKind::Rss))
        .expect("endpoint policy is valid");
    let mut registry = SourceRegistry::default();
    registry.register(source).expect("source policy is valid");
    assert_eq!(
        registry.opt_in("source-a", "rss", NOW),
        Err(RegistryError::RightsNotApproved {
            source_id: "source-a".to_owned(),
            status: SourceRightsStatus::Candidate,
        })
    );
    registry
        .transition_status("source-a", SourceRightsStatus::Reviewed)
        .expect("candidate can enter review");
    assert_eq!(
        registry.opt_in("source-a", "rss", NOW),
        Err(RegistryError::RightsNotApproved {
            source_id: "source-a".to_owned(),
            status: SourceRightsStatus::Reviewed,
        })
    );
}

#[test]
fn approved_endpoint_requires_exact_explicit_opt_in() {
    let mut registry = approved_registry();
    assert_eq!(
        registry.endpoint_for_schedule("source-a", "rss", NOW),
        Err(RegistryError::NotOptedIn {
            source_id: "source-a".to_owned(),
            endpoint_id: "rss".to_owned(),
        })
    );
    registry
        .opt_in("source-a", "rss", NOW)
        .expect("approved endpoint can be opted in");
    assert_eq!(
        registry.subscription_state("source-a", "rss"),
        Some(SubscriptionState::OptedIn)
    );
    let scheduled = registry
        .endpoint_for_schedule("source-a", "rss", NOW)
        .expect("explicit opt-in should produce endpoint");
    assert_eq!(scheduled.source_id, "source-a");
    assert_eq!(scheduled.endpoint_id, "rss");
    registry
        .opt_out("source-a", "rss")
        .expect("opt-out should be accepted");
    assert_eq!(
        registry.subscription_state("source-a", "rss"),
        Some(SubscriptionState::OptedOut)
    );
    assert!(matches!(
        registry.endpoint_for_schedule("source-a", "rss", NOW),
        Err(RegistryError::NotOptedIn { .. })
    ));
}

#[test]
fn expired_review_and_inactive_endpoint_are_rejected() {
    let mut source = SourcePolicy::new("source-a", "Source A");
    source.set_review_expires_at_millis(Some(NOW));
    source
        .add_endpoint(endpoint("source-a", "rss", CrawlerSourceKind::Rss))
        .expect("endpoint policy is valid");
    let mut registry = SourceRegistry::default();
    registry.register(source).expect("source policy is valid");
    registry
        .transition_status("source-a", SourceRightsStatus::Reviewed)
        .expect("review transition is valid");
    registry
        .transition_status("source-a", SourceRightsStatus::Approved)
        .expect("approval transition is valid");
    assert_eq!(
        registry.opt_in("source-a", "rss", NOW),
        Err(RegistryError::RightsExpired("source-a".to_owned()))
    );

    let mut source = SourcePolicy::new("source-b", "Source B");
    source
        .add_endpoint(endpoint("source-b", "rss", CrawlerSourceKind::Rss).inactive())
        .expect("inactive endpoint policy is valid");
    registry.register(source).expect("second source is valid");
    registry
        .transition_status("source-b", SourceRightsStatus::Reviewed)
        .expect("review transition is valid");
    registry
        .transition_status("source-b", SourceRightsStatus::Approved)
        .expect("approval transition is valid");
    assert_eq!(
        registry.opt_in("source-b", "rss", NOW),
        Err(RegistryError::EndpointInactive {
            source_id: "source-b".to_owned(),
            endpoint_id: "rss".to_owned(),
        })
    );
}

#[test]
fn blocked_and_revoked_statuses_remove_subscriptions() {
    let mut registry = approved_registry();
    registry
        .opt_in("source-a", "rss", NOW)
        .expect("approved endpoint can be opted in");
    registry
        .transition_status("source-a", SourceRightsStatus::Blocked)
        .expect("approved source can be blocked");
    assert_eq!(registry.subscription_state("source-a", "rss"), None);
    assert_eq!(
        registry.endpoint_for_schedule("source-a", "rss", NOW),
        Err(RegistryError::RightsBlocked("source-a".to_owned()))
    );
    registry
        .transition_status("source-a", SourceRightsStatus::Reviewed)
        .expect("blocked source can be reviewed again");
    registry
        .transition_status("source-a", SourceRightsStatus::Approved)
        .expect("reviewed source can be approved again");
    registry
        .opt_in("source-a", "rss", NOW)
        .expect("reapproved endpoint can be opted in");
    registry
        .transition_status("source-a", SourceRightsStatus::Revoked)
        .expect("approved source can be revoked");
    assert_eq!(registry.subscription_state("source-a", "rss"), None);
    assert_eq!(
        registry.endpoint_for_schedule("source-a", "rss", NOW),
        Err(RegistryError::RightsRevoked("source-a".to_owned()))
    );
}

#[test]
fn endpoint_identity_rejects_source_and_parser_mismatches() {
    let mut source = SourcePolicy::new("source-a", "Source A");
    assert_eq!(
        source.add_endpoint(endpoint("source-b", "rss", CrawlerSourceKind::Rss)),
        Err(RegistryError::EndpointSourceMismatch)
    );
    assert_eq!(
        source.add_endpoint(
            endpoint("source-a", "rss", CrawlerSourceKind::Rss)
                .with_parser_version("wrong-parser-v1")
        ),
        Err(RegistryError::ParserVersionMismatch {
            expected: PARSER_VERSION.to_owned(),
            actual: "wrong-parser-v1".to_owned(),
        })
    );
    source
        .add_endpoint(endpoint("source-a", "rss", CrawlerSourceKind::Rss))
        .expect("valid endpoint policy is accepted");
    assert_eq!(
        source.add_endpoint(endpoint("source-a", "rss", CrawlerSourceKind::Rss)),
        Err(RegistryError::DuplicateEndpoint {
            source_id: "source-a".to_owned(),
            endpoint_id: "rss".to_owned(),
        })
    );
}

#[test]
fn release_and_commit_endpoints_never_fallback_to_each_other() {
    let mut source = SourcePolicy::new("github", "GitHub");
    source
        .add_endpoint(endpoint(
            "github",
            "repo-release",
            CrawlerSourceKind::GitHubReleaseApi,
        ))
        .expect("release endpoint is valid");
    source
        .add_endpoint(endpoint(
            "github",
            "repo-commit",
            CrawlerSourceKind::GitHubCommitApi,
        ))
        .expect("commit endpoint is valid");
    let mut registry = SourceRegistry::default();
    registry.register(source).expect("GitHub policy is valid");
    registry
        .transition_status("github", SourceRightsStatus::Reviewed)
        .expect("review transition is valid");
    registry
        .transition_status("github", SourceRightsStatus::Approved)
        .expect("approval transition is valid");
    registry
        .opt_in("github", "repo-release", NOW)
        .expect("release endpoint opt-in is valid");
    assert!(matches!(
        registry.preview_feed_once("github", "repo-release", NOW, |_, _| panic!("not a feed")),
        Err(RegistryError::UnsupportedPreviewKind)
    ));
    let release = registry
        .endpoint_for_schedule("github", "repo-release", NOW)
        .expect("release endpoint is scheduled exactly");
    assert_eq!(release.kind, CrawlerSourceKind::GitHubReleaseApi);
    assert!(matches!(
        registry.endpoint_for_schedule("github", "repo-commit", NOW),
        Err(RegistryError::NotOptedIn { .. })
    ));
}

#[test]
fn subscriptions_are_isolated_by_source_and_endpoint_identity() {
    let mut first = SourcePolicy::new("first", "First");
    first
        .add_endpoint(endpoint("first", "shared-id", CrawlerSourceKind::Rss))
        .expect("first endpoint is valid");
    let mut second = SourcePolicy::new("second", "Second");
    second
        .add_endpoint(endpoint("second", "shared-id", CrawlerSourceKind::Rss))
        .expect("second endpoint is valid");
    let mut registry = SourceRegistry::default();
    registry.register(first).expect("first policy is valid");
    registry.register(second).expect("second policy is valid");
    for source_id in ["first", "second"] {
        registry
            .transition_status(source_id, SourceRightsStatus::Reviewed)
            .expect("review transition is valid");
        registry
            .transition_status(source_id, SourceRightsStatus::Approved)
            .expect("approval transition is valid");
    }
    registry
        .opt_in("first", "shared-id", NOW)
        .expect("first source can be opted in");
    assert!(
        registry
            .endpoint_for_schedule("first", "shared-id", NOW)
            .is_ok()
    );
    assert!(matches!(
        registry.endpoint_for_schedule("second", "shared-id", NOW),
        Err(RegistryError::NotOptedIn { .. })
    ));
}

#[test]
fn registry_rejects_duplicate_sources_and_sources_without_endpoints() {
    let mut registry = SourceRegistry::default();
    assert_eq!(
        registry.register(SourcePolicy::new("empty", "Empty")),
        Err(RegistryError::NoEndpoints {
            source_id: "empty".to_owned()
        })
    );
    let mut source = SourcePolicy::new("source-a", "Source A");
    source
        .add_endpoint(endpoint("source-a", "rss", CrawlerSourceKind::Rss))
        .expect("endpoint policy is valid");
    registry
        .register(source.clone())
        .expect("first registration works");
    assert_eq!(
        registry.register(source),
        Err(RegistryError::DuplicateSource {
            source_id: "source-a".to_owned()
        })
    );
}

#[test]
fn explicit_preview_reads_once_without_enabling_scheduled_requests() {
    let mut registry = approved_registry();
    let mut calls = 0;
    let result = registry
        .preview_feed_once("source-a", "rss", NOW, |url, _| {
            calls += 1;
            assert_eq!(url, "https://source-a.example.test/feed/rss");
            crate::CrawlerHttpResponse::ok(url, b"<rss version=\"2.0\"><channel/></rss>")
        })
        .unwrap();
    assert!(matches!(result, crate::CrawlerOutcome::Parsed { .. }));
    assert_eq!(calls, 1);
    assert_eq!(registry.subscription_state("source-a", "rss"), None);
    assert!(matches!(
        registry.endpoint_for_schedule("source-a", "rss", NOW),
        Err(RegistryError::NotOptedIn { .. })
    ));
    registry.opt_out("source-a", "rss").unwrap();
    let outcome = registry
        .preview_feed_once("source-a", "rss", NOW, |url, _| {
            crate::CrawlerHttpResponse::status(304, url, b"")
        })
        .unwrap();
    assert!(matches!(
        outcome,
        crate::CrawlerOutcome::InvalidResponse {
            reason: crate::ResponseRejection::MissingCachedBatch
        }
    ));
    assert_eq!(
        registry.subscription_state("source-a", "rss"),
        Some(SubscriptionState::OptedOut)
    );
}

#[test]
fn preview_refuses_unknown_and_revoked_sources_before_invoking_reader() {
    let mut registry = approved_registry();
    let never = |_: &str, _: &CrawlerRequestPolicy| panic!("unexpected preview read");
    assert!(matches!(
        registry.preview_feed_once("source-a", "other", NOW, never),
        Err(RegistryError::UnknownEndpoint { .. })
    ));
    registry
        .transition_status("source-a", SourceRightsStatus::Revoked)
        .unwrap();
    assert!(matches!(
        registry.preview_feed_once("source-a", "rss", NOW, never),
        Err(RegistryError::RightsRevoked(_))
    ));
}

#[test]
fn address_preview_requires_one_exact_permitted_feed_and_never_subscribes() {
    let mut registry = approved_registry();
    let url = "https://source-a.example.test/feed/rss";
    let matched = registry.preview_target(url, NOW).unwrap();
    assert_eq!(
        (matched.source_id(), matched.endpoint_id()),
        ("source-a", "rss")
    );
    assert_eq!(registry.subscription_state("source-a", "rss"), None);
    for suffix in ["/more", "?topic=other", "#fragment"] {
        assert!(
            registry
                .preview_target(&format!("{url}{suffix}"), NOW)
                .is_none()
        );
    }
    let mut second = SourcePolicy::new("second", "Second");
    second.set_review_expires_at_millis(Some(NOW + 1));
    second
        .add_endpoint(SourceEndpointPolicy::new(
            "second",
            "atom",
            url,
            CrawlerSourceKind::Atom,
        ))
        .unwrap();
    registry.register(second).unwrap();
    assert_eq!(
        registry.preview_target(url, NOW).unwrap().source_id(),
        "source-a"
    );
    for status in [SourceRightsStatus::Reviewed, SourceRightsStatus::Approved] {
        registry.transition_status("second", status).unwrap();
    }
    assert!(registry.preview_target(url, NOW).is_none());
    assert_eq!(
        registry.preview_target(url, NOW + 1).unwrap().source_id(),
        "source-a"
    );
    assert_eq!(registry.subscription_state("second", "atom"), None);
}

#[test]
fn saved_feed_needs_matching_scope_address_and_live_permission() {
    let url = "https://source-a.example.test/feed/rss";
    let original = approved_registry();
    let saved = FeedChoice::capture(&original, "local:a", "source-a", "rss", url, NOW).unwrap();
    let bytes = serde_json::to_vec(&saved).unwrap();
    let saved: FeedChoice = serde_json::from_slice(&bytes).unwrap();
    let mut current = original.clone();
    assert!(!saved.restore(&mut current, "local:b", NOW));
    assert_eq!(current, original);
    for (key, value) in [
        (
            "address",
            serde_json::json!("https://source-a.example.test/other"),
        ),
        ("source", serde_json::json!("other")),
        ("endpoint", serde_json::json!("other")),
        ("revision", serde_json::json!(999)),
        ("format", serde_json::json!("atom")),
    ] {
        let mut changed = serde_json::to_value(&saved).unwrap();
        changed[key] = value;
        let stale: FeedChoice = serde_json::from_value(changed).unwrap();
        assert!(!stale.restore(&mut current, "local:a", NOW));
        assert_eq!(current, original);
    }
    assert!(saved.restore(&mut current, "local:a", NOW));
    current
        .endpoint_for_schedule("source-a", "rss", NOW)
        .unwrap();
    current.opt_out("source-a", "rss").unwrap();
    let before = current.clone();
    assert!(!saved.restore(&mut current, "local:a", NOW));
    assert_eq!(current, before);
    current
        .transition_status("source-a", SourceRightsStatus::Revoked)
        .unwrap();
    assert!(!saved.restore(&mut current, "local:a", NOW));
}

#[test]
fn ambiguous_and_expired_choices_leave_registry_unchanged() {
    let url = "https://source-a.example.test/feed/rss";
    let mut registry = approved_registry();
    let first = FeedChoice::capture(&registry, "local:a", "source-a", "rss", url, NOW).unwrap();
    let mut source = SourcePolicy::new("second", "Second");
    source.set_review_expires_at_millis(Some(NOW + 1));
    source
        .add_endpoint(SourceEndpointPolicy::new(
            "second",
            "atom",
            url,
            CrawlerSourceKind::Atom,
        ))
        .unwrap();
    let mut alone = SourceRegistry::default();
    for r in [&mut alone, &mut registry] {
        r.register(source.clone()).unwrap();
        for status in [SourceRightsStatus::Reviewed, SourceRightsStatus::Approved] {
            r.transition_status("second", status).unwrap();
        }
    }
    let second = FeedChoice::capture(&alone, "local:a", "second", "atom", url, NOW).unwrap();
    let before = registry.clone();
    assert!(!first.restore(&mut registry, "local:a", NOW));
    assert_eq!(registry, before);
    let before = alone.clone();
    assert!(!second.restore(&mut alone, "local:a", NOW + 1));
    assert_eq!(alone, before);
}

#[test]
fn profile_rejects_duplicate_or_mixed_choices_before_restoring_any() {
    let mut registry = approved_registry();
    let url = "https://source-a.example.test/feed/rss";
    let item = FeedChoice::capture(&registry, "local:a", "source-a", "rss", url, NOW).unwrap();
    let mut profile = FeedChoices::empty("local:a").unwrap();
    assert!(profile.save(item.clone(), |_| Err("full")).is_err());
    let mut bytes = Vec::new();
    profile
        .save(item.clone(), |data| {
            bytes = data;
            Ok(())
        })
        .unwrap();
    profile.save(item, |_| panic!("duplicate write")).unwrap();
    assert!(FeedChoices::decode(&bytes, "local:b").is_err());
    let mut doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let duplicate = doc["choices"][0].clone();
    doc["choices"].as_array_mut().unwrap().push(duplicate);
    assert!(FeedChoices::decode(&serde_json::to_vec(&doc).unwrap(), "local:a").is_err());
    doc["choices"][1]["source"] = serde_json::json!("other");
    doc["choices"][1]["scope"] = serde_json::json!("local:b");
    assert!(FeedChoices::decode(&serde_json::to_vec(&doc).unwrap(), "local:a").is_err());
    doc["choices"][1]["scope"] = serde_json::json!("local:a");
    let recovered = FeedChoices::decode(&serde_json::to_vec(&doc).unwrap(), "local:a").unwrap();
    assert_eq!(recovered.restore(&mut registry, NOW), 1);
    registry
        .endpoint_for_schedule("source-a", "rss", NOW)
        .unwrap();
    assert_eq!(registry.subscription_state("other", "rss"), None);
}
