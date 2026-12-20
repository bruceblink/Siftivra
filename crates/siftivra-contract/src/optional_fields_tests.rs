use super::{BatchResponse, SourceItemsResponse};
use serde_json::Value;

fn source_items_with_optional_values() -> Value {
    serde_json::json!({
        "data": {
            "id": "rss",
            "status": "empty",
            "updatedTime": 1_780_000_000_000_u64,
            "items": []
        },
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "sourceId": "rss",
            "status": "empty",
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "since": 1_780_000_000_000_u64,
            "limit": 20
        },
        "errors": []
    })
}

fn batch_with_optional_values() -> Value {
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
                "since": 1_780_000_000_000_u64,
                "limit": 20
            }
        },
        "errors": []
    })
}

#[test]
fn source_items_optional_fields_reject_explicit_null() {
    for field in ["since", "limit"] {
        let mut value = source_items_with_optional_values();
        value["meta"][field] = Value::Null;
        assert!(
            serde_json::from_value::<SourceItemsResponse>(value).is_err(),
            "source-items meta.{field} must reject explicit null"
        );
    }
}

#[test]
fn source_items_optional_fields_accept_missing_values_as_none() {
    for field in ["since", "limit"] {
        let mut value = source_items_with_optional_values();
        value["meta"].as_object_mut().unwrap().remove(field);
        let response = serde_json::from_value::<SourceItemsResponse>(value)
            .expect("missing source-items optional field");
        assert_eq!(response.validate(), Ok(()));
        assert_eq!(response.meta.since.is_some(), field != "since");
        assert_eq!(response.meta.limit.is_some(), field != "limit");
    }
}

#[test]
fn batch_filter_optional_fields_reject_explicit_null() {
    for field in ["since", "limit"] {
        let mut value = batch_with_optional_values();
        value["meta"]["filters"][field] = Value::Null;
        assert!(
            serde_json::from_value::<BatchResponse>(value).is_err(),
            "batch filters.{field} must reject explicit null"
        );
    }
}

#[test]
fn batch_filter_optional_fields_accept_missing_values_as_none() {
    for field in ["since", "limit"] {
        let mut value = batch_with_optional_values();
        value["meta"]["filters"]
            .as_object_mut()
            .unwrap()
            .remove(field);
        let response =
            serde_json::from_value::<BatchResponse>(value).expect("missing batch optional field");
        assert_eq!(response.validate(), Ok(()));
        assert_eq!(response.meta.filters.since.is_some(), field != "since");
        assert_eq!(response.meta.filters.limit.is_some(), field != "limit");
    }
}
