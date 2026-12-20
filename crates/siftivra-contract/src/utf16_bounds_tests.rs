use crate::{
    NewsItem, SourceMetadataItem, SourceResponse, SourceStatus, SourcesData, SourcesMeta,
    SourcesResponse, ValidationError,
};

fn source_response(name: Option<String>, title: String) -> SourceResponse {
    SourceResponse {
        id: "rss".into(),
        status: SourceStatus::Success,
        name,
        updated_time: serde_json::json!(1_780_000_000_000_u64),
        items: vec![NewsItem {
            id: serde_json::json!("article"),
            title,
            url: "https://example.test/article".into(),
            mobile_url: None,
            pub_date: None,
            extra: None,
        }],
    }
}

fn source_metadata(name: String) -> SourcesResponse {
    SourcesResponse {
        data: SourcesData {
            sources: vec![SourceMetadataItem {
                id: "rss".into(),
                name,
                interval: 60.0,
                color: "primary".into(),
                source_type: "normal".into(),
                disabled: false,
                column: None,
                column_name: None,
                title: None,
                description: None,
                home: None,
                redirect_to: None,
                disable_reason: None,
            }],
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
    }
}

#[test]
fn source_names_and_titles_use_utf16_units_for_the_500_limit() {
    let valid = "😀".repeat(250);
    assert_eq!(
        source_response(Some(valid.clone()), "title".into()).validate(),
        Ok(())
    );
    assert_eq!(source_metadata(valid).validate(), Ok(()));

    let invalid_name = "😀".repeat(251);
    assert_eq!(
        source_response(Some(invalid_name.clone()), "title".into()).validate(),
        Err(ValidationError::InvalidSourceName)
    );
    assert_eq!(
        source_metadata(invalid_name).validate(),
        Err(ValidationError::InvalidSourceName)
    );

    assert_eq!(
        source_response(None, "😀".repeat(251)).validate(),
        Err(ValidationError::InvalidItemTitle)
    );
}
