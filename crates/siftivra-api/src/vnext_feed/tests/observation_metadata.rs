use siftivra_contract::history::MAX_ARTICLE_MILLISECONDS;
use siftivra_core::vnext::CanonicalArticleUrl;
use siftivra_core::vnext::feed::RemoteIdKind;

use super::*;

#[test]
fn numeric_and_text_ids_keep_distinct_observations_at_the_same_url() {
    let mut app = FeedApplication::default();
    let ticket = app.start(query("node", &["a"])).unwrap();
    let mut numeric = row("7", "https://example.test/shared");
    numeric["id"] = json!(7);
    let wire = body(
        &ticket,
        vec![vec![numeric, row("7", "https://example.test/shared")]],
    );
    assert_eq!(
        app.apply(
            &ticket,
            decode_feed(&ticket, &response(&ticket, wire.clone(), 200))
        ),
        FeedApply::Applied
    );
    let observations = &app.articles()[0].observations;
    assert_eq!(observations.len(), 2);
    assert!(
        observations
            .iter()
            .any(|o| o.remote_id == "7" && o.remote_id_kind == RemoteIdKind::Number)
    );
    assert!(
        observations
            .iter()
            .any(|o| o.remote_id == "7" && o.remote_id_kind == RemoteIdKind::Text)
    );
    assert!(observations.iter().all(|o| o.observed_at_ms == Some(SINCE)));
    let expected = app.articles().to_vec();
    let identity = CanonicalArticleUrl::parse("https://example.test/shared")
        .unwrap()
        .identity();
    assert_eq!(expected[0].identity, identity);

    let next = app.start(query("node", &["a"])).unwrap();
    let mut reversed = wire;
    reversed["data"][0]["items"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(
        app.apply(&next, decode_feed(&next, &response(&next, reversed, 200))),
        FeedApply::Applied
    );
    assert_eq!(app.articles(), expected);

    let changed = app.start(query("node", &["a"])).unwrap();
    let wire = body(
        &changed,
        vec![vec![row(
            "private-remote-id",
            "https://example.test/shared",
        )]],
    );
    assert_eq!(
        app.apply(
            &changed,
            decode_feed(&changed, &response(&changed, wire, 200))
        ),
        FeedApply::Applied
    );
    assert_eq!(app.articles()[0].identity, identity);
    assert!(!format!("{:?}", app.articles()[0].observations[0]).contains("private-remote-id"));
}

#[test]
fn batch_generated_time_is_independent_of_publication_and_source_update() {
    let mut app = FeedApplication::default();
    let scope = query("node", &["a"]);
    for (generated, expected) in [
        (json!(12_345), Some(12_345)),
        (json!(0), None),
        (json!(1.5), None),
        (
            json!(MAX_ARTICLE_MILLISECONDS),
            Some(MAX_ARTICLE_MILLISECONDS),
        ),
        (json!(MAX_ARTICLE_MILLISECONDS + 1), None),
    ] {
        let ticket = app.start(scope.clone()).unwrap();
        let mut wire = body(&ticket, vec![vec![row("id", "https://example.test/a")]]);
        wire["meta"]["generatedAt"] = generated;
        wire["data"][0]["updatedTime"] = json!(456);
        let read = decode_feed_for_request(
            ticket.query(),
            &response(&ticket, wire, 200),
            RequestId::new(ticket.generation()),
        )
        .unwrap();
        assert_eq!(
            app.apply_read(&ticket, Ok(read), Default::default()),
            FeedApply::Applied
        );
        let observation = &app.articles()[0].observations[0];
        assert_eq!(observation.observed_at_ms, expected);
        assert_eq!(observation.published_at_ms, Some(SINCE + 1000));
        assert_eq!(
            app.view("").source_updates().unwrap()["a"].updated_at_ms,
            Some(456)
        );
    }
}

#[test]
fn failed_response_keeps_the_accepted_observation_time() {
    let mut app = FeedApplication::default();
    let scope = query("node", &["a"]);
    let ticket = app.start(scope.clone()).unwrap();
    let wire = body(&ticket, vec![vec![row("id", "https://example.test/a")]]);
    assert_eq!(
        app.apply(&ticket, decode_feed(&ticket, &response(&ticket, wire, 200))),
        FeedApply::Applied
    );
    let accepted = app.articles().to_vec();
    let retry = app.start(scope).unwrap();
    let mut wire = body(&retry, vec![vec![row("id", "https://example.test/a")]]);
    wire["meta"]["generatedAt"] = json!(SINCE + 99);
    wire["meta"]["partial"] = json!(true);
    assert_eq!(
        app.apply(&retry, decode_feed(&retry, &response(&retry, wire, 200))),
        FeedApply::Retained(FeedFailure::Partial)
    );
    assert_eq!(app.articles(), accepted);
    assert_eq!(
        app.articles()[0].observations[0].observed_at_ms,
        Some(SINCE)
    );
}
