use serde_json::{Value, json};
use siftivra_api::UreqTransport;

use super::{HISTORY_SEARCH_JSON, start_history_fixture_with_response};
use crate::feed::history_request;
use crate::feed::load_remote_history_snapshot_with_transport;

#[test]
fn full_history_pages_are_accepted_live_and_from_cache() {
    for count in [31, 100] {
        let mut response: Value = serde_json::from_slice(HISTORY_SEARCH_JSON).unwrap();
        let template = response["data"]["items"][0].clone();
        response["data"]["items"] = json!(
            (0..count)
                .map(|index| {
                    let mut item = template.clone();
                    let url = format!("https://example.test/history-{index}");
                    item["articleKey"] = json!(format!("history-{index}"));
                    item["canonicalUrl"] = json!(url);
                    item["item"]["id"] = json!(format!("item-{index}"));
                    item["item"]["url"] = item["canonicalUrl"].clone();
                    item
                })
                .collect::<Vec<_>>()
        );
        response["meta"]["limit"] = json!(100);
        response["meta"]["itemCount"] = json!(count);
        let bytes = serde_json::to_vec(&response).unwrap();
        let (url, server) = start_history_fixture_with_response(bytes.clone());
        let mut request = history_request("rust");
        request.limit = 100;
        let live =
            load_remote_history_snapshot_with_transport(&url, &request, &mut UreqTransport::new())
                .unwrap();
        assert_eq!(live.items.len(), count);
        let cached = crate::feed::history_result_from_payload(&request, &bytes).unwrap();
        assert_eq!(cached.items, live.items);
        let wire = String::from_utf8(server.join().unwrap()).unwrap();
        assert!(wire.starts_with("GET /api/v1/articles/search?q=rust&limit=100 "));
    }
}
