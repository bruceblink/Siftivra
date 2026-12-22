use super::*;

const RSS: &[u8] = br#"<?xml version="1.0"?>
<rss version="2.0"><channel><title>Example</title>
<item><guid>rss-1</guid><title>First &amp; story</title><link>https://example.test/a#fragment</link><pubDate>Tue, 14 Nov 2023 00:00:00 GMT</pubDate><description>Summary text</description></item>
<item><guid>rss-2</guid><title>Second</title><link>https://example.test/b</link><dc:date xmlns:dc="http://purl.org/dc/elements/1.1/">2023-11-15</dc:date></item>
</channel></rss>"#;

const ATOM: &[u8] = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Example</title>
<entry><id>atom-1</id><title>Atom first</title><link rel="self" href="https://example.test/self"/><link rel="alternate" href="https://example.test/atom"/><published>2023-11-14T00:00:00Z</published><summary>Atom summary</summary></entry>
</feed>"#;

#[test]
fn parses_rss_items_and_canonicalizes_urls() {
    let result = parse_feed("rss", RSS, CrawlLimits::default()).expect("RSS fixture parses");
    assert_eq!(result.format, FeedFormat::Rss2);
    assert_eq!(result.status, CrawlStatus::Complete);
    assert_eq!(result.items.len(), 2);
    assert_eq!(result.items[0].id(), "rss-1");
    assert_eq!(result.items[0].item.title, "First & story");
    assert_eq!(result.items[0].item.url, "https://example.test/a");
    assert_eq!(result.items[0].summary.as_deref(), Some("Summary text"));
    assert_eq!(
        result.items[1].item.pub_date,
        Some(serde_json::json!("2023-11-15"))
    );
}

#[test]
fn parses_atom_alternate_link_and_namespaces() {
    let result = parse_feed("atom", ATOM, CrawlLimits::default()).expect("Atom fixture parses");
    assert_eq!(result.format, FeedFormat::Atom);
    assert_eq!(result.items.len(), 1);
    assert_eq!(result.items[0].id(), "atom-1");
    assert_eq!(result.items[0].item.url, "https://example.test/atom");
}

#[test]
fn empty_feed_is_a_valid_empty_result() {
    let result = parse_feed(
        "rss",
        br#"<rss version="2.0"><channel><title>Empty</title></channel></rss>"#,
        CrawlLimits::default(),
    )
    .expect("empty RSS is valid");
    assert_eq!(result.status, CrawlStatus::Empty);
    assert_eq!(result.health, CrawlHealth::Empty);
    assert!(result.items.is_empty());

    let empty_root =
        parse_feed("rss", br#"<rss/>"#, CrawlLimits::default()).expect("empty RSS root is valid");
    assert_eq!(empty_root.health, CrawlHealth::Empty);
}

#[test]
fn preserves_feed_order_and_accepts_missing_dates() {
    let xml = br#"<rss><channel>
        <item><guid>newer</guid><title>Newer</title><link>https://example.test/newer</link><pubDate>2024-01-02</pubDate></item>
        <item><guid>older</guid><title>Older</title><link>https://example.test/older</link></item>
    </channel></rss>"#;
    let result = parse_feed("rss", xml, CrawlLimits::default()).expect("unordered items parse");
    assert_eq!(result.items[0].id(), "newer");
    assert_eq!(result.items[1].id(), "older");
    assert_eq!(result.items[1].item.pub_date, None);
}

#[test]
fn duplicate_urls_are_diagnosed_and_deduplicated() {
    let xml = br#"<rss><channel>
        <item><guid>one</guid><title>One</title><link>https://example.test/story#one</link></item>
        <item><guid>two</guid><title>Two</title><link>https://example.test/story#two</link></item>
    </channel></rss>"#;
    let result = parse_feed("rss", xml, CrawlLimits::default()).expect("duplicates parse");
    assert_eq!(result.items.len(), 1);
    assert_eq!(result.diagnostics.len(), 1);
    assert!(matches!(
        result.diagnostics[0],
        CrawlDiagnostic::Duplicate { .. }
    ));
}

#[test]
fn malformed_and_missing_fields_fail_closed() {
    assert!(matches!(
        parse_feed("rss", b"<rss><channel>", CrawlLimits::default()),
        Err(CrawlError::MalformedXml(_))
    ));
    let missing_title = br#"<rss><channel><item><guid>id</guid><link>https://example.test</link></item></channel></rss>"#;
    assert_eq!(
        parse_feed("rss", missing_title, CrawlLimits::default()),
        Err(CrawlError::MissingField {
            item_index: 0,
            field: "title"
        })
    );
    assert_eq!(
        parse_feed(
            "rss",
            br#"<rss><channel><item/></channel></rss>"#,
            CrawlLimits::default()
        ),
        Err(CrawlError::MissingField {
            item_index: 0,
            field: "entry body"
        })
    );
}

#[test]
fn bounds_and_unsafe_urls_fail_closed() {
    let xml = br#"<rss><channel><item><guid>id</guid><title>Title</title><link>https://example.test</link></item></channel></rss>"#;
    assert!(matches!(
        parse_feed(
            "rss",
            xml,
            CrawlLimits {
                max_bytes: 4,
                ..CrawlLimits::default()
            }
        ),
        Err(CrawlError::InputTooLarge { .. })
    ));
    let unsafe_url = br#"<rss><channel><item><guid>id</guid><title>Title</title><link>javascript:alert(1)</link></item></channel></rss>"#;
    assert_eq!(
        parse_feed("rss", unsafe_url, CrawlLimits::default()),
        Err(CrawlError::InvalidUrl { item_index: 0 })
    );
    let too_many = br#"<rss><channel><item><guid>one</guid><title>One</title><link>https://example.test/one</link></item><item><guid>two</guid><title>Two</title><link>https://example.test/two</link></item></channel></rss>"#;
    assert_eq!(
        parse_feed(
            "rss",
            too_many,
            CrawlLimits {
                max_items: 1,
                ..CrawlLimits::default()
            }
        ),
        Err(CrawlError::ItemLimitExceeded { max: 1 })
    );
}

#[test]
fn source_id_and_text_bounds_are_checked() {
    let xml = br#"<rss><channel><item><guid>id</guid><title>Title</title><link>https://example.test</link></item></channel></rss>"#;
    assert_eq!(
        parse_feed("bad id", xml, CrawlLimits::default()),
        Err(CrawlError::InvalidSourceId)
    );
    assert!(matches!(
        parse_feed(
            "rss",
            xml,
            CrawlLimits {
                max_text_utf16: 2,
                ..CrawlLimits::default()
            }
        ),
        Err(CrawlError::FieldTooLong { .. })
    ));
}

#[test]
fn enforces_contract_field_bounds() {
    let long_title = "t".repeat(501);
    let xml = format!(
        "<rss><channel><item><guid>id</guid><title>{long_title}</title><link>https://example.test</link></item></channel></rss>"
    );
    assert_eq!(
        parse_feed("rss", xml.as_bytes(), CrawlLimits::default()),
        Err(CrawlError::FieldTooLong {
            item_index: 0,
            field: "title",
            max: 500,
        })
    );
    let invalid_port = br#"<rss><channel><item><guid>id</guid><title>Title</title><link>https://example.test:bad</link></item></channel></rss>"#;
    assert_eq!(
        parse_feed("rss", invalid_port, CrawlLimits::default()),
        Err(CrawlError::InvalidUrl { item_index: 0 })
    );

    let normalized = br#"<rss><channel><item><guid>normalized</guid><title>Title</title><link>HTTPS://WWW.Example.test:443/story/?utm_source=feed&amp;keep=1#fragment</link></item></channel></rss>"#;
    let result = parse_feed("rss", normalized, CrawlLimits::default()).expect("URL normalizes");
    assert_eq!(
        result.items[0].item.url,
        "https://example.test/story?keep=1"
    );
}

#[test]
fn parses_utf16_input_with_xml_declaration() {
    let xml = r#"<?xml version="1.0" encoding="UTF-16"?><rss><channel><item><guid>utf16</guid><title>标题</title><link>https://example.test/utf16</link></item></channel></rss>"#;
    let mut encoded = vec![0xff, 0xfe];
    for code_unit in xml.encode_utf16() {
        encoded.extend(code_unit.to_le_bytes());
    }
    let result = parse_feed("rss", &encoded, CrawlLimits::default()).expect("UTF-16 parses");
    assert_eq!(result.items[0].item.title, "标题");
}

#[test]
fn doctype_is_rejected() {
    let xml = br#"<!DOCTYPE rss><rss><channel></channel></rss>"#;
    assert!(matches!(
        parse_feed("rss", xml, CrawlLimits::default()),
        Err(CrawlError::MalformedXml(_))
    ));
}

#[test]
fn parses_hackernews_story_metadata_and_preserves_order() {
    let input = br#"[
        {"id": 42, "type": "story", "title": "First", "url": "https://example.test/first#comments", "time": 1700000000, "by": "alice", "descendants": 3, "unknown": {"ignored": true}},
        {"id": 43, "type": "story", "title": "Second", "url": "https://example.test/second", "time": "1700000001", "by": "bob", "descendants": 0}
    ]"#;
    let result = parse_hackernews("hackernews", input, CrawlLimits::default())
        .expect("Hacker News stories parse");
    assert_eq!(result.format, FeedFormat::HackerNewsApi);
    assert_eq!(result.parser_version, HACKERNEWS_PARSER_VERSION);
    assert_eq!(result.status, CrawlStatus::Complete);
    assert_eq!(result.health, CrawlHealth::Healthy);
    assert_eq!(result.items.len(), 2);
    assert_eq!(result.items[0].id(), "42");
    assert_eq!(
        result.items[0].item.pub_date,
        Some(serde_json::json!(1_700_000_000_000_u64))
    );
    assert_eq!(result.items[0].author.as_deref(), Some("alice"));
    assert_eq!(result.items[0].descendants, Some(3));
    assert_eq!(result.items[0].item.url, "https://example.test/first");
    assert_eq!(result.items[1].id(), "43");
}

#[test]
fn skips_non_story_dead_deleted_and_missing_url_items_with_diagnostics() {
    let input = br#"[
        {"id": 1, "type": "comment", "text": "do not retain"},
        {"id": 5, "type": "poll", "title": "Poll", "time": 1700000000},
        {"id": 6, "type": "job", "title": "Job", "time": 1700000000},
        {"id": 2, "type": "story", "title": "Deleted", "url": "https://example.test/deleted", "time": 1700000000, "deleted": true},
        {"id": 3, "type": "story", "title": "Dead", "url": "https://example.test/dead", "time": 1700000000, "dead": true},
        {"id": 4, "type": "story", "title": "Ask without URL", "time": 1700000000}
    ]"#;
    let result = parse_hackernews("hackernews", input, CrawlLimits::default())
        .expect("skipped records remain a valid diagnostic result");
    assert_eq!(result.status, CrawlStatus::Empty);
    assert_eq!(result.health, CrawlHealth::Empty);
    assert!(result.items.is_empty());
    assert_eq!(result.diagnostics.len(), 6);
    assert!(
        result
            .diagnostics
            .iter()
            .all(|diagnostic| matches!(diagnostic, CrawlDiagnostic::Skipped { .. }))
    );
}

#[test]
fn rejects_invalid_hackernews_story_fields_fail_closed() {
    let invalid_id = br#"{"id":"not-numeric","type":"story","title":"Title","url":"https://example.test","time":1700000000}"#;
    assert!(matches!(
        parse_hackernews("hackernews", invalid_id, CrawlLimits::default()),
        Err(CrawlError::InvalidItem { .. })
    ));

    let missing_title =
        br#"{"id":1,"type":"story","url":"https://example.test","time":1700000000}"#;
    assert_eq!(
        parse_hackernews("hackernews", missing_title, CrawlLimits::default()),
        Err(CrawlError::MissingField {
            item_index: 0,
            field: "title"
        })
    );

    let missing_time = br#"{"id":1,"type":"story","title":"Title","url":"https://example.test"}"#;
    assert_eq!(
        parse_hackernews("hackernews", missing_time, CrawlLimits::default()),
        Err(CrawlError::MissingField {
            item_index: 0,
            field: "time"
        })
    );
}

#[test]
fn hackernews_duplicates_bounds_and_malformed_json_fail_closed() {
    let duplicate = br#"[
        {"id":1,"type":"story","title":"One","url":"https://example.test/story#one","time":1700000000},
        {"id":2,"type":"story","title":"Two","url":"https://example.test/story#two","time":1700000001}
    ]"#;
    let result = parse_hackernews("hackernews", duplicate, CrawlLimits::default())
        .expect("duplicate URLs remain diagnostic");
    assert_eq!(result.items.len(), 1);
    assert!(matches!(
        result.diagnostics.as_slice(),
        [CrawlDiagnostic::Duplicate { .. }]
    ));

    assert!(matches!(
        parse_hackernews("hackernews", b"{bad", CrawlLimits::default()),
        Err(CrawlError::MalformedJson(_))
    ));
    let too_many = br#"[{"id":1,"type":"story","title":"One","url":"https://example.test","time":1700000000},{"id":2,"type":"story","title":"Two","url":"https://example.test/two","time":1700000001}]"#;
    assert_eq!(
        parse_hackernews(
            "hackernews",
            too_many,
            CrawlLimits {
                max_items: 1,
                ..CrawlLimits::default()
            },
        ),
        Err(CrawlError::ItemLimitExceeded { max: 1 })
    );
}

#[test]
fn hackernews_text_url_and_timestamp_bounds_are_checked() {
    let long_title = serde_json::json!({
        "id": 1,
        "type": "story",
        "title": "x".repeat(10),
        "url": "https://example.test",
        "time": 1700000000
    });
    let input = serde_json::to_vec(&long_title).expect("fixture serializes");
    assert!(matches!(
        parse_hackernews(
            "hackernews",
            &input,
            CrawlLimits {
                max_text_utf16: 2,
                ..CrawlLimits::default()
            },
        ),
        Err(CrawlError::FieldTooLong { field: "title", .. })
    ));

    let invalid_time =
        br#"{"id":1,"type":"story","title":"Title","url":"https://example.test","time":0}"#;
    assert!(matches!(
        parse_hackernews("hackernews", invalid_time, CrawlLimits::default()),
        Err(CrawlError::InvalidItem { .. })
    ));

    let too_large = br#"{"id":1,"type":"story","title":"Title","url":"https://example.test","time":1700000000}"#;
    assert!(matches!(
        parse_hackernews(
            "hackernews",
            too_large,
            CrawlLimits {
                max_bytes: too_large.len() - 1,
                ..CrawlLimits::default()
            },
        ),
        Err(CrawlError::InputTooLarge { .. })
    ));

    let long_url = serde_json::json!({
        "id": 1,
        "type": "story",
        "title": "Title",
        "url": format!("https://example.test/{}", "x".repeat(4_100)),
        "time": 1700000000
    });
    let input = serde_json::to_vec(&long_url).expect("fixture serializes");
    assert!(matches!(
        parse_hackernews("hackernews", &input, CrawlLimits::default()),
        Err(CrawlError::FieldTooLong { field: "url", .. })
    ));

    let deep_unknown = br#"{"id":1,"type":"story","title":"Title","url":"https://example.test","time":1700000000,"unknown":{"nested":true}}"#;
    assert_eq!(
        parse_hackernews(
            "hackernews",
            deep_unknown,
            CrawlLimits {
                max_depth: 1,
                ..CrawlLimits::default()
            },
        ),
        Err(CrawlError::DepthLimitExceeded { max: 1 })
    );
}
