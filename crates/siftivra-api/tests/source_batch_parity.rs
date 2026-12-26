//! The API must enforce the same synthetic vectors as the contract validator.
#[path = "../../siftivra-contract/tests/support/source_batch_vectors.rs"]
mod vectors;

use siftivra_api::{HttpResponse, RequestId, decode_batch_for_request};

#[test]
fn batch_decoder_matches_synthetic_reference_vectors() {
    let cases = vectors::load();
    for case in cases["cases"].as_array().unwrap() {
        let response = HttpResponse {
            request_id: RequestId::new(1),
            status: 200,
            headers: Default::default(),
            body: serde_json::to_vec(&vectors::response_for(&cases, case)).unwrap(),
        };
        assert_eq!(
            decode_batch_for_request(&response, &vectors::request_for(&cases, case)).is_ok(),
            case["siftivraValid"]
                .as_bool()
                .or_else(|| case["valid"].as_bool())
                .unwrap(),
            "{}",
            case["name"]
        );
    }
}
