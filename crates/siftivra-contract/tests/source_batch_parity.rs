//! The contract must enforce the same synthetic vectors as LatestNews.
#[path = "support/source_batch_vectors.rs"]
mod vectors;

use siftivra_contract::SourceBatchResponse;

#[test]
fn synthetic_batch_vectors_match_reference_expectations() {
    let cases = vectors::load();
    for case in cases["cases"].as_array().unwrap() {
        let response = vectors::response_for(&cases, case);
        let valid = serde_json::from_value::<SourceBatchResponse>(response).is_ok_and(|response| {
            response
                .validate_for_request(&vectors::request_for(&cases, case))
                .is_ok()
        });
        let expected = case["siftivraValid"]
            .as_bool()
            .or_else(|| case["valid"].as_bool())
            .unwrap();
        assert_eq!(valid, expected, "{}", case["name"]);
    }
}
