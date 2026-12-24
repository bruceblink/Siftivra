use rune::TextEdit;
use siftivra_contract::{ArticleSearchRequest, ArticleSearchResponse};
use std::collections::BTreeSet;

use crate::feed::{history_request, history_result_from_payload};
use crate::history_event::history_items;
use crate::state::{State, Workspace};
use crate::ui::filtered_items_for_state;

const HISTORY_SEARCH_WITH_MULTIPLE_SOURCES: &[u8] = br#"{
    "data": {
        "status": "ok",
        "searchMode": "fts",
        "query": "rust",
        "items": [{
            "articleKey": "history-multiple-sources",
            "canonicalUrl": "https://example.test/history-multiple-sources",
            "title": "History article from several sources",
            "publishedAt": 1780000000000,
            "eventId": "event-multiple-sources",
            "sourceIds": ["alpha-source", "beta-source"],
            "item": {
                "id": "history-item-multiple-sources",
                "title": "History article from several sources",
                "url": "https://example.test/history-multiple-sources",
                "pubDate": 1780000000000
            }
        }]
    },
    "meta": {
        "generatedAt": 1780000000000,
        "itemCount": 1,
        "sourceId": null,
        "since": null,
        "limit": 20
    },
    "errors": []
}"#;

#[test]
fn history_search_keeps_every_validated_source_for_sidebar_and_filtering() {
    let request = history_request("rust");
    let result = history_result_from_payload(&request, HISTORY_SEARCH_WITH_MULTIPLE_SOURCES)
        .expect("multi-source History response should validate");
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        workspace: Workspace::History,
        ..State::default()
    };

    state.apply_history_result(
        "https://fixture.test".to_owned(),
        "rust".to_owned(),
        Ok(result),
    );

    assert_eq!(
        state
            .source_options
            .iter()
            .map(|source| source.id.as_str())
            .collect::<Vec<_>>(),
        ["alpha-source", "beta-source"]
    );
    state.selected_source = "beta-source".to_owned();
    assert_eq!(
        filtered_items_for_state(&state)
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["history-multiple-sources"]
    );
    assert_eq!(
        state.feed_items[0].source_ids,
        BTreeSet::from(["alpha-source".to_owned(), "beta-source".to_owned()])
    );
    assert_eq!(
        state
            .history_event_ids
            .get("history-multiple-sources")
            .map(String::as_str),
        Some("event-multiple-sources")
    );
}

#[test]
fn registered_event_rows_keep_every_validated_source() {
    let request = ArticleSearchRequest {
        query: "rust".to_owned(),
        source_id: None,
        since: None,
        limit: 20,
    };
    let response: ArticleSearchResponse =
        serde_json::from_slice(HISTORY_SEARCH_WITH_MULTIPLE_SOURCES)
            .expect("multi-source History response should decode");
    response
        .validate(&request)
        .expect("multi-source History response should validate");

    let event_rows = history_items(response.data.items);

    assert_eq!(event_rows.len(), 1);
    assert_eq!(
        event_rows[0].source_ids,
        BTreeSet::from(["alpha-source".to_owned(), "beta-source".to_owned()])
    );
}
