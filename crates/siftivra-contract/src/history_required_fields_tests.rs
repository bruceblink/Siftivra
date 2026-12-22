use super::{ArticleEventResponse, ArticleSearchResponse};
use serde_json::Value;

fn search_response() -> Value {
    serde_json::json!({
        "data": {
            "status": "ok",
            "searchMode": "fts",
            "query": "rust",
            "items": []
        },
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "itemCount": 0,
            "sourceId": "rss",
            "limit": 20
        },
        "errors": []
    })
}

fn event_response() -> Value {
    serde_json::json!({
        "data": {
            "eventId": "event",
            "registeredAt": 1_780_000_000_000_u64,
            "items": []
        },
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "itemCount": 0,
            "limit": 30,
            "nextCursor": null
        },
        "errors": []
    })
}

#[test]
fn history_response_errors_are_required() {
    let search = search_response();
    assert!(serde_json::from_value::<ArticleSearchResponse>(search.clone()).is_ok());
    let mut missing_search_errors = search;
    missing_search_errors
        .as_object_mut()
        .expect("search envelope object")
        .remove("errors");
    assert!(serde_json::from_value::<ArticleSearchResponse>(missing_search_errors).is_err());

    let event = event_response();
    assert!(serde_json::from_value::<ArticleEventResponse>(event.clone()).is_ok());
    let mut missing_event_errors = event;
    missing_event_errors
        .as_object_mut()
        .expect("event envelope object")
        .remove("errors");
    assert!(serde_json::from_value::<ArticleEventResponse>(missing_event_errors).is_err());
}
