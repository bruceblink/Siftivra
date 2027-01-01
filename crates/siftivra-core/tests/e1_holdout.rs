//! Offline E1 holdout replay. Run with `cargo test --locked -p siftivra-core --test e1_holdout -- --nocapture`.
//! Rules are frozen independently of the holdout. Labels are used only for scoring.

#[path = "e1_holdout/fixture.rs"]
mod fixture;
#[path = "e1_holdout/metrics.rs"]
mod metrics;
#[path = "e1_holdout/rules.rs"]
mod rules;
#[path = "e1_holdout/runner.rs"]
mod runner;

#[test]
fn replay_frozen_holdout() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/e1_holdout");
    let mut total = metrics::Totals::default();
    for story in ["canada", "eurostat"] {
        let data = fixture::load(&root.join(story)).expect("invalid holdout fixture");
        let result = runner::evaluate(&data).expect("holdout replay failed");
        println!(
            "story={story} reports={} cutoffs={}",
            data.reports.len(),
            result.cutoffs
        );
        result.print();
        total.add(&result);
    }
    println!("ALL STORIES (sum of final snapshots; update metrics over each story's timeline)");
    total.print();
}
