use serde_json::Value;

use crate::history::{ArticleSearchRequest, HistoryValidationError};
use crate::history_projection::{project_article_search_item, project_article_search_page};

fn request(source_id: Option<&str>) -> ArticleSearchRequest {
    ArticleSearchRequest {
        query: "rust".to_owned(),
        source_id: source_id.map(str::to_owned),
        since: None,
        limit: 20,
    }
}

fn row() -> Value {
    serde_json::json!({
        "articleKey": "article-a",
        "canonicalUrl": " https://example.test/a ",
        "title": " Headline ",
        "sourceIds": ["hackernews", "ext.config.feed", "hackernews"],
        "publishedAt": {},
        "eventId": "candidate-unregistered",
        "item": {
            "id": " a ",
            "title": " Headline ",
            "url": "https://example.test/a",
            "mobileUrl": "javascript:alert(1)",
            "pubDate": {}
        }
    })
}

fn envelope(items: Vec<Value>, source_id: Option<&str>) -> Value {
    serde_json::json!({
        "data": {
            "status": "ok",
            "searchMode": "fts",
            "query": "rust",
            "items": items
        },
        "meta": {
            "generatedAt": 1780000000000_u64,
            "itemCount": items.len(),
            "sourceId": source_id,
            "since": null,
            "limit": 20
        },
        "errors": []
    })
}

fn valid_row() -> Value {
    let mut value = row();
    value["canonicalUrl"] = serde_json::json!("https://example.test/a");
    value["title"] = serde_json::json!("Headline");
    value["sourceIds"] = serde_json::json!(["hackernews"]);
    value["eventId"] = serde_json::json!("event-a");
    value["publishedAt"] = serde_json::json!(1780000000000_u64);
    value["item"]["id"] = serde_json::json!("a");
    value["item"]["title"] = serde_json::json!("Headline");
    value["item"]["url"] = serde_json::json!("https://example.test/a");
    value["item"]["mobileUrl"] = serde_json::json!("https://m.example.test/a");
    value["item"]["pubDate"] = serde_json::json!(1780000000000_u64);
    value["item"]["extra"] = serde_json::json!({"future": "retained"});
    value
}

#[test]
fn mixed_search_page_projects_bad_rows_after_validating_the_raw_envelope() {
    let mut invalid = row();
    invalid["canonicalUrl"] = serde_json::json!("javascript:alert(1)");

    let page = project_article_search_page(envelope(vec![invalid, row()], None), &request(None))
        .expect("valid envelope retains its valid article row");

    assert_eq!(page.response.data.items.len(), 1);
    assert_eq!(page.response.data.items[0].article_key, "article-a");
    assert_eq!(page.response.meta.item_count, 1);
    assert_eq!(page.dropped_item_count, 1);
}

#[test]
fn strict_rows_keep_extra_and_safe_projection_drops_an_invalid_optional_url() {
    let strict_row = valid_row();
    let mut optional_url = valid_row();
    optional_url["item"]["id"] = serde_json::json!("b");
    optional_url["item"]["mobileUrl"] = serde_json::json!("javascript:alert(1)");

    let page = project_article_search_page(
        envelope(vec![strict_row, optional_url], None),
        &request(None),
    )
    .expect("safe optional field projection keeps both articles");

    assert_eq!(page.response.data.items.len(), 2);
    assert_eq!(
        page.response.data.items[0].item.extra,
        Some(serde_json::json!({"future": "retained"}))
    );
    assert_eq!(page.response.data.items[1].item.mobile_url, None);
    assert_eq!(page.dropped_item_count, 0);
}

#[test]
fn page_rejects_a_structurally_valid_row_outside_the_requested_source() {
    let mut outside_scope = valid_row();
    outside_scope["sourceIds"] = serde_json::json!(["another-source"]);

    assert_eq!(
        project_article_search_page(
            envelope(vec![outside_scope, valid_row()], Some("hackernews")),
            &request(Some("hackernews")),
        )
        .err(),
        Some(HistoryValidationError::InvalidSearchItem)
    );
}

#[test]
fn page_rejects_all_invalid_rows_and_unavailable_status() {
    let mut invalid = row();
    invalid["canonicalUrl"] = serde_json::json!("javascript:alert(1)");
    assert_eq!(
        project_article_search_page(envelope(vec![invalid], None), &request(None)).err(),
        Some(HistoryValidationError::InvalidSearchItem)
    );

    let mut unavailable = envelope(Vec::new(), None);
    unavailable["data"]["status"] = serde_json::json!("unavailable");
    unavailable["data"]["searchMode"] = serde_json::json!("unavailable");
    assert_eq!(
        project_article_search_page(unavailable, &request(None)).err(),
        Some(HistoryValidationError::SearchUnavailable)
    );

    let mut nonempty_unavailable = envelope(vec![valid_row()], None);
    nonempty_unavailable["data"]["status"] = serde_json::json!("unavailable");
    nonempty_unavailable["data"]["searchMode"] = serde_json::json!("unavailable");
    assert_eq!(
        project_article_search_page(nonempty_unavailable, &request(None)).err(),
        Some(HistoryValidationError::InvalidSearchMode)
    );
}

#[test]
fn page_rejects_invalid_count_echo_and_error_envelopes() {
    let mut count_mismatch = envelope(vec![valid_row()], None);
    count_mismatch["meta"]["itemCount"] = serde_json::json!(0);
    assert_eq!(
        project_article_search_page(count_mismatch, &request(None)).err(),
        Some(HistoryValidationError::InvalidSearchMeta)
    );

    let mut echo_mismatch = envelope(vec![valid_row()], None);
    echo_mismatch["data"]["query"] = serde_json::json!("other");
    assert_eq!(
        project_article_search_page(echo_mismatch, &request(None)).err(),
        Some(HistoryValidationError::InvalidSearchEcho)
    );

    let mut diagnosed = envelope(vec![valid_row()], None);
    diagnosed["errors"] = serde_json::json!([{"message": "index warning"}]);
    assert_eq!(
        project_article_search_page(diagnosed, &request(None)).err(),
        Some(HistoryValidationError::InvalidHistoryErrors)
    );
}

#[test]
fn existing_row_projector_keeps_its_optional_field_policy() {
    let projected = project_article_search_item(&row()).expect("valid projected row");
    assert_eq!(projected.source_ids, ["hackernews", "ext.config.feed"]);
    assert_eq!(projected.item.mobile_url, None);
}
