use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct ParsedUrl {
    pub(super) scheme: String,
    pub(super) host: String,
}

pub(super) fn parse_url(raw: &str) -> Option<ParsedUrl> {
    if raw.is_empty()
        || raw.encode_utf16().count() > 4_096
        || raw
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        return None;
    }
    let (raw_scheme, remainder) = raw.split_once("://")?;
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
    let raw_host = if authority.starts_with('[') {
        let close = authority.find(']')?;
        if !authority[close + 1..].is_empty() && !authority[close + 1..].starts_with(':') {
            return None;
        }
        &authority[..=close]
    } else {
        authority.split(':').next()?
    };
    if authority.starts_with('[') {
        let suffix = &authority[raw_host.len()..];
        if !suffix.is_empty() {
            let port = suffix.strip_prefix(':')?.parse::<u16>().ok()?;
            if port == 0 {
                return None;
            }
        }
    } else if let Some((_, raw_port)) = authority.rsplit_once(':')
        && (authority.matches(':').count() > 1
            || raw_port
                .parse::<u16>()
                .ok()
                .filter(|port| *port > 0)
                .is_none())
    {
        return None;
    }
    let host = normalize_host(raw_host)?;
    Some(ParsedUrl {
        scheme: scheme.to_owned(),
        host,
    })
}

pub(super) fn normalize_host(raw: &str) -> Option<String> {
    let mut host = raw.trim().to_ascii_lowercase();
    if host.starts_with('[') && host.ends_with(']') {
        host = host[1..host.len() - 1].to_owned();
    }
    while let Some(stripped) = host
        .strip_prefix("www.")
        .or_else(|| host.strip_prefix("m."))
    {
        host = stripped.to_owned();
    }
    if host.is_empty()
        || host.len() > 255
        || host.chars().any(|character| {
            character.is_control()
                || character.is_whitespace()
                || matches!(character, '/' | '@' | '\\')
        })
    {
        return None;
    }
    Some(host)
}

pub(super) fn is_private_host(host: &str) -> bool {
    if matches!(host, "localhost" | "localhost.localdomain")
        || host.ends_with(".localhost")
        || host.ends_with(".local")
    {
        return true;
    }
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => is_private_ipv4(ip),
        Ok(IpAddr::V6(ip)) => is_private_ipv6(ip),
        Err(_) => false,
    }
}

fn is_private_ipv4(ip: Ipv4Addr) -> bool {
    let octets = ip.octets();
    octets[0] == 0
        || octets[0] == 10
        || octets[0] == 127
        || (octets[0] == 100 && (64..=127).contains(&octets[1]))
        || (octets[0] == 169 && octets[1] == 254)
        || (octets[0] == 172 && (16..=31).contains(&octets[1]))
        || (octets[0] == 192 && octets[1] == 168)
        || (octets[0] == 192 && octets[1] == 0 && octets[2] == 0)
        || (octets[0] == 198 && (18..=19).contains(&octets[1]))
        || octets[0] >= 224
}

fn is_private_ipv6(ip: Ipv6Addr) -> bool {
    let octets = ip.octets();
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (octets[0] & 0xfe) == 0xfc
        || (octets[0] == 0xfe && (octets[1] & 0xc0) == 0x80)
}

pub(super) fn validate_identifier(value: &str, field: &'static str) -> Result<(), EndpointError> {
    if value.is_empty()
        || value.encode_utf16().count() > 160
        || value
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
    {
        return Err(EndpointError::InvalidIdentifier { field });
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EndpointError {
    InvalidIdentifier { field: &'static str },
    InvalidUrl,
    InvalidHost,
    InsecureTransport,
    PrivateHost,
    EmptyAllowedHosts,
    EndpointHostNotAllowed,
    ZeroDeadline,
    ZeroResponseLimit,
    ResponseLimitExceeded { max: usize, hard_max: usize },
    ZeroItemLimit,
    ZeroParserLimit,
}

impl fmt::Display for EndpointError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier { field } => write!(formatter, "invalid {field}"),
            Self::InvalidUrl => formatter.write_str("invalid endpoint URL"),
            Self::InvalidHost => formatter.write_str("invalid allowed host"),
            Self::InsecureTransport => formatter.write_str("endpoint must use HTTPS"),
            Self::PrivateHost => formatter.write_str("private or local host is not allowed"),
            Self::EmptyAllowedHosts => formatter.write_str("allowed host list is empty"),
            Self::EndpointHostNotAllowed => formatter.write_str("endpoint host is not allowed"),
            Self::ZeroDeadline => formatter.write_str("request deadline must be positive"),
            Self::ZeroResponseLimit => formatter.write_str("response limit must be positive"),
            Self::ResponseLimitExceeded { max, hard_max } => {
                write!(
                    formatter,
                    "response limit {max} exceeds hard maximum {hard_max}"
                )
            }
            Self::ZeroItemLimit => formatter.write_str("item limit must be positive"),
            Self::ZeroParserLimit => formatter.write_str("parser limits must be positive"),
        }
    }
}

impl std::error::Error for EndpointError {}
