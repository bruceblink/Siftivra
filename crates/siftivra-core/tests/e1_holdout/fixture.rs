//! Strict TSV reader. Retrieval receives Report values only; gold is joined by ID for scoring.
use siftivra_core::local_filter::Report;
use siftivra_core::vnext::CanonicalArticleUrl;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use time::{Date, Month};

pub struct Entry {
    pub id: String,
    pub language: String,
    /// Julian civil day. The replay clock starts at midnight UTC on this day.
    pub seen: i32,
    pub report: Report,
}

pub struct Label {
    pub event: Option<String>,
    pub update: Option<String>,
    pub correction: bool,
}

pub struct Data {
    pub reports: Vec<Entry>,
    pub labels: BTreeMap<String, Label>,
}

/// Combine independently loaded sources into one story without losing identities
/// or allowing a shared update to acquire contradictory gold labels.
pub fn combine(parts: Vec<Data>) -> Result<Data, String> {
    let mut reports = Vec::new();
    let mut labels = BTreeMap::new();
    for part in parts {
        reports.extend(part.reports);
        for (id, label) in part.labels {
            if labels.insert(id.clone(), label).is_some() {
                return Err(format!("combined story: duplicate gold identity {id}"));
            }
        }
    }
    let data = Data { reports, labels };
    validate(&data).map_err(|e| format!("combined story: {e}"))?;
    Ok(data)
}

/// Validate identity, visibility and shared gold consistently for both a single
/// source file and a combined story. No gold is passed to retrieval.
fn validate(data: &Data) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    let mut identities = BTreeSet::new();
    let mut versions = BTreeMap::<(u32, String), Vec<(u32, i32)>>::new();
    for (n, entry) in data.reports.iter().enumerate() {
        let r = &entry.report;
        if !ids.insert(entry.id.clone())
            || !identities.insert((r.source, r.url.as_str().to_owned(), r.version))
        {
            return Err(format!("reports row {}: duplicate identity", n + 2));
        }
        versions
            .entry((r.source, r.url.as_str().into()))
            .or_default()
            .push((r.version, entry.seen));
    }
    if !ids.iter().eq(data.labels.keys()) {
        return Err("report and gold identities differ".into());
    }
    for values in versions.values_mut() {
        values.sort();
        if values.windows(2).any(|w| w[0].1 > w[1].1) {
            return Err("version visibility is out of order".into());
        }
    }
    let mut updates = BTreeMap::new();
    for label in data.labels.values() {
        if let Some(update) = &label.update {
            let scope = (&label.event, label.correction);
            if updates
                .insert(update, scope)
                .is_some_and(|old| old != scope)
            {
                return Err("shared update has inconsistent event or correction".into());
            }
        }
    }
    Ok(())
}

fn rows(path: &Path, header: &str) -> Result<Vec<String>, String> {
    let contents = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut lines = contents.lines();
    if lines.next() != Some(header) {
        return Err(format!("{}: invalid header", path.display()));
    }
    let rows: Vec<_> = lines.map(str::to_owned).collect();
    if rows.is_empty()
        || rows
            .iter()
            .any(|line| line.is_empty() || line.contains('\r'))
    {
        return Err(format!("{}: empty or invalid row", path.display()));
    }
    Ok(rows)
}

fn day(text: &str) -> Result<i32, String> {
    let bytes = text.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes
            .iter()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
    {
        return Err("invalid YYYY-MM-DD".into());
    }
    let year = text[..4].parse::<i32>().map_err(|_| "invalid year")?;
    let month = text[5..7].parse::<u8>().map_err(|_| "invalid month")?;
    let date = text[8..].parse::<u8>().map_err(|_| "invalid day")?;
    let month = Month::try_from(month).map_err(|_| "invalid month")?;
    if year == 0 {
        return Err("invalid year".into());
    }
    Date::from_calendar_date(year, month, date)
        .map(Date::to_julian_day)
        .map_err(|_| "invalid date".into())
}

pub fn millis(day: i32) -> u64 {
    // Seen dates are validated against the Unix epoch at input.
    (day - 2_440_588) as u64 * 86_400_000
}

fn positive(text: &str) -> Result<u32, String> {
    text.parse::<u32>()
        .ok()
        .filter(|&v| v > 0)
        .ok_or_else(|| "expected positive integer".into())
}

fn boolean(text: &str) -> Result<bool, String> {
    match text {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err("expected true or false".into()),
    }
}

fn label(text: &str) -> Result<Option<String>, String> {
    if text == "-" {
        Ok(None)
    } else if text.is_empty() || text.trim() != text {
        Err("invalid label".into())
    } else {
        Ok(Some(text.into()))
    }
}

fn parse_entry(line: &str) -> Result<Entry, String> {
    let fields: Vec<_> = line.split('\t').collect();
    let [
        id,
        source,
        url,
        version,
        language,
        seen,
        event,
        complete,
        title,
        body,
    ] = fields.as_slice()
    else {
        return Err("expected ten report fields".into());
    };
    if id.is_empty()
        || id.trim() != *id
        || !matches!(*language, "en" | "fr" | "de")
        || title.trim().is_empty()
        || body.trim().is_empty()
    {
        return Err("invalid report identity, language or text".into());
    }
    let seen = day(seen)?;
    if seen < 2_440_588 {
        return Err("seen precedes Unix epoch".into());
    }
    let event_day = if *event == "-" {
        None
    } else {
        let date = day(event)?;
        if date > seen {
            return Err("occurrence follows first visibility".into());
        }
        Some(u32::try_from(date).map_err(|_| "invalid occurrence")?)
    };
    let url = CanonicalArticleUrl::parse(url).map_err(|_| "invalid URL")?;
    Ok(Entry {
        id: (*id).into(),
        language: (*language).into(),
        seen,
        report: Report {
            source: positive(source)?,
            url,
            version: positive(version)?,
            event_day,
            complete: boolean(complete)?,
            title: (*title).into(),
            body: (*body).into(),
        },
    })
}

fn parse_label(line: &str) -> Result<(String, Label), String> {
    let fields: Vec<_> = line.split('\t').collect();
    let [id, event, update, correction] = fields.as_slice() else {
        return Err("expected four gold fields".into());
    };
    let correction = boolean(correction)?;
    let update = label(update)?;
    if id.is_empty() || id.trim() != *id || (correction && update.is_none()) {
        return Err("invalid gold identity or correction".into());
    }
    Ok((
        (*id).into(),
        Label {
            event: label(event)?,
            update,
            correction,
        },
    ))
}

pub fn load(dir: &Path) -> Result<Data, String> {
    let lines = rows(
        &dir.join("reports.tsv"),
        "id\tsource\turl\tversion\tlanguage\tseen\tevent_day\tcomplete\ttitle\tbody",
    )?;
    let mut reports = Vec::new();
    for (n, line) in lines.iter().enumerate() {
        reports.push(
            parse_entry(line)
                .map_err(|e| format!("{}: reports row {}: {e}", dir.display(), n + 2))?,
        );
    }
    let mut labels = BTreeMap::new();
    for (n, line) in rows(&dir.join("gold.tsv"), "id\tevent\tupdate\tcorrection")?
        .iter()
        .enumerate()
    {
        let (id, value) =
            parse_label(line).map_err(|e| format!("{}: gold row {}: {e}", dir.display(), n + 2))?;
        if labels.insert(id, value).is_some() {
            return Err(format!(
                "{}: gold row {}: duplicate identity",
                dir.display(),
                n + 2
            ));
        }
    }
    let data = Data { reports, labels };
    validate(&data).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(id: &str, source: u32, event: &str) -> Data {
        let entry = Entry {
            id: id.into(),
            language: "en".into(),
            seen: 2_440_588,
            report: Report {
                source,
                url: CanonicalArticleUrl::parse(&format!("https://example.test/{id}")).unwrap(),
                version: 1,
                event_day: None,
                complete: false,
                title: "Synthetic".into(),
                body: "Synthetic".into(),
            },
        };
        Data {
            reports: vec![entry],
            labels: BTreeMap::from([(
                id.into(),
                Label {
                    event: Some(event.into()),
                    update: Some("shared".into()),
                    correction: false,
                },
            )]),
        }
    }

    #[test]
    fn combined_parts_reject_duplicate_identity_and_conflicting_gold() {
        assert!(combine(vec![part("a", 1, "event"), part("b", 2, "event")]).is_ok());
        assert!(combine(vec![part("a", 1, "event"), part("a", 2, "event")]).is_err());
        let mut duplicate = part("b", 2, "event");
        duplicate.reports[0].report = part("a", 1, "event").reports.remove(0).report;
        assert!(combine(vec![part("a", 1, "event"), duplicate]).is_err());
        assert!(combine(vec![part("a", 1, "event"), part("b", 2, "other")]).is_err());
    }
}
