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
