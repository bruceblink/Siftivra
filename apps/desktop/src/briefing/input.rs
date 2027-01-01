//! Strict local JSON v1 decoder. File IO is performed by the worker (or at
//! explicit startup), never by the view. Errors intentionally omit input text.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde_json::{Map, Value};
use siftivra_core::briefing::{
    Coverage, CoverageState, Event, EvidenceRole, Lane, Link, Series, SeriesPoint, Snapshot,
    SourceContentKind, SourceText, Update, UpdateKind,
};
use siftivra_core::evidence::{Citation, Claim, Measure, Origin, Record};
use siftivra_core::vnext::CanonicalArticleUrl;

use super::LoadedBriefing;

const MAX_BYTES: u64 = 4 * 1024 * 1024;
type Result<T> = std::result::Result<T, &'static str>;

pub(crate) fn load_file(path: &Path) -> Result<LoadedBriefing> {
    let metadata = std::fs::symlink_metadata(path).map_err(|_| "Cannot access the local file")?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > MAX_BYTES {
        return Err("Expected a regular JSON file of at most 4 MiB");
    }
    let file = File::open(path).map_err(|_| "Cannot open the local file")?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read the local file")?;
    let content = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes);
    if content.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'<') {
        return super::local_feed::decode(content, path);
    }
    decode(content)
}

pub(crate) fn decode(bytes: &[u8]) -> Result<LoadedBriefing> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Briefing input exceeds 4 MiB");
    }
    let value = serde_json::from_slice(bytes).map_err(|_| "Invalid JSON")?;
    let mut root = Object::new(value)?;
    if root.number("schema_version")? != 1 {
        return Err("Unsupported briefing schema version");
    }
    let dataset = root.string("dataset")?;
    if dataset.is_empty()
        || dataset.starts_with("rss.")
        || dataset.len() > 128
        || !dataset
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return Err("Invalid dataset identifier");
    }
    let as_of_ms = root.number("as_of_ms")?;
    let events = root.list("events", 1024, event)?;
    let records = root.list("records", 4096, record)?;
    let sources = root.list("sources", 8192, source)?;
    let coverage = root.list("coverage", 4096, coverage)?;
    root.finish()?;
    let snapshot = Snapshot::new(events, records, sources, coverage)
        .map_err(|_| "Briefing data failed validation")?;
    Ok(LoadedBriefing {
        dataset,
        snapshot,
        example: false,
        as_of_ms,
    })
}

struct Object(Map<String, Value>);

impl Object {
    fn new(value: Value) -> Result<Self> {
        let Value::Object(fields) = value else {
            return Err("Expected an object");
        };
        Ok(Self(fields))
    }

    fn take(&mut self, key: &str) -> Result<Value> {
        self.0.remove(key).ok_or("Missing required field")
    }

    fn string(&mut self, key: &str) -> Result<String> {
        match self.take(key)? {
            Value::String(s) if s.len() <= 16 * 1024 && !s.chars().any(char::is_control) => Ok(s),
            _ => Err("Invalid text field"),
        }
    }

    fn number(&mut self, key: &str) -> Result<u64> {
        self.take(key)?.as_u64().ok_or("Invalid numeric field")
    }

    fn small(&mut self, key: &str) -> Result<u32> {
        self.number(key)?
            .try_into()
            .map_err(|_| "Numeric field is too large")
    }

    fn optional_number(&mut self, key: &str) -> Result<Option<u64>> {
        match self.take(key)? {
            Value::Null => Ok(None),
            v => v.as_u64().map(Some).ok_or("Invalid optional number"),
        }
    }

    fn optional<T>(
        &mut self,
        key: &str,
        parse: impl FnOnce(Value) -> Result<T>,
    ) -> Result<Option<T>> {
        match self.take(key)? {
            Value::Null => Ok(None),
            v => parse(v).map(Some),
        }
    }

    fn list<T>(
        &mut self,
        key: &str,
        limit: usize,
        parse: impl Fn(Value) -> Result<T>,
    ) -> Result<Vec<T>> {
        let Value::Array(values) = self.take(key)? else {
            return Err("Expected an array");
        };
        if values.len() > limit {
            return Err("Briefing array exceeds its limit");
        }
        values.into_iter().map(parse).collect()
    }

    fn finish(self) -> Result<()> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err("Unknown field in briefing data")
        }
    }
}

fn citation(value: Value) -> Result<Citation> {
    let mut obj = Object::new(value)?;
    let url = CanonicalArticleUrl::parse(&obj.string("url")?).map_err(|_| "Invalid source URL")?;
    let version = obj.small("version")?;
    let passage = obj.small("passage")?;
    obj.finish()?;
    Ok(Citation {
        url,
        version,
        passage,
    })
}

fn claim(value: Value) -> Result<Claim> {
    let mut obj = Object::new(value)?;
    let subject = obj.small("subject")?;
    let region = obj.small("region")?;
    let occurrence = obj.small("occurrence")?;
    let period = obj.small("period")?;
    let measure = match obj.string("measure")?.as_str() {
        "planned_cuts" => Measure::PlannedCuts,
        "executed_cuts" => Measure::ExecutedCuts,
        "water_coverage_bps" => Measure::WaterCoverageBps,
        _ => return Err("Unknown measure"),
    };
    obj.finish()?;
    Ok(Claim {
        subject,
        region,
        occurrence,
        period,
        measure,
    })
}

fn origin(value: Value) -> Result<Origin> {
    let mut obj = Object::new(value)?;
    let result = match obj.string("kind")?.as_str() {
        "primary" => Origin::Primary {
            series: obj.small("series")?,
            revision: obj.small("revision")?,
        },
        "copy" => Origin::Copy(citation(obj.take("citation")?)?),
        "unknown" => Origin::Unknown,
        _ => return Err("Unknown evidence origin"),
    };
    obj.finish()?;
    Ok(result)
}

fn record(value: Value) -> Result<Record> {
    let mut obj = Object::new(value)?;
    let claim = claim(obj.take("claim")?)?;
    let citation = citation(obj.take("citation")?)?;
    let observed_ms = obj.number("observed_ms")?;
    let published_ms = obj.number("published_ms")?;
    let origin = origin(obj.take("origin")?)?;
    let value = obj
        .optional_number("value")?
        .map(u32::try_from)
        .transpose()
        .map_err(|_| "Numeric field is too large")?;
    obj.finish()?;
    Ok(Record {
        claim,
        citation,
        observed_ms,
        published_ms,
        origin,
        value,
    })
}

fn source(value: Value) -> Result<SourceText> {
    let mut obj = Object::new(value)?;
    let citation = citation(obj.take("citation")?)?;
    let source = obj.string("source")?;
    let excerpt = obj.string("excerpt")?;
    let content_kind = match obj.0.remove("content_kind") {
        None => SourceContentKind::Summary,
        Some(Value::String(kind)) => match kind.as_str() {
            "authorized_excerpt" => SourceContentKind::AuthorizedExcerpt,
            "summary" => SourceContentKind::Summary,
            "restricted" => SourceContentKind::Restricted,
            _ => return Err("Unknown source content kind"),
        },
        Some(_) => return Err("Invalid source content kind"),
    };
    let visible_ms = obj.number("visible_ms")?;
    obj.finish()?;
    Ok(SourceText {
        citation,
        source,
        excerpt,
        content_kind,
        visible_ms,
    })
}

fn link(value: Value) -> Result<Link> {
    let mut obj = Object::new(value)?;
    let citation = citation(obj.take("citation")?)?;
    let role = match obj.string("role")?.as_str() {
        "supports" => EvidenceRole::Supports,
        "contradicts" => EvidenceRole::Contradicts,
        "context" => EvidenceRole::Context,
        _ => return Err("Unknown evidence role"),
    };
    obj.finish()?;
    Ok(Link { citation, role })
}

fn update(value: Value) -> Result<Update> {
    let mut obj = Object::new(value)?;
    let node = obj.number("node")?;
    let version = obj.small("version")?;
    let occurred_ms = obj.number("occurred_ms")?;
    let visible_ms = obj.number("visible_ms")?;
    let kind = match obj.string("kind")?.as_str() {
        "announced" => UpdateKind::Announced,
        "planned" => UpdateKind::Planned,
        "effective" => UpdateKind::Effective,
        "correction" => UpdateKind::Correction,
        "withdrawal" => UpdateKind::Withdrawal,
        "context" => UpdateKind::Context,
        _ => return Err("Unknown update kind"),
    };
    let text = obj.string("text")?;
    let limitation = obj.string("limitation")?;
    let links = obj.list("links", 8192, link)?;
    let claim = obj.optional("claim", claim)?;
    obj.finish()?;
    Ok(Update {
        node,
        version,
        occurred_ms,
        visible_ms,
        kind,
        text,
        limitation,
        links,
        claim,
    })
}

fn event(value: Value) -> Result<Event> {
    let mut obj = Object::new(value)?;
    let id = obj.number("id")?;
    let title = obj.string("title")?;
    let region = obj.string("region")?;
    let topic = obj.string("topic")?;
    let importance = u8::try_from(obj.number("importance")?).map_err(|_| "Invalid importance")?;
    let lane = match obj.string("lane")?.as_str() {
        "change" => Lane::Change,
        "trend" => Lane::Trend,
        _ => return Err("Unknown briefing lane"),
    };
    let updates = obj.list("updates", 4096, update)?;
    let series = obj.list("series", 4096, series)?;
    obj.finish()?;
    Ok(Event {
        id,
        title,
        region,
        topic,
        importance,
        lane,
        updates,
        series,
    })
}

fn series(value: Value) -> Result<Series> {
    let mut obj = Object::new(value)?;
    let id = obj.number("id")?;
    let label = obj.string("label")?;
    let unit = obj.string("unit")?;
    let definition = obj.string("definition")?;
    let region = obj.string("region")?;
    let points = obj.list("points", 4096, point)?;
    obj.finish()?;
    Ok(Series {
        id,
        label,
        unit,
        definition,
        region,
        points,
    })
}

fn point(value: Value) -> Result<SeriesPoint> {
    let mut obj = Object::new(value)?;
    let at_ms = obj.number("at_ms")?;
    let visible_ms = obj.number("visible_ms")?;
    let revision = obj.small("revision")?;
    let numerator = obj.optional_number("numerator")?;
    let denominator = obj.optional_number("denominator")?;
    let citation = citation(obj.take("citation")?)?;
    obj.finish()?;
    Ok(SeriesPoint {
        at_ms,
        visible_ms,
        revision,
        numerator,
        denominator,
        citation,
    })
}

fn coverage(value: Value) -> Result<Coverage> {
    let mut obj = Object::new(value)?;
    let observed_ms = obj.number("observed_ms")?;
    let state = match obj.string("state")?.as_str() {
        "fresh" => CoverageState::Fresh,
        "partial" => CoverageState::Partial,
        "stale" => CoverageState::Stale,
        "offline" => CoverageState::Offline,
        "unavailable" => CoverageState::Unavailable,
        "empty" => CoverageState::Empty,
        "permission" => CoverageState::Permission,
        _ => return Err("Unknown coverage state"),
    };
    let scope = obj.string("scope")?;
    let sources_total = obj.small("sources_total")?;
    let sources_succeeded = obj.small("sources_succeeded")?;
    let sources_failed = obj.small("sources_failed")?;
    let sources_denied = obj.small("sources_denied")?;
    let last_success_ms = obj.optional_number("last_success_ms")?;
    let period_start_ms = obj.optional_number("period_start_ms")?;
    let period_end_ms = obj.optional_number("period_end_ms")?;
    obj.finish()?;
    Ok(Coverage {
        observed_ms,
        state,
        scope,
        sources_total,
        sources_succeeded,
        sources_failed,
        sources_denied,
        last_success_ms,
        period_start_ms,
        period_end_ms,
    })
}

#[cfg(test)]
mod evidence_tests;
