//! Offline E1 holdout replay. Run with `cargo test --locked -p siftivra-core --test e1_holdout -- --nocapture`.
//! Rules are frozen independently of the holdout. Labels are used only for scoring.

#[path = "e1_holdout/fixture.rs"]
mod fixture;
#[path = "e1_holdout/metrics.rs"]
mod metrics;
#[path = "e1_holdout/revision_evaluation.rs"]
mod revision_evaluation;
#[path = "e1_holdout/revision_fixture.rs"]
mod revision_fixture;
#[path = "e1_holdout/rules.rs"]
mod rules;
#[path = "e1_holdout/runner.rs"]
mod runner;
#[path = "e1_holdout/statistical_release_full_reports.rs"]
mod statistical_release_full_reports;

#[test]
fn statistical_revision_links_on_frozen_holdout() {
    revision_evaluation::run().expect("statistical revision evidence replay failed");
}

#[test]
fn replay_frozen_holdout() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/e1_holdout");
    let mut total = metrics::Totals::default();
    for story in ["canada", "eurostat"] {
        let data = fixture::load(&root.join(story)).expect("invalid holdout fixture");
        let result = runner::evaluate_statistical(&data, &rules::frozen())
            .expect("statistical holdout replay failed");
        println!(
            "story={story} reports={} complete={} cutoffs={}",
            result.reports, result.complete, result.cutoffs
        );
        result.print();
        total.add(&result);
    }
    let seismic = fixture::combine(
        ["seismic_canada", "seismic_usgs"]
            .iter()
            .map(|part| fixture::load(&root.join(part)).expect("invalid seismic fixture"))
            .collect(),
    )
    .expect("invalid combined seismic story");
    let result =
        runner::evaluate_seismic(&seismic, &rules::seismic()).expect("seismic replay failed");
    println!(
        "story=seismic reports={} complete={} cutoffs={}",
        result.reports, result.complete, result.cutoffs
    );
    result.print();
    total.add(&result);
    println!("ALL STORIES (sum of final snapshots; update metrics over each story's timeline)");
    total.print();
}

/// Synthetic intake control only. Neither report enters the real holdout metrics.
#[test]
fn synthetic_exact_copy_retains_both_origins() {
    use siftivra_core::local_filter::filter_passages;
    use siftivra_core::vnext::CanonicalArticleUrl;

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/e1_holdout/seismic_canada");
    let data = fixture::load(&root).expect("invalid Canada fixture");
    let original = data
        .reports
        .iter()
        .find(|entry| entry.id == "bc-2126-en")
        .expect("missing control bulletin");
    assert!(original.report.complete && original.report.event_day.is_some());
    let mut synthetic = fixture::Entry {
        id: "synthetic-intake".into(),
        language: original.language.clone(),
        seen: original.seen,
        report: original.report.clone(),
    };
    synthetic.report.source = 99;
    synthetic.report.url =
        CanonicalArticleUrl::parse("https://example.test/synthetic-intake").unwrap();
    let index = filter_passages(vec![original.report.clone(), synthetic.report.clone()]).unwrap();
    assert_eq!(index.groups.len(), 1);
    assert_eq!(index.passages.len(), 1);
    let origins = &index.groups[0].reports;
    assert_eq!(origins.len(), 2);
    assert!(origins.contains(&original.report));
    assert!(origins.contains(&synthetic.report));
}
