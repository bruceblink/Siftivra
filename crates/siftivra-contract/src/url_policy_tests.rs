use super::*;

fn source_metadata(home: Option<&str>) -> SourceMetadataItem {
    SourceMetadataItem {
        id: "rss".into(),
        name: "Example source".into(),
        interval: 60.0,
        color: "primary".into(),
        source_type: "normal".into(),
        disabled: false,
        column: None,
        column_name: None,
        title: None,
        description: None,
        home: home.map(str::to_owned),
        redirect_to: None,
        disable_reason: None,
    }
}

fn source_response(url: &str, mobile_url: Option<&str>) -> SourceBatchResponse {
    SourceBatchResponse {
        data: vec![SourceResponse {
            id: "rss".into(),
            status: SourceStatus::Success,
            name: None,
            updated_time: serde_json::json!(1_780_000_000_000_u64),
            items: vec![NewsItem {
                id: serde_json::json!("article"),
                title: "Article".into(),
                url: url.into(),
                mobile_url: mobile_url.map(str::to_owned),
                pub_date: None,
                extra: None,
            }],
        }],
        meta: BatchMeta {
            generated_at: 1_780_000_000_000.0,
            requested_source_count: 1,
            resolved_source_count: 1,
            partial: false,
            omitted_source_ids: Vec::new(),
            item_count: 1,
            unfiltered_item_count: 1,
            filters: BatchFilters {
                source_ids: vec!["rss".into()],
                columns: Vec::new(),
                types: Vec::new(),
                since: None,
                limit: Some(20),
            },
        },
        errors: Vec::new(),
    }
}

#[test]
fn source_and_node_home_urls_reject_unsafe_authorities() {
    for value in [
        "https:///missing-host",
        "https://user@example.test/article",
        "https://example.test:bad/article",
        "https://example.test:65536/article",
        "https://example.test/a\\b",
        "\nhttps://example.test/article",
        "https://example.test/article\n",
    ] {
        let sources = SourcesResponse {
            data: SourcesData {
                sources: vec![source_metadata(Some(value))],
                columns: Vec::new(),
            },
            meta: SourcesMeta {
                generated_at: 1_780_000_000_000.0,
                source_count: 1,
                redirect_count: 0,
                disabled_count: 0,
                column_count: 0,
            },
            errors: Vec::new(),
        };
        assert_eq!(
            sources.validate(),
            Err(ValidationError::InvalidSourceHome),
            "unsafe source home {value:?} must be rejected"
        );

        let node = NodeResponse {
            data: NodeData {
                node: NodeIdentity {
                    id: "node".into(),
                    name: "LatestNews".into(),
                    version: "1.0.0".into(),
                    homepage: Some(value.into()),
                },
                api_base_path: "/api".into(),
                endpoints: std::collections::BTreeMap::new(),
                connections: serde_json::Value::Null,
                sources: Vec::new(),
                columns: Vec::new(),
            },
            meta: NodeMeta {
                generated_at: 1_780_000_000_000.0,
            },
            errors: Vec::new(),
        };
        assert_eq!(
            node.validate(),
            Err(ValidationError::InvalidNodeHomepage),
            "unsafe node homepage {value:?} must be rejected"
        );
    }
}

#[test]
fn source_item_urls_reject_unsafe_authorities_for_primary_and_mobile_links() {
    for value in [
        "https:///missing-host",
        "https://user@example.test/article",
        "https://example.test:bad/article",
        "https://example.test:65536/article",
        "https://example.test/a\\b",
        "\nhttps://example.test/article",
        "https://example.test/article\n",
    ] {
        assert_eq!(
            source_response(value, None).validate(),
            Err(ValidationError::InvalidItemUrl),
            "unsafe primary URL {value:?} must be rejected"
        );
        assert_eq!(
            source_response("https://example.test/article", Some(value)).validate(),
            Err(ValidationError::InvalidItemUrl),
            "unsafe mobile URL {value:?} must be rejected"
        );
    }

    assert_eq!(
        source_response("https://[::1]:4444/article", None).validate(),
        Ok(())
    );
}
