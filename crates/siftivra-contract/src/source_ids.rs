/// Resolves the pinned LatestNews redirect IDs at the response-validation
/// boundary. SourceItems accepts these redirects even when batch selection
/// excludes a disabled canonical source.
pub(crate) fn canonical_source_id(value: &str) -> &str {
    latestnews_source_redirect(value).map_or(value, |(canonical_id, _)| canonical_id)
}

/// Resolves a batch selector using the pinned LatestNews catalog. Redirects
/// to disabled sources remain unchanged so the service can diagnose them.
pub fn canonical_batch_source_id(value: &str) -> &str {
    match latestnews_source_redirect(value) {
        Some((canonical_id, true)) => canonical_id,
        Some((_, false)) | None => value,
    }
}

fn latestnews_source_redirect(value: &str) -> Option<(&'static str, bool)> {
    // Identifier redirects from the pinned LatestNews source directory
    // (de296df70c427be159539793e03f533a9208a96a), not a source catalog copy.
    let (canonical_id, batch_selectable) = match value {
        "v2ex" => ("v2ex-share", true),
        "wallstreetcn" => ("wallstreetcn-quick", true),
        "36kr" => ("36kr-quick", true),
        "pcbeta" => ("pcbeta-windows11", true),
        "cls" => ("cls-telegraph", true),
        "xueqiu" => ("xueqiu-hotstock", true),
        "fastbull" => ("fastbull-express", true),
        "github" => ("github-trending-today", true),
        "bilibili" => ("bilibili-hot-search", true),
        "chongbuluo" => ("chongbuluo-latest", true),
        "tencent" => ("tencent-hot", true),
        "qqvideo" => ("qqvideo-cartoon", false),
        "iqiyi" => ("iqiyi-hot-ranklist", true),
        "youku" => ("youku-webcomic-today", true),
        "amz123" => ("amz123-kx", true),
        "epic" => ("epic-free-game", true),
        _ => return None,
    };
    Some((canonical_id, batch_selectable))
}
