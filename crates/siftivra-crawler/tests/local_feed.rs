use siftivra_core::vnext::feed::{FeedApplication, FeedApply, FeedQuery, FeedScope};
use siftivra_crawler::{CrawlError, parse_local_feed};

const RSS: &[u8] = br#"<rss version="2.0"><channel>
<item><guid>shared</guid><title>First</title><link>https://Example.test:443/a#one</link><pubDate>Tue, 14 Nov 2023 22:13:20 +0000</pubDate></item>
<item><guid>shared</guid><title>Second</title><link>https://example.test/a#two</link></item>
</channel></rss>"#;
const ATOM: &[u8] = br#"<feed xmlns="http://www.w3.org/2005/Atom">
<entry><id>different</id><title>Another source</title><link href="https://example.test/a#one"/><published>2023-11-14T22:13:20Z</published></entry>
</feed>"#;

#[test]
fn local_rss_and_atom_reach_the_feed_without_a_node_or_api() {
    let mut rows = parse_local_feed("rss", RSS).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].original_url, "https://Example.test:443/a#one");
    assert_eq!(rows[0].published_at_ms, Some(1_700_000_000_000));
    assert_eq!(rows[1].published_at_ms, None);
    rows.extend(parse_local_feed("atom", ATOM).unwrap());
    assert_eq!(rows[0].published_at_ms, rows[2].published_at_ms);
    let mut app = FeedApplication::default();
    let ticket = app
        .start(FeedQuery {
            scope: FeedScope::new("local:preview", "offline", "ephemeral").unwrap(),
            sources: ["rss".into(), "atom".into()].into(),
            since_ms: None,
            limit: 30,
        })
        .unwrap();
    assert_eq!(app.apply(&ticket, Ok(rows)), FeedApply::Applied);
    assert_eq!(app.articles().len(), 2);
    assert_eq!(app.articles()[0].observations.len(), 2);
    assert_ne!(app.articles()[0].identity, app.articles()[1].identity);
}

#[test]
fn invalid_or_oversized_input_cannot_commit_partial_rows() {
    let invalid = String::from_utf8(RSS.to_vec())
        .unwrap()
        .replace("https://example.test/a#two", "file:///private");
    assert!(matches!(
        parse_local_feed("rss", invalid.as_bytes()),
        Err(CrawlError::InvalidUrl { item_index: 1 })
    ));
    assert!(matches!(
        parse_local_feed("rss", &vec![0; 2 * 1024 * 1024 + 1]),
        Err(CrawlError::InputTooLarge { .. })
    ));
    assert!(
        parse_local_feed("rss", b"<rss><channel/></rss>")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn preview_cli_groups_local_documents_and_rejects_partial_output() {
    let dir = std::env::temp_dir().join(format!(
        "siftivra-preview-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let rss = dir.join("one.xml");
    let atom = dir.join("two.atom");
    std::fs::write(&rss, RSS).unwrap();
    std::fs::write(&atom, ATOM).unwrap();
    let run = || {
        std::process::Command::new(env!("CARGO_BIN_EXE_siftivra-preview"))
            .args([&rss, &atom])
            .output()
            .unwrap()
    };
    let preview = run();
    assert!(preview.status.success());
    let value: serde_json::Value = serde_json::from_slice(&preview.stdout).unwrap();
    assert_eq!(
        value["articles"][0]["sources"],
        serde_json::json!(["file-1", "file-2"])
    );
    std::fs::write(&atom, b"<feed><entry>").unwrap();
    let invalid = run();
    assert!(!invalid.status.success());
    assert!(invalid.stdout.is_empty());
    assert_eq!(std::fs::read(&rss).unwrap(), RSS);
    std::fs::remove_dir_all(dir).unwrap();
}
