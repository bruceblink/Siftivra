//! Read reviewed evidence separately from gold. Only measurements enter replay.
use super::fixture::{Data, millis};
use siftivra_core::event_groups::{
    PassageId,
    statistical::revisions::{Evidence, Kind, Measurement, Series},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use time::{Date, Month};

pub struct EvidenceSet {
    pub measurements: Vec<Measurement>,
    pub anchors: BTreeMap<String, PassageId>,
    pub seen: BTreeMap<String, i32>,
}

fn date(text: &str) -> Result<Date, String> {
    let parts: Vec<_> = text.split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return Err("invalid date".into());
    };
    if year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return Err("date must use YYYY-MM-DD".into());
    }
    let year = year.parse().map_err(|_| "invalid year")?;
    let month = Month::try_from(month.parse::<u8>().map_err(|_| "invalid month")?)
        .map_err(|_| "invalid month")?;
    let day = day.parse().map_err(|_| "invalid day")?;
    Date::from_calendar_date(year, month, day).map_err(|_| "invalid date".into())
}

fn lines(path: &Path, header: &str) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut rows = text.lines();
    if rows.next() != Some(header) {
        return Err(format!("{}: invalid header", path.display()));
    }
    let rows: Vec<_> = rows.map(str::to_owned).collect();
    if rows.is_empty() || rows.iter().any(|r| r.is_empty() || r.contains('\r')) {
        return Err(format!("{}: invalid rows", path.display()));
    }
    Ok(rows)
}

pub fn load(path: &Path, data: &Data) -> Result<EvidenceSet, String> {
    let mut anchors = BTreeMap::new();
    let mut seen = BTreeMap::new();
    for row in &data.reports {
        let r = &row.report;
        let start = r.body.len() - r.body.trim_start().len();
        let end = start + r.body.trim().len();
        anchors.insert(
            row.id.clone(),
            PassageId {
                source: r.source,
                url: r.url.clone(),
                version: r.version,
                start,
                end,
            },
        );
        seen.insert(row.id.clone(), row.seen);
    }
    let mut measurements = Vec::new();
    let mut keys = BTreeSet::new();
    for row in lines(
        &path.join("measurements.tsv"),
        "id\tseries\tperiod\tkind\tvalue\tprevious\tevidence_seen\tsection\tevidence",
    )? {
        let fields: Vec<_> = row.split('\t').collect();
        let [
            id,
            series,
            period,
            kind,
            value,
            previous,
            evidence_seen,
            section,
            excerpt,
        ] = fields.as_slice()
        else {
            return Err("invalid measurement fields".into());
        };
        let anchor = anchors.get(*id).ok_or("unknown report anchor")?.clone();
        let report = data
            .reports
            .iter()
            .find(|r| r.id == *id)
            .ok_or("missing report")?;
        if report.language != "en" || section.trim().is_empty() || excerpt.trim().is_empty() {
            return Err("evidence requires an English anchor and a located excerpt".into());
        }
        let series = match *series {
            "lfs-employment" => Series::CanadaEmploymentMonthlyChange,
            "ea-real-gdp-qoq" => Series::EuroAreaRealGdpQuarterlyChange,
            _ => return Err(format!("unknown series {series}")),
        };
        let period = date(period)?;
        if period.day() != 1 || !keys.insert((id.to_string(), series as u8, period)) {
            return Err("duplicate measurement or invalid period".into());
        }
        let value = value.parse().map_err(|_| "invalid value")?;
        let kind = match (*kind, *previous) {
            ("estimate", "-") => Kind::Estimate,
            ("restatement", "-") => Kind::Restatement,
            ("revision", prev) => Kind::Revision {
                previous: prev.parse().map_err(|_| "invalid previous")?,
            },
            _ => return Err("invalid measurement kind or previous".into()),
        };
        let day = date(evidence_seen)?.to_julian_day();
        if day != report.seen {
            return Err("evidence date differs from simulated publication visibility".into());
        }
        measurements.push(Measurement {
            anchor,
            series,
            period,
            value,
            kind,
            evidence: Evidence {
                section: section.to_string(),
                excerpt: excerpt.to_string(),
                first_seen_ms: millis(day),
            },
        });
    }
    Ok(EvidenceSet {
        measurements,
        anchors,
        seen,
    })
}

/// Gold is read separately after the replay inputs have been constructed.
pub fn gold(path: &Path, evidence: &EvidenceSet) -> Result<BTreeSet<(String, String)>, String> {
    let mut edges = BTreeSet::new();
    for row in lines(&path.join("gold_edges.tsv"), "from\tto")? {
        let fields: Vec<_> = row.split('\t').collect();
        let [from, to] = fields.as_slice() else {
            return Err("invalid gold edge".into());
        };
        if !evidence.seen.contains_key(*from)
            || !evidence.seen.contains_key(*to)
            || evidence.seen[*from] <= evidence.seen[*to]
            || !edges.insert((from.to_string(), to.to_string()))
        {
            return Err("unknown, unordered or duplicate gold edge".into());
        }
    }
    Ok(edges)
}
