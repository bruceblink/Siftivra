use super::*;

const FEED: &[u8] = br#"<?xml version="1.0"?>
<rss version="2.0">
  <channel>
    <title>Rust Blog</title>
    <item>
      <guid>rust-blog-1</guid>
      <title>Bounded source adapters</title>
      <link>https://blog.rust-lang.org/2026/12/20/bounded.html?utm_source=test#fragment</link>
      <pubDate>2026-12-20T00:00:00Z</pubDate>
      <description>This body is intentionally discarded.</description>
    </item>
  </channel>
</rss>"#;

#[test]
fn endpoint_identity_is_stable_for_documented_feeds() {
    let main = RustBlogFeed::Main;
    assert_eq!(main.source_id(), "rust-blog");
    assert_eq!(main.endpoint_id(), "main-feed");
    assert_eq!(main.url(), "https://blog.rust-lang.org/feed.xml");
    assert_eq!(
        main.endpoint().expect("main endpoint is valid").kind,
        CrawlerSourceKind::Rss
    );

    let inside = RustBlogFeed::InsideRust;
    assert_eq!(inside.source_id(), "rust-blog-inside-rust");
    assert_eq!(
        inside.url(),
        "https://blog.rust-lang.org/inside-rust/feed.xml"
    );

    let tag = RustBlogFeed::tag("async").expect("tag slug is valid");
    assert_eq!(tag.source_id(), "rust-blog-tag-async");
    assert_eq!(tag.endpoint_id(), "tag-async-feed");
    assert_eq!(tag.url(), "https://blog.rust-lang.org/tags/async/feed.xml");
}

#[test]
fn tag_slug_rejects_path_query_and_case_injection() {
    let too_long = "a".repeat(65);
    for slug in [
        "",
        "Async",
        "a/b",
        "a?b",
        "-async",
        "async-",
        too_long.as_str(),
    ] {
        assert!(RustBlogFeed::tag(slug).is_err(), "slug {slug:?} must fail");
    }
}

#[test]
fn parses_metadata_and_discards_summary_content() {
    let batch = parse_rust_blog(&RustBlogFeed::Main, FEED, CrawlLimits::default())
        .expect("Rust Blog fixture parses");
    assert_eq!(batch.source_id, "rust-blog");
    assert_eq!(batch.items.len(), 1);
    assert_eq!(batch.items[0].item.title, "Bounded source adapters");
    assert_eq!(
        batch.items[0].item.url,
        "https://blog.rust-lang.org/2026/12/20/bounded.html"
    );
    assert_eq!(batch.items[0].summary, None);
    assert_eq!(batch.items[0].author, None);
    assert_eq!(batch.items[0].descendants, None);
}

#[test]
fn parses_tag_feed_through_contract_boundary() {
    let tag = RustBlogFeed::tag("async").expect("tag slug is valid");
    let feed = br#"<rss version="2.0"><channel>
      <item>
        <guid>rust-blog-tag-async-1</guid>
        <title>Async Rust patterns</title>
        <link>https://blog.rust-lang.org/2026/12/20/async-patterns.html?utm_source=fixture</link>
        <pubDate>2026-12-20T01:00:00Z</pubDate>
        <description>Source content is removed at the Rust Blog boundary.</description>
        <author>author@example.com</author>
      </item>
    </channel></rss>"#;

    let batch =
        parse_rust_blog(&tag, feed, CrawlLimits::default()).expect("Rust Blog tag fixture parses");
    assert_eq!(batch.source_id, "rust-blog-tag-async");
    assert_eq!(batch.items.len(), 1);
    assert_eq!(batch.items[0].item.title, "Async Rust patterns");
    assert_eq!(
        batch.items[0].item.url,
        "https://blog.rust-lang.org/2026/12/20/async-patterns.html"
    );
    assert_eq!(batch.items[0].summary, None);
    assert_eq!(batch.items[0].author, None);
    assert_eq!(batch.items[0].descendants, None);

    let response = crate::project_source_response(&batch, 1_797_735_600_000)
        .expect("tag batch projects into the contract response");
    assert_eq!(response.id, "rust-blog-tag-async");
    response.validate().expect("tag response validates");
}

#[test]
fn foreign_article_url_fails_closed() {
    let input = br#"<rss><channel><item>
      <guid>foreign</guid><title>Foreign</title>
      <link>https://example.com/foreign</link>
    </item></channel></rss>"#;
    assert_eq!(
        parse_rust_blog(&RustBlogFeed::Main, input, CrawlLimits::default()),
        Err(CrawlError::InvalidUrl { item_index: 0 })
    );
}

#[test]
fn malformed_and_bounded_inputs_are_rejected_by_source_boundary() {
    assert!(matches!(
        parse_rust_blog(
            &RustBlogFeed::Main,
            FEED,
            CrawlLimits {
                max_bytes: FEED.len() - 1,
                ..CrawlLimits::default()
            }
        ),
        Err(CrawlError::InputTooLarge { .. })
    ));
    assert!(matches!(
        parse_rust_blog(
            &RustBlogFeed::Main,
            b"<rss><channel>",
            CrawlLimits::default()
        ),
        Err(CrawlError::MalformedXml(_))
    ));
}

#[test]
fn atom_is_supported_without_retaining_content() {
    let atom = br#"<feed xmlns="http://www.w3.org/2005/Atom">
      <entry>
        <id>https://blog.rust-lang.org/inside-rust/entry</id>
        <title>Inside Rust</title>
        <link rel="alternate" href="https://blog.rust-lang.org/inside-rust/entry"/>
        <updated>2026-12-20T00:00:00Z</updated>
        <content>Discarded content</content>
      </entry>
    </feed>"#;
    let batch = parse_rust_blog(&RustBlogFeed::InsideRust, atom, CrawlLimits::default())
        .expect("Atom fixture parses");
    assert_eq!(batch.format, FeedFormat::Atom);
    assert_eq!(batch.items[0].summary, None);
}
