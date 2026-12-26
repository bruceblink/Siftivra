//! Compare the Rust batch adapter with fixtures emitted by the pinned upstream
//! TypeScript selector and response validator. Run explicitly after generating
//! the fixture file with scripts/check_source_batch_parity.mjs.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::{Value, json};
use siftivra_api::{
    FIXTURE_BASE_URL, HttpMethod, HttpResponse, RequestId, SourceBatchRequest,
    build_source_batch_request, decode_batch_for_request,
};
use siftivra_contract::history_since_wire_value;

const REVISION: &str = "de296df70c427be159539793e03f533a9208a96a";

/// The upstream accepts scalar selectors and the singular source field.
/// The Rust wire builder sends arrays and combines source and sources.
fn selectors(value: &Value) -> Result<Vec<String>, String> {
    let values = match value {
        Value::Null => Vec::new(),
        Value::String(_) => vec![value],
        Value::Array(values) => values.iter().collect(),
        _ => return Err("selector must be a string or array".into()),
    };
    values
        .into_iter()
        .map(|value| {
            value
                .as_str()
                .map(|text| text.trim().to_owned())
                .ok_or_else(|| "selector entry must be a string".to_owned())
        })
        .filter(|value| !matches!(value, Ok(text) if text.is_empty()))
        .collect()
}

fn request_context(value: &Value) -> Result<SourceBatchRequest, String> {
    let mut sources = selectors(&value["sources"])?;
    sources.extend(selectors(&value["source"])?);
    // The upstream resolves repeated source IDs once. The Rust builder rejects
    // duplicate spellings, so remove exact duplicates without changing aliases.
    let mut seen = BTreeSet::new();
    sources.retain(|source| seen.insert(source.clone()));
    let limit = match value.get("limit") {
        None | Some(Value::Null) => None,
        Some(limit) => Some(
            limit
                .as_u64()
                .and_then(|limit| usize::try_from(limit).ok())
                .ok_or_else(|| "limit must be an unsigned integer".to_owned())?,
        ),
    };
    Ok(SourceBatchRequest {
        source_ids: sources,
        columns: selectors(&value["column"])?,
        types: selectors(&value["type"])?,
        since: value.get("since").filter(|value| !value.is_null()).cloned(),
        limit,
        latest: false,
    })
}

fn check_case(case: &Value) -> Result<(), String> {
    let request = request_context(&case["request"])?;
    let built = build_source_batch_request(RequestId::new(1), FIXTURE_BASE_URL, &request)
        .map_err(|error| format!("request builder rejected fixture: {error}"))?;
    if built.method != HttpMethod::Post || !built.url.ends_with("/api/v1/sources/batch") {
        return Err("unexpected HTTP method or path".into());
    }
    let wire: Value = serde_json::from_slice(&built.body).map_err(|error| error.to_string())?;
    for (field, expected) in [
        ("sources", &request.source_ids),
        ("column", &request.columns),
        ("type", &request.types),
    ] {
        let expected = if expected.is_empty() {
            None
        } else {
            Some(json!(expected))
        };
        if wire.get(field) != expected.as_ref() {
            return Err(format!("{field} differs in the built request"));
        }
    }
    let since = request
        .since
        .as_ref()
        .map(|since| history_since_wire_value(since).ok_or("invalid since"))
        .transpose()?;
    if wire.get("since") != since.as_ref()
        || wire.get("limit") != request.effective_limit().map(|limit| json!(limit)).as_ref()
        || wire.get("latest").is_some()
    {
        return Err("since, limit or latest differs in the built request".into());
    }

    let response = HttpResponse {
        request_id: RequestId::new(1),
        status: 200,
        headers: Default::default(),
        body: serde_json::to_vec(&case["response"]).map_err(|error| error.to_string())?,
    };
    let expected = case["valid"]
        .as_bool()
        .ok_or("fixture must provide a boolean validation result")?;
    let result = decode_batch_for_request(response, &request);
    if result.is_ok() != expected {
        return Err(format!("upstream valid={expected}, Rust result={result:?}"));
    }
    Ok(())
}

#[test]
#[ignore = "generate pinned upstream fixtures and set SIFTIVRA_PINNED_BATCH_SELECTOR_FIXTURES"]
fn pinned_batch_selector_matches_upstream() {
    let path = std::env::var_os("SIFTIVRA_PINNED_BATCH_SELECTOR_FIXTURES")
        .map(PathBuf::from)
        .expect("set SIFTIVRA_PINNED_BATCH_SELECTOR_FIXTURES to the generated fixture file");
    let bytes = std::fs::read(&path).expect("read pinned selector fixtures");
    let fixtures: Value = serde_json::from_slice(&bytes).expect("parse pinned selector fixtures");
    assert_eq!(
        fixtures["revision"], REVISION,
        "unexpected upstream revision"
    );
    let cases = fixtures["cases"].as_array().expect("fixture cases");
    assert!(!cases.is_empty(), "fixture cases must not be empty");
    let mut names = BTreeSet::new();
    let mut differences = Vec::new();
    for case in cases {
        let name = case["name"].as_str().expect("fixture name");
        assert!(
            !name.is_empty() && names.insert(name),
            "duplicate or empty fixture name"
        );
        if let Err(error) = check_case(case) {
            differences.push(format!("{name}: {error}"));
        }
    }
    assert!(
        differences.is_empty(),
        "{} of {} cases differ:\n{}",
        differences.len(),
        cases.len(),
        differences.join("\n")
    );
}
