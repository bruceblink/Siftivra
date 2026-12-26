//! Helpers for the synthetic vectors shared by contract and API integration tests.
use serde_json::Value;
use siftivra_contract::SourceBatchRequest;

pub fn load() -> Value {
    serde_json::from_str(include_str!("../source_batch_parity.json")).unwrap()
}

pub fn response_for(vectors: &Value, case: &Value) -> Value {
    let mut response = vectors["response"].clone();
    if let Some(changes) = case["response"].as_object() {
        for (path, value) in changes {
            let (parent, key) = path.rsplit_once('/').unwrap();
            let container = response.pointer_mut(parent).expect("known response parent");
            if let Some(array) = container.as_array_mut() {
                array[key.parse::<usize>().unwrap()] = value.clone();
            } else {
                container
                    .as_object_mut()
                    .unwrap()
                    .insert(key.to_owned(), value.clone());
            }
        }
    }
    for path in case["remove"].as_array().into_iter().flatten() {
        let (parent, key) = path.as_str().unwrap().rsplit_once('/').unwrap();
        let container = response.pointer_mut(parent).unwrap();
        if let Some(array) = container.as_array_mut() {
            array.remove(key.parse::<usize>().unwrap());
        } else {
            assert!(container.as_object_mut().unwrap().remove(key).is_some());
        }
    }
    response
}

pub fn request_for(vectors: &Value, case: &Value) -> SourceBatchRequest {
    let mut request = vectors["request"].clone();
    if let Some(changes) = case["request"].as_object() {
        request.as_object_mut().unwrap().extend(changes.clone());
    }
    let strings = |field: &str| -> Vec<String> {
        request[field]
            .as_array()
            .into_iter()
            .flatten()
            .map(|value| value.as_str().unwrap().to_owned())
            .collect()
    };
    SourceBatchRequest {
        source_ids: strings("sources"),
        columns: strings("column"),
        types: strings("type"),
        since: request.get("since").cloned(),
        limit: request["limit"].as_u64().map(|limit| limit as usize),
        latest: false,
    }
}
