use super::*;

const LIMITS: CrawlLimits = CrawlLimits {
    max_bytes: 4 * 1024,
    max_items: 4,
    max_text_utf16: 8_192,
    max_depth: 16,
};

const STORY_ONE: &[u8] = br#"{"id":42,"type":"story","title":"First","url":"https://example.test/first","time":1700000000}"#;
const STORY_TWO: &[u8] = br#"{"id":43,"type":"story","title":"Second","url":"https://example.test/second","time":1700000001}"#;

#[test]
fn parses_topstories_ids_in_order_and_diagnoses_duplicates() {
    let result = parse_hackernews_story_ids(br#"[42, 43, 42]"#, LIMITS)
        .expect("topstories IDs should parse");
    assert_eq!(result.ids, [42, 43]);
    assert_eq!(result.parser_version, HACKERNEWS_STORY_IDS_PARSER_VERSION);
    assert_eq!(
        result.diagnostics,
        [CrawlDiagnostic::Duplicate {
            item_index: 2,
            canonical_key: "42".to_owned()
        }]
    );
}

#[test]
fn topstories_empty_is_valid_and_invalid_id_shapes_fail_closed() {
    let empty = parse_hackernews_story_ids(b"[]", LIMITS).expect("empty topstories is valid");
    assert!(empty.ids.is_empty());
    assert!(empty.diagnostics.is_empty());
    for input in [
        br#"{}"#.as_slice(),
        br#"[0]"#.as_slice(),
        br#"[-1]"#.as_slice(),
        br#"[1.5]"#.as_slice(),
        br#"["42"]"#.as_slice(),
        br#"[true]"#.as_slice(),
    ] {
        assert!(
            parse_hackernews_story_ids(input, LIMITS).is_err(),
            "invalid topstories shape must fail closed"
        );
    }
}

#[test]
fn topstories_bounds_and_malformed_json_are_rejected() {
    let too_many = CrawlLimits {
        max_items: 1,
        ..LIMITS
    };
    assert_eq!(
        parse_hackernews_story_ids(br"[1,2]", too_many),
        Err(CrawlError::ItemLimitExceeded { max: 1 })
    );
    let too_large = CrawlLimits {
        max_bytes: 2,
        ..LIMITS
    };
    assert_eq!(
        parse_hackernews_story_ids(br"[1]", too_large),
        Err(CrawlError::InputTooLarge { actual: 3, max: 2 })
    );
    assert!(matches!(
        parse_hackernews_story_ids(br"[", LIMITS),
        Err(CrawlError::MalformedJson(_))
    ));
}

#[test]
fn item_responses_preserve_response_order_and_source_identity() {
    let batch = parse_hackernews_item_responses("hackernews", &[STORY_TWO, STORY_ONE], LIMITS)
        .expect("item responses should parse");
    assert_eq!(batch.source_id, "hackernews");
    assert_eq!(
        batch
            .items
            .iter()
            .map(CrawledArticle::id)
            .collect::<Vec<_>>(),
        ["43", "42"]
    );
    assert_eq!(batch.items[0].item.title, "Second");
}

#[test]
fn item_arrays_and_non_story_diagnostics_are_supported() {
    let array = br#"[{"id":42,"type":"story","title":"First","url":"https://example.test/first","time":1700000000},{"id":44,"type":"comment","text":"ignored"},{"id":45,"type":"story","title":"Dead","url":"https://example.test/dead","time":1700000000,"dead":true},{"id":46,"type":"story","title":"Missing URL","time":1700000000}]"#;
    let batch = parse_hackernews_item_responses("hackernews", &[array], LIMITS)
        .expect("array item response should parse");
    assert_eq!(batch.items.len(), 1);
    assert_eq!(batch.items[0].id(), "42");
    assert_eq!(batch.diagnostics.len(), 3);
}

#[test]
fn item_response_root_and_total_bounds_fail_closed() {
    assert!(matches!(
        parse_hackernews_item_responses("hackernews", &[br#"42"#], LIMITS),
        Err(CrawlError::MalformedJson(_))
    ));
    let too_many = CrawlLimits {
        max_items: 1,
        ..LIMITS
    };
    assert_eq!(
        parse_hackernews_item_responses("hackernews", &[STORY_ONE, STORY_TWO], too_many),
        Err(CrawlError::ItemLimitExceeded { max: 1 })
    );
    let too_large = CrawlLimits {
        max_bytes: STORY_ONE.len() - 1,
        ..LIMITS
    };
    assert_eq!(
        parse_hackernews_item_responses("hackernews", &[STORY_ONE], too_large),
        Err(CrawlError::InputTooLarge {
            actual: STORY_ONE.len(),
            max: STORY_ONE.len() - 1
        })
    );
}

#[test]
fn null_item_response_is_a_legal_empty_batch() {
    let batch = parse_hackernews_item_responses("hackernews", &[b"null"], LIMITS)
        .expect("null item response is an empty result");
    assert_eq!(batch.status, CrawlStatus::Empty);
    assert_eq!(batch.health, CrawlHealth::Empty);
    assert!(batch.items.is_empty());
}
