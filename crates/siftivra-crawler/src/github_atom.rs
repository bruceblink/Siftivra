//! Atom parsing for GitHub release and commit feeds.

use std::collections::BTreeSet;

use quick_xml::Reader;
use quick_xml::encoding::DecodingReader;
use quick_xml::events::{BytesRef, BytesStart, Event};
use serde_json::{Value, json};
use siftivra_contract::NewsItem;

use super::{
    append_article, check_depth, check_input_size, first_line, github_url, local_name, make_batch,
    text_limit, validate_source_id,
};
use crate::{CrawlBatch, CrawlError, CrawlLimits, CrawledArticle, GitHubFeedKind};

pub(super) fn parse_atom(
    source_id: &str,
    input: &[u8],
    limits: CrawlLimits,
    kind: GitHubFeedKind,
) -> Result<CrawlBatch, CrawlError> {
    validate_source_id(source_id)?;
    check_input_size(input, limits)?;
    let mut reader = Reader::from_reader(DecodingReader::new(input));
    reader.config_mut().trim_text(false);
    reader.config_mut().check_end_names = true;
    let mut buffer = Vec::new();
    let mut depth = 0;
    let mut root_seen = false;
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
                    if local != "feed" {
                        return Err(CrawlError::UnsupportedFormat);
                    }
                    root_seen = true;
                } else if depth == 2 && local == "entry" {
                    if item_index >= limits.max_items {
                        return Err(CrawlError::ItemLimitExceeded {
                            max: limits.max_items,
                        });
                    }
                    let owned = start.to_owned();
                    let fields = read_atom_entry(&mut reader, &owned, &limits, item_index)?;
                    let article = normalize_atom(source_id, fields, item_index, &limits, kind)?;
                    append_article(article, item_index, &mut seen, &mut items, &mut diagnostics);
                    item_index += 1;
                    depth -= 1;
                }
            }
            Event::Empty(empty) => {
                check_depth(depth.saturating_add(1), limits.max_depth)?;
                let local = local_name(empty.local_name().into_inner());
                if depth == 0 {
                    if local != "feed" {
                        return Err(CrawlError::UnsupportedFormat);
                    }
                    root_seen = true;
                } else if depth == 1 && local == "entry" {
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
    if !root_seen {
        return Err(CrawlError::UnsupportedFormat);
    }
    Ok(make_batch(source_id, kind, items, diagnostics))
}

#[derive(Default)]
struct AtomFields {
    id: Option<String>,
    title: Option<String>,
    url: Option<String>,
    date: Option<String>,
    author: Option<String>,
}

fn read_atom_entry(
    reader: &mut Reader<DecodingReader<&[u8]>>,
    entry_start: &BytesStart<'_>,
    limits: &CrawlLimits,
    item_index: usize,
) -> Result<AtomFields, CrawlError> {
    let target = local_name(entry_start.local_name().into_inner());
    let mut fields = AtomFields::default();
    let mut buffer = Vec::new();
    loop {
        let event = reader
            .read_event_into(&mut buffer)
            .map_err(|error| CrawlError::MalformedXml(error.to_string()))?;
        match event {
            Event::Start(start) => {
                let local = local_name(start.local_name().into_inner());
                let owned = start.to_owned();
                match local.as_str() {
                    "id" => fields.id = Some(read_text(reader, &owned, limits, item_index, "id")?),
                    "title" => {
                        fields.title = Some(read_text(reader, &owned, limits, item_index, "title")?)
                    }
                    "published" | "updated" => {
                        let value = read_text(reader, &owned, limits, item_index, "date")?;
                        if fields.date.is_none() || local == "published" {
                            fields.date = Some(value);
                        }
                    }
                    "author" => {
                        fields.author = read_atom_author(reader, &owned, limits, item_index)?
                    }
                    "link" => {
                        if is_alternate_link(&owned)?
                            && let Some(href) = attribute_value(&owned, "href")?
                        {
                            fields.url = Some(href);
                        }
                        skip_element(reader, &owned, limits)?;
                    }
                    _ => skip_element(reader, &owned, limits)?,
                }
            }
            Event::Empty(empty) => {
                if local_name(empty.local_name().into_inner()) == "link"
                    && is_alternate_link(&empty)?
                    && let Some(href) = attribute_value(&empty, "href")?
                {
                    fields.url = Some(href);
                }
            }
            Event::End(end) => {
                if local_name(end.name().local_name().into_inner()) == target {
                    break;
                }
                return Err(CrawlError::MalformedXml(
                    "mismatched Atom entry end tag".to_owned(),
                ));
            }
            Event::Eof => {
                return Err(CrawlError::MalformedXml(
                    "unexpected end of Atom entry".to_owned(),
                ));
            }
            Event::Text(_)
            | Event::CData(_)
            | Event::Comment(_)
            | Event::Decl(_)
            | Event::PI(_) => {}
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(CrawlError::MalformedXml(
                    "unsupported Atom entity or document type".to_owned(),
                ));
            }
        }
        buffer.clear();
    }
    Ok(fields)
}

fn read_atom_author(
    reader: &mut Reader<DecodingReader<&[u8]>>,
    author_start: &BytesStart<'_>,
    limits: &CrawlLimits,
    item_index: usize,
) -> Result<Option<String>, CrawlError> {
    let target = local_name(author_start.local_name().into_inner());
    let mut name = None;
    let mut buffer = Vec::new();
    loop {
        let event = reader
            .read_event_into(&mut buffer)
            .map_err(|error| CrawlError::MalformedXml(error.to_string()))?;
        match event {
            Event::Start(start) => {
                let local = local_name(start.local_name().into_inner());
                let owned = start.to_owned();
                if local == "name" {
                    name = Some(read_text(reader, &owned, limits, item_index, "author")?);
                } else {
                    skip_element(reader, &owned, limits)?;
                }
            }
            Event::End(end) => {
                if local_name(end.name().local_name().into_inner()) == target {
                    return Ok(name);
                }
                return Err(CrawlError::MalformedXml(
                    "mismatched Atom author end tag".to_owned(),
                ));
            }
            Event::Eof => {
                return Err(CrawlError::MalformedXml(
                    "unexpected end of Atom author".to_owned(),
                ));
            }
            Event::Empty(_)
            | Event::Text(_)
            | Event::CData(_)
            | Event::Comment(_)
            | Event::Decl(_)
            | Event::PI(_) => {}
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(CrawlError::MalformedXml(
                    "unsupported Atom entity or document type".to_owned(),
                ));
            }
        }
        buffer.clear();
    }
}

fn normalize_atom(
    source_id: &str,
    fields: AtomFields,
    item_index: usize,
    limits: &CrawlLimits,
    kind: GitHubFeedKind,
) -> Result<CrawledArticle, CrawlError> {
    let id = required_text(fields.id, item_index, "id", limits, 160)?;
    let title = required_text(fields.title, item_index, "title", limits, 500)?;
    let raw_url = required_text(fields.url, item_index, "url", limits, 4_096)?;
    let url = github_url(&raw_url).ok_or(CrawlError::InvalidUrl { item_index })?;
    let date_field = if kind.is_release() {
        "published_at"
    } else {
        "committed_at"
    };
    let date = required_text(fields.date, item_index, date_field, limits, 128)?;
    let author = optional_atom_author(fields.author, item_index, limits)?;
    let extra = kind
        .is_release()
        .then(|| json!({"draft": false, "prerelease": false}));
    Ok(CrawledArticle {
        source_id: source_id.to_owned(),
        item: NewsItem {
            id: Value::String(id),
            title: first_line(&title).trim().to_owned(),
            url: url.clone(),
            mobile_url: None,
            pub_date: Some(Value::String(date)),
            extra,
        },
        canonical_key: url,
        summary: None,
        author,
        descendants: None,
    })
}

fn optional_atom_author(
    value: Option<String>,
    item_index: usize,
    limits: &CrawlLimits,
) -> Result<Option<String>, CrawlError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = value.trim().to_owned();
    if value.is_empty() {
        return Ok(None);
    }
    let max = text_limit(limits, 500);
    if value.encode_utf16().count() > max {
        return Err(CrawlError::FieldTooLong {
            item_index,
            field: "author",
            max,
        });
    }
    Ok(Some(value))
}

fn required_text(
    value: Option<String>,
    item_index: usize,
    field: &'static str,
    limits: &CrawlLimits,
    contract_max: usize,
) -> Result<String, CrawlError> {
    let value = value.unwrap_or_default().trim().to_owned();
    if value.is_empty() {
        return Err(CrawlError::MissingField { item_index, field });
    }
    let max = text_limit(limits, contract_max);
    if value.encode_utf16().count() > max {
        return Err(CrawlError::FieldTooLong {
            item_index,
            field,
            max,
        });
    }
    Ok(value)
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
                append_text(&mut output, text.as_ref(), limits, item_index, field)?;
            }
            Event::CData(text) => {
                append_text(&mut output, text.as_ref(), limits, item_index, field)?;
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
                            "mismatched Atom field end tag".to_owned(),
                        ));
                    }
                    break;
                }
            }
            Event::Eof => {
                return Err(CrawlError::MalformedXml(
                    "unexpected end of Atom field".to_owned(),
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
                            "mismatched skipped Atom element".to_owned(),
                        ));
                    }
                    break;
                }
            }
            Event::Eof => {
                return Err(CrawlError::MalformedXml(
                    "unexpected end of skipped Atom element".to_owned(),
                ));
            }
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(CrawlError::MalformedXml(
                    "unsupported Atom entity or document type".to_owned(),
                ));
            }
            Event::Text(_)
            | Event::CData(_)
            | Event::Empty(_)
            | Event::Comment(_)
            | Event::Decl(_)
            | Event::PI(_) => {}
        }
        buffer.clear();
    }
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
    let max = text_limit(limits, 500);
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
    let mut fragment = String::new();
    fragment.push(character);
    append_text(output, &fragment, limits, item_index, field)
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

fn is_alternate_link(start: &BytesStart<'_>) -> Result<bool, CrawlError> {
    Ok(attribute_value(start, "rel")?
        .is_none_or(|rel| rel.trim().is_empty() || rel.eq_ignore_ascii_case("alternate")))
}
