/// Canonicalizes an HTTP(S) URL using the same stable rules as the feed
/// reducer: host and scheme case are normalized, default ports and fragments
/// are removed, and known tracking query keys do not affect deduplication.
pub(crate) fn canonical_url(raw: &str) -> Option<String> {
    let value = raw.trim();
    if value.is_empty()
        || value.encode_utf16().count() > 4_096
        || value
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        return None;
    }
    let (raw_scheme, remainder) = value.split_once("://")?;
    let scheme = if raw_scheme.eq_ignore_ascii_case("http") {
        "http"
    } else if raw_scheme.eq_ignore_ascii_case("https") {
        "https"
    } else {
        return None;
    };
    if remainder.is_empty() || remainder.contains('\\') {
        return None;
    }
    let authority_end = remainder.find(['/', '?', '#']).unwrap_or(remainder.len());
    let authority = &remainder[..authority_end];
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let (raw_host, port) = parse_authority(authority)?;
    let mut host = raw_host.to_ascii_lowercase();
    while let Some(stripped) = host
        .strip_prefix("www.")
        .or_else(|| host.strip_prefix("m."))
    {
        host = stripped.to_owned();
    }
    if host.is_empty() {
        return None;
    }
    let port = match port {
        Some(port) if (scheme == "http" && port == 80) || (scheme == "https" && port == 443) => {
            None
        }
        other => other,
    };
    let remainder = &remainder[authority_end..];
    let remainder = remainder
        .split_once('#')
        .map_or(remainder, |(prefix, _)| prefix);
    let (raw_path, raw_query) = remainder.split_once('?').unwrap_or((remainder, ""));
    let mut path = if raw_path.is_empty() { "/" } else { raw_path };
    while path.len() > 1 && path.ends_with('/') {
        path = &path[..path.len() - 1];
    }
    let query = canonical_query(raw_query);
    let path_query = if query.is_empty() {
        path.to_owned()
    } else {
        format!("{path}?{query}")
    };
    Some(match port {
        Some(port) => format!("{scheme}://{host}:{port}{path_query}"),
        None => format!("{scheme}://{host}{path_query}"),
    })
}

fn parse_authority(authority: &str) -> Option<(&str, Option<u16>)> {
    if authority.starts_with('[') {
        let close = authority.find(']')?;
        let host = &authority[..=close];
        let suffix = &authority[close + 1..];
        let port = if suffix.is_empty() {
            None
        } else {
            Some(suffix.strip_prefix(':')?.parse().ok()?)
        };
        return Some((host, port));
    }
    if authority.matches(':').count() > 1 {
        return None;
    }
    let (host, port) = if let Some((host, port)) = authority.rsplit_once(':') {
        (host, Some(port.parse().ok()?))
    } else {
        (authority, None)
    };
    (!host.is_empty()).then_some((host, port))
}

fn canonical_query(raw_query: &str) -> String {
    raw_query
        .split('&')
        .filter(|part| {
            let key = part.split_once('=').map_or(*part, |(key, _)| key);
            !is_tracking_query_key(key)
        })
        .collect::<Vec<_>>()
        .join("&")
}

fn is_tracking_query_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    key.starts_with("utm_")
        || matches!(
            key.as_str(),
            "spm" | "from" | "ref" | "source" | "share" | "fbclid" | "gclid" | "igshid" | "yclid"
        )
}
