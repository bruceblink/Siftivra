use super::*;
use siftivra_core::briefing::Reader;

fn fixture() -> Value {
    serde_json::from_slice(include_bytes!("../example.json")).unwrap()
}

fn selected_kind(value: &Value) -> Result<SourceContentKind> {
    let loaded = decode(&serde_json::to_vec(value).unwrap())?;
    let detail = loaded
        .snapshot
        .detail(1, &Reader::default(), loaded.as_of_ms)
        .unwrap();
    Ok(detail
        .card
        .update
        .evidence
        .iter()
        .find(|item| item.citation.version == 2)
        .unwrap()
        .content_kind)
}

#[test]
fn old_and_explicit_source_content_are_distinguished() {
    let mut value = fixture();
    assert_eq!(selected_kind(&value).unwrap(), SourceContentKind::Summary);
    value["sources"][1]["content_kind"] = "authorized_excerpt".into();
    assert_eq!(
        selected_kind(&value).unwrap(),
        SourceContentKind::AuthorizedExcerpt
    );
    value["sources"][1]["content_kind"] = "restricted".into();
    assert!(selected_kind(&value).is_err());
    value["sources"][1]["excerpt"] = "".into();
    assert_eq!(
        selected_kind(&value).unwrap(),
        SourceContentKind::Restricted
    );
}

#[test]
fn invalid_content_kind_rejects_the_snapshot() {
    let mut value = fixture();
    for kind in [Value::Null, "unknown".into(), 1.into()] {
        value["sources"][1]["content_kind"] = kind;
        assert!(selected_kind(&value).is_err());
    }
}
