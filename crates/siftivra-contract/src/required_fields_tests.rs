use super::{BatchResponse, SourceItemsResponse};
use serde_json::Value;

fn valid_batch() -> Value {
    serde_json::json!({
        "data": [{
            "id": "rss",
            "status": "success",
            "updatedTime": 1_780_000_000_000_u64,
            "items": []
        }],
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "requestedSourceCount": 1,
            "resolvedSourceCount": 1,
            "partial": false,
            "omittedSourceIds": [],
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "filters": {
                "sourceIds": ["rss"],
                "columns": [],
                "types": [],
                "since": null,
                "limit": 20
            }
        },
        "errors": []
    })
}

#[test]
fn batch_required_arrays_fail_closed_when_missing() {
    for path in [
        ["errors"].as_slice(),
        ["meta", "omittedSourceIds"].as_slice(),
        ["meta", "filters", "sourceIds"].as_slice(),
        ["meta", "filters", "columns"].as_slice(),
        ["meta", "filters", "types"].as_slice(),
    ] {
        let mut value = valid_batch();
        remove_path(&mut value, path);
        assert!(
            serde_json::from_value::<BatchResponse>(value).is_err(),
            "missing required field at {path:?} must fail"
        );
    }
}

#[test]
fn source_items_errors_are_required() {
    let mut value = serde_json::json!({
        "data": {
            "id": "rss",
            "status": "success",
            "updatedTime": 1_780_000_000_000_u64,
            "items": []
        },
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "sourceId": "rss",
            "status": "success",
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "since": null,
            "limit": 20
        },
        "errors": []
    });
    assert!(serde_json::from_value::<SourceItemsResponse>(value.clone()).is_ok());
    value.as_object_mut().unwrap().remove("errors");
    assert!(serde_json::from_value::<SourceItemsResponse>(value).is_err());
}

fn remove_path(value: &mut Value, path: &[&str]) {
    let mut current = value;
    for key in &path[..path.len() - 1] {
        current = current
            .as_object_mut()
            .and_then(|object| object.get_mut(*key))
            .expect("required test path exists");
    }
    current
        .as_object_mut()
        .expect("required test parent is an object")
        .remove(path[path.len() - 1]);
}
