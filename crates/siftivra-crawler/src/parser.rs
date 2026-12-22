use std::collections::BTreeSet;

use quick_xml::Reader;
use quick_xml::encoding::DecodingReader;
use quick_xml::events::{BytesRef, BytesStart, Event};
use siftivra_contract::NewsItem;

use crate::{
    CrawlBatch, CrawlDiagnostic, CrawlError, CrawlHealth, CrawlLimits, CrawlStatus, CrawledArticle,
    FeedFormat, PARSER_VERSION,
};

#[derive(Default)]
struct ItemFields {
    id: Option<String>,
    title: Option<String>,
    url: Option<String>,
    date: Option<String>,
    summary: Option<String>,
}

/// Parses one bounded RSS 2.0 or Atom document without performing I/O.
pub fn parse_feed(
    source_id: &str,
    input: &[u8],
    limits: CrawlLimits,
) -> Result<CrawlBatch, CrawlError> {
    validate_source_id(source_id)?;
    if input.len() > limits.max_bytes {
        return Err(CrawlError::InputTooLarge {
            actual: input.len(),
            max: limits.max_bytes,
        });
    }

    let mut reader = Reader::from_reader(DecodingReader::new(input));
    // Preserve spaces around entity references. Individual fields are trimmed
    // after all text fragments have been joined in `read_text`.
    reader.config_mut().trim_text(false);
    reader.config_mut().check_end_names = true;
    let mut buffer = Vec::new();
    let mut depth = 0;
    let mut format = None;
    let mut items = Vec::new();
    let mut diagnostics = Vec::new();
    let mut seen = BTreeSet::new();
    let mut item_index = 0;

    loop {
        let event = reader
            .read_event_into(&mut buffer)
            .map_err(|error| CrawlError::MalformedXml(error.to_string()))?;
        match event {
            Event::Start(start) => {
                depth += 1;
                check_depth(depth, limits.max_depth)?;
                let local = local_name(start.local_name().into_inner());
                if depth == 1 {
                    format = match local.as_str() {
                        "rss" => Some(FeedFormat::Rss2),
                        "feed" => Some(FeedFormat::Atom),
                        _ => return Err(CrawlError::UnsupportedFormat),
                    };
                } else if matches!(local.as_str(), "item" | "entry") {
                    let entry_format = format.ok_or(CrawlError::UnsupportedFormat)?;
                    item_index += 1;
                    if item_index > limits.max_items {
                        return Err(CrawlError::ItemLimitExceeded {
                            max: limits.max_items,
                        });
                    }
                    let owned = start.to_owned();
                    let fields =
                        read_item(&mut reader, &owned, entry_format, item_index - 1, &limits)?;
                    let article =
                        normalize_item(source_id, fields, entry_format, item_index - 1, &limits)?;
                    if seen.insert(article.canonical_key.clone()) {
                        items.push(article);
                    } else {
                        diagnostics.push(CrawlDiagnostic::Duplicate {
                            item_index: item_index - 1,
                            canonical_key: article.canonical_key,
                        });
                    }
                    depth -= 1;
                }
            }
            Event::Empty(empty) => {
                check_depth(depth.saturating_add(1), limits.max_depth)?;
                let local = local_name(empty.local_name().into_inner());
                if depth == 0 {
                    format = match local.as_str() {
                        "rss" => Some(FeedFormat::Rss2),
                        "feed" => Some(FeedFormat::Atom),
                        _ => return Err(CrawlError::UnsupportedFormat),
                    };
                } else if matches!(local.as_str(), "item" | "entry") {
                    return Err(CrawlError::MissingField {
                        item_index,
                        field: "entry body",
                    });
                }
            }
            Event::End(_) => {
                if depth == 0 {
                    return Err(CrawlError::MalformedXml("unexpected end tag".to_owned()));
                }
                depth -= 1;
            }
            Event::Eof => {
                if depth != 0 {
                    return Err(CrawlError::MalformedXml(
                        "unexpected end of document".to_owned(),
                    ));
                }
                break;
            }
            Event::Text(_)
            | Event::CData(_)
            | Event::Comment(_)
            | Event::Decl(_)
            | Event::PI(_) => {}
            Event::DocType(_) => {
                return Err(CrawlError::MalformedXml(
                    "DOCTYPE is not allowed".to_owned(),
                ));
            }
            Event::GeneralRef(_) => {
                return Err(CrawlError::MalformedXml(
                    "unexpected entity reference".to_owned(),
                ));
            }
        }
        buffer.clear();
    }

    let format = format.ok_or(CrawlError::UnsupportedFormat)?;
    let status = if items.is_empty() {
        CrawlStatus::Empty
    } else {
        CrawlStatus::Complete
    };
    let health = if items.is_empty() {
        CrawlHealth::Empty
    } else if diagnostics.is_empty() {
        CrawlHealth::Healthy
    } else {
        CrawlHealth::HealthyWithDiagnostics
    };
    Ok(CrawlBatch {
        source_id: source_id.to_owned(),
        format,
        parser_version: PARSER_VERSION,
        status,
        health,
        items,
        diagnostics,
    })
}

fn read_item(
    reader: &mut Reader<DecodingReader<&[u8]>>,
    item_start: &BytesStart<'_>,
    format: FeedFormat,
    item_index: usize,
    limits: &CrawlLimits,
) -> Result<ItemFields, CrawlError> {
    let item_name = local_name(item_start.local_name().into_inner());
    let mut fields = ItemFields::default();
    let mut buffer = Vec::new();
    loop {
        let event = reader
            .read_event_into(&mut buffer)
            .map_err(|error| CrawlError::MalformedXml(error.to_string()))?;
        match event {
            Event::Start(start) => {
                let local = local_name(start.local_name().into_inner());
                match field_name(&local, format) {
                    Some(Field::Link) => {
                        let owned = start.to_owned();
                        let href = attribute_value(&owned, "href")?;
                        if href.is_some() {
                            if attribute_value(&owned, "rel")?.is_none_or(|rel| {
                                rel.eq_ignore_ascii_case("alternate") || rel.trim().is_empty()
                            }) {
                                fields.url = Some(href.unwrap_or_default());
                            }
                            skip_element(reader, &owned, limits, item_index)?;
                        } else {
                            fields.url =
                                Some(read_text(reader, &owned, limits, item_index, "url")?);
                        }
                    }
                    Some(Field::Id) => {
                        let owned = start.to_owned();
                        fields.id = Some(read_text(reader, &owned, limits, item_index, "id")?);
                    }
                    Some(Field::Title) => {
                        let owned = start.to_owned();
                        fields.title =
                            Some(read_text(reader, &owned, limits, item_index, "title")?);
                    }
                    Some(Field::Date) => {
                        let owned = start.to_owned();
                        let value = read_text(reader, &owned, limits, item_index, "date")?;
                        if fields.date.is_none() || local == "published" || local == "pubdate" {
                            fields.date = Some(value);
                        }
                    }
                    Some(Field::Summary) => {
                        let owned = start.to_owned();
                        let value = read_text(reader, &owned, limits, item_index, "summary")?;
                        if fields.summary.is_none() || local == "description" || local == "summary"
                        {
                            fields.summary = Some(value);
                        }
                    }
                    None => {
                        let owned = start.to_owned();
                        skip_element(reader, &owned, limits, item_index)?;
                    }
                }
            }
            Event::Empty(empty) => {
                if field_name(&local_name(empty.local_name().into_inner()), format)
                    == Some(Field::Link)
                {
                    let owned = empty.to_owned();
                    if attribute_value(&owned, "rel")?.is_none_or(|rel| {
                        rel.eq_ignore_ascii_case("alternate") || rel.trim().is_empty()
                    }) && let Some(href) = attribute_value(&owned, "href")?
                    {
                        fields.url = Some(href);
                    }
                }
            }
            Event::End(end) => {
                if local_name(end.name().local_name().into_inner()) == item_name {
                    break;
                }
                return Err(CrawlError::MalformedXml(
                    "mismatched item end tag".to_owned(),
                ));
            }
            Event::Eof => {
                return Err(CrawlError::MalformedXml(
                    "unexpected end of item".to_owned(),
                ));
            }
            Event::Text(_)
            | Event::CData(_)
            | Event::Comment(_)
            | Event::Decl(_)
            | Event::PI(_) => {}
            Event::DocType(_) => {
                return Err(CrawlError::MalformedXml(
                    "DOCTYPE is not allowed".to_owned(),
                ));
            }
            Event::GeneralRef(_) => {
                return Err(CrawlError::MalformedXml(
                    "unexpected entity reference".to_owned(),
                ));
            }
        }
        buffer.clear();
    }
    Ok(fields)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Field {
    Id,
    Title,
    Link,
    Date,
    Summary,
}

fn field_name(local: &str, format: FeedFormat) -> Option<Field> {
    match (format, local) {
        (FeedFormat::Rss2, "guid") | (FeedFormat::Atom, "id") => Some(Field::Id),
        (_, "title") => Some(Field::Title),
        (_, "link") => Some(Field::Link),
        (FeedFormat::Rss2, "pubdate" | "date") | (FeedFormat::Atom, "published" | "updated") => {
            Some(Field::Date)
        }
        (FeedFormat::Rss2, "description") | (FeedFormat::Atom, "summary" | "content") => {
            Some(Field::Summary)
        }
        _ => None,
    }
}

fn read_text(
    reader: &mut Reader<DecodingReader<&[u8]>>,
    start: &BytesStart<'_>,
    limits: &CrawlLimits,
    item_index: usize,
    field: &'static str,
) -> Result<String, CrawlError> {
    let target = local_name(start.local_name().into_inner());
    let mut depth = 1;
    let mut output = String::new();
    let mut buffer = Vec::new();
    loop {
        let event = reader
            .read_event_into(&mut buffer)
            .map_err(|error| CrawlError::MalformedXml(error.to_string()))?;
        match event {
            Event::Text(text) => {
                append_text(&mut output, text.as_ref(), limits, item_index, field)?
            }
            Event::CData(text) => {
                append_text(&mut output, text.as_ref(), limits, item_index, field)?
            }
            Event::GeneralRef(reference) => {
                append_general_ref(&mut output, &reference, limits, item_index, field)?;
            }
            Event::Start(_) => {
                depth += 1;
                check_depth(depth, limits.max_depth)?;
            }
            Event::Empty(_) => {}
            Event::End(end) => {
                depth -= 1;
                if depth == 0 {
                    if local_name(end.name().local_name().into_inner()) != target {
                        return Err(CrawlError::MalformedXml(
                            "mismatched field end tag".to_owned(),
                        ));
                    }
                    break;
                }
            }
            Event::Eof => {
                return Err(CrawlError::MalformedXml(
                    "unexpected end of field".to_owned(),
                ));
            }
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) => {}
            Event::DocType(_) => {
                return Err(CrawlError::MalformedXml(
                    "DOCTYPE is not allowed".to_owned(),
                ));
            }
        }
        buffer.clear();
    }
    Ok(output.trim().to_owned())
}

fn skip_element(
    reader: &mut Reader<DecodingReader<&[u8]>>,
    start: &BytesStart<'_>,
    limits: &CrawlLimits,
    item_index: usize,
) -> Result<(), CrawlError> {
    let target = local_name(start.local_name().into_inner());
    let mut depth = 1;
    let mut buffer = Vec::new();
    loop {
        let event = reader
            .read_event_into(&mut buffer)
            .map_err(|error| CrawlError::MalformedXml(error.to_string()))?;
        match event {
            Event::Start(_) => {
                depth += 1;
                check_depth(depth, limits.max_depth)?;
            }
            Event::End(end) => {
                depth -= 1;
                if depth == 0 {
                    if local_name(end.name().local_name().into_inner()) != target {
                        return Err(CrawlError::MalformedXml(
                            "mismatched skipped end tag".to_owned(),
                        ));
                    }
                    break;
                }
            }
            Event::Eof => {
                return Err(CrawlError::MalformedXml(
                    "unexpected end of skipped field".to_owned(),
                ));
            }
            Event::DocType(_) => {
                return Err(CrawlError::MalformedXml(
                    "DOCTYPE is not allowed".to_owned(),
                ));
            }
            Event::Text(_)
            | Event::CData(_)
            | Event::Empty(_)
            | Event::Comment(_)
            | Event::Decl(_)
            | Event::PI(_) => {}
            Event::GeneralRef(_) => {
                return Err(CrawlError::MalformedXml(
                    "unsupported entity reference".to_owned(),
                ));
            }
        }
        buffer.clear();
    }
    let _ = item_index;
    Ok(())
}

fn append_text(
    output: &mut String,
    fragment: &str,
    limits: &CrawlLimits,
    item_index: usize,
    field: &'static str,
) -> Result<(), CrawlError> {
    output.push_str(fragment);
    let max = field_limit(field, limits);
    if output.encode_utf16().count() > max {
        return Err(CrawlError::FieldTooLong {
            item_index,
            field,
            max,
        });
    }
    Ok(())
}

fn append_general_ref(
    output: &mut String,
    reference: &BytesRef<'_>,
    limits: &CrawlLimits,
    item_index: usize,
    field: &'static str,
) -> Result<(), CrawlError> {
    let character = if reference.is_char_ref() {
        reference
            .resolve_char_ref()
            .map_err(|error| CrawlError::MalformedXml(error.to_string()))?
            .ok_or_else(|| CrawlError::MalformedXml("invalid character reference".to_owned()))?
    } else {
        match reference.as_ref() {
            "amp" => '&',
            "apos" => '\'',
            "gt" => '>',
            "lt" => '<',
            "quot" => '"',
            _ => {
                return Err(CrawlError::MalformedXml(format!(
                    "unsupported entity reference &{};",
                    reference.as_ref()
                )));
            }
        }
    };
    if !is_xml_character(character) {
        return Err(CrawlError::MalformedXml(
            "character reference is not a valid XML character".to_owned(),
        ));
    }
    let mut fragment = String::new();
    fragment.push(character);
    append_text(output, &fragment, limits, item_index, field)
}

fn is_xml_character(character: char) -> bool {
    matches!(character, '\u{9}' | '\u{A}' | '\u{D}')
        || ('\u{20}'..='\u{D7FF}').contains(&character)
        || ('\u{E000}'..='\u{FFFD}').contains(&character)
        || ('\u{10000}'..='\u{10FFFF}').contains(&character)
}

fn normalize_item(
    source_id: &str,
    fields: ItemFields,
    format: FeedFormat,
    item_index: usize,
    limits: &CrawlLimits,
) -> Result<CrawledArticle, CrawlError> {
    let id = required_text(fields.id, item_index, "id", limits)?;
    let title = required_text(fields.title, item_index, "title", limits)?;
    let raw_url = required_text(fields.url, item_index, "url", limits)?;
    let url = canonical_url(&raw_url).ok_or(CrawlError::InvalidUrl { item_index })?;
    let item = NewsItem {
        id: serde_json::Value::String(id),
        title,
        url: url.clone(),
        mobile_url: None,
        pub_date: crate::date_value(fields.date),
        extra: None,
    };
    let _ = format;
    Ok(CrawledArticle {
        source_id: source_id.to_owned(),
        item,
        canonical_key: url,
        summary: fields.summary.filter(|value| !value.is_empty()),
    })
}

fn required_text(
    value: Option<String>,
    item_index: usize,
    field: &'static str,
    limits: &CrawlLimits,
) -> Result<String, CrawlError> {
    let value = value.unwrap_or_default().trim().to_owned();
    if value.is_empty() {
        return Err(CrawlError::MissingField { item_index, field });
    }
    let max = field_limit(field, limits);
    if value.encode_utf16().count() > max {
        return Err(CrawlError::FieldTooLong {
            item_index,
            field,
            max,
        });
    }
    Ok(value)
}

fn field_limit(field: &str, limits: &CrawlLimits) -> usize {
    let contract_limit = match field {
        "id" => 160,
        "title" => 500,
        "date" => 128,
        "url" => 4_096,
        _ => usize::MAX,
    };
    limits.max_text_utf16.min(contract_limit)
}

fn attribute_value(start: &BytesStart<'_>, name: &str) -> Result<Option<String>, CrawlError> {
    for attribute in start.attributes().with_checks(true) {
        let attribute = attribute.map_err(|error| CrawlError::MalformedXml(error.to_string()))?;
        if local_name(attribute.key.local_name().into_inner()) == name {
            let value = attribute
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map_err(|error| CrawlError::MalformedXml(error.to_string()))?;
            return Ok(Some(value.into_owned()));
        }
    }
    Ok(None)
}

fn canonical_url(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let (scheme, remainder) = trimmed.split_once("://")?;
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https")
        || trimmed
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
        || trimmed.contains('\\')
        || trimmed.encode_utf16().count() > 4_096
    {
        return None;
    }
    let without_fragment = trimmed.split('#').next().unwrap_or(trimmed);
    let authority = without_fragment
        .split_once("://")?
        .1
        .split(['/', '?'])
        .next()?;
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    if authority.starts_with('[') {
        let close = authority.find(']')?;
        let suffix = &authority[close + 1..];
        if !suffix.is_empty() {
            let port = suffix.strip_prefix(':')?;
            if port.is_empty() || port.parse::<u16>().is_err() {
                return None;
            }
        }
    } else {
        if authority.matches(':').count() > 1 {
            return None;
        }
        if let Some((host, port)) = authority.rsplit_once(':')
            && (host.is_empty() || port.is_empty() || port.parse::<u16>().is_err())
        {
            return None;
        }
    }
    if remainder.is_empty() {
        return None;
    }
    Some(without_fragment.to_owned())
}

fn validate_source_id(source_id: &str) -> Result<(), CrawlError> {
    let trimmed = source_id.trim();
    if trimmed.is_empty()
        || trimmed.encode_utf16().count() > 160
        || trimmed
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
    {
        return Err(CrawlError::InvalidSourceId);
    }
    Ok(())
}

fn check_depth(depth: usize, max: usize) -> Result<(), CrawlError> {
    if depth > max {
        return Err(CrawlError::DepthLimitExceeded { max });
    }
    Ok(())
}

fn local_name(value: &str) -> String {
    value
        .rsplit(':')
        .next()
        .unwrap_or(value)
        .to_ascii_lowercase()
}
