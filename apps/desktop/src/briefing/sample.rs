//! Fictional, locally authored examples. The dates are fixed for reproducible replay.

use siftivra_core::briefing::{
    Coverage, CoverageState, Event, EvidenceRole, Lane, Link, Series, SeriesPoint, Snapshot,
    SourceContentKind, SourceText, Update, UpdateKind,
};
use siftivra_core::evidence::{Citation, Claim, Estimate, Evidence, Measure, Origin, Record};
use siftivra_core::vnext::CanonicalArticleUrl;

use super::{BriefingDay, LoadedBriefing};

const DAY: u64 = 86_400_000;
const YESTERDAY: u64 = 1_798_675_200_000;
const TODAY: u64 = YESTERDAY + DAY;
const NORTH_WORKFORCE: u64 = 80_000;
const HARBOR_WORKFORCE: u64 = 2_000;
pub(crate) const SAMPLE_EVENT: u64 = 1;

pub(super) fn as_of(day: BriefingDay) -> u64 {
    match day {
        BriefingDay::Yesterday => YESTERDAY + DAY - 1,
        BriefingDay::Today => TODAY + DAY - 1,
    }
}

fn citation(path: &str, version: u32) -> Citation {
    Citation {
        url: CanonicalArticleUrl::parse(&format!("https://briefing.example/{path}"))
            .expect("fixed example URL"),
        version,
        passage: 1,
    }
}

fn source(citation: &Citation, name: &str, excerpt: &str, visible_ms: u64) -> SourceText {
    SourceText {
        citation: citation.clone(),
        source: name.to_owned(),
        excerpt: excerpt.to_owned(),
        content_kind: SourceContentKind::AuthorizedExcerpt,
        visible_ms,
    }
}

fn update(
    key: (u64, u32),
    time: u64,
    kind: UpdateKind,
    text: &str,
    limitation: &str,
    links: Vec<Link>,
    claim: Option<Claim>,
) -> Update {
    let (node, version) = key;
    Update {
        node,
        version,
        occurred_ms: time,
        visible_ms: time,
        kind,
        text: text.to_owned(),
        limitation: limitation.to_owned(),
        links,
        claim,
    }
}

fn link(citation: &Citation, role: EvidenceRole) -> Link {
    Link {
        citation: citation.clone(),
        role,
    }
}

fn plan(subject: u32, occurrence: u32) -> Claim {
    Claim {
        subject,
        region: 1,
        occurrence,
        period: 1,
        measure: Measure::PlannedCuts,
    }
}

fn record(
    claim: Claim,
    citation: &Citation,
    time: u64,
    series: u32,
    revision: u32,
    value: u32,
) -> Record {
    Record {
        claim,
        citation: citation.clone(),
        observed_ms: time,
        published_ms: time,
        origin: Origin::Primary { series, revision },
        value: Some(value),
    }
}

/// Two independent plans, a correction, a separate local event and a slow
/// trend illustrate different kinds of evidence without claiming real news.
pub(super) fn example() -> LoadedBriefing {
    let north_v1 = citation("northline/notice", 1);
    let north_v2 = citation("northline/notice", 2);
    let union = citation("northline/workers-response", 1);
    let harbor = citation("harbor/notice", 1);
    let port = citation("port/reopening", 1);
    let mut sources = vec![
        source(
            &north_v1,
            "Northline Systems · company notice",
            "The company plans to eliminate 1,000 positions. Its current workforce is 80,000. The notice does not report completed departures.",
            YESTERDAY,
        ),
        source(
            &north_v2,
            "Northline Systems · corrected notice",
            "Correction: the proposed reduction covers 800 positions. The earlier figure included 200 vacant posts. The current workforce is 80,000.",
            TODAY,
        ),
        source(
            &union,
            "Northline workers’ council · response",
            "The council disputes the company's count of affected employees, saying it has not verified that all 800 positions are occupied.",
            TODAY,
        ),
        source(
            &harbor,
            "Harbor Devices · company notice",
            "Harbor Devices proposes to remove 400 positions from a workforce of 2,000. Implementation depends on consultation.",
            YESTERDAY,
        ),
        source(
            &port,
            "Eastport Port Authority · notice",
            "The eastern cargo berth reopened on January 1 after an inspection. The western berth remains closed.",
            TODAY,
        ),
    ];
    let north_claim = plan(1, 1);
    let harbor_claim = plan(2, 2);
    let records = vec![
        record(north_claim, &north_v1, YESTERDAY, 1, 1, 1000),
        record(north_claim, &north_v2, TODAY, 1, 2, 800),
        record(harbor_claim, &harbor, YESTERDAY, 2, 1, 400),
    ];
    let comparison = plan_comparison(&records, north_claim, harbor_claim);
    let events = vec![
        north_event(
            &north_v1,
            &north_v2,
            &union,
            &harbor,
            north_claim,
            &comparison,
        ),
        harbor_event(&harbor, harbor_claim),
        port_event(&port),
        trend(&mut sources),
    ];
    let coverage = vec![coverage(YESTERDAY), coverage(TODAY)];
    let snapshot =
        Snapshot::new(events, records, sources, coverage).expect("valid fictional briefing");
    LoadedBriefing {
        dataset: "fictional-example-v1".into(),
        snapshot,
        example: true,
        as_of_ms: as_of(BriefingDay::Today),
    }
}

fn plan_comparison(records: &[Record], north: Claim, harbor: Claim) -> String {
    let evidence = Evidence::new(records.to_vec()).expect("valid fictional plans");
    let total = evidence
        .disjoint_plan_total(&[north, harbor], TODAY)
        .expect("comparable fictional plans");
    let count = |claim| match evidence.view(claim, TODAY).estimate() {
        Estimate::Reported(n) => u64::from(n),
        _ => panic!("fictional plan is not reported"),
    };
    let north_count = count(north);
    let harbor_count = count(harbor);
    format!(
        "Assuming separate workforces and comparable plans, Northline and Harbor now plan {} positions in total. Northline: {} of 80,000 employees ({}%). Harbor: {} of 2,000 employees ({}%).",
        grouped(total),
        grouped(north_count),
        north_count * 100 / NORTH_WORKFORCE,
        grouped(harbor_count),
        harbor_count * 100 / HARBOR_WORKFORCE,
    )
}

fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut result = String::new();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            result.push(',');
        }
        result.push(ch);
    }
    result
}

fn plan_series(id: u64, name: &str, points: Vec<SeriesPoint>) -> Series {
    Series {
        id, label: format!("{name} planned cuts"), unit: "positions".into(),
        definition: "Planned positions relative to the stated current workforce. These figures do not measure completed departures.".into(),
        region: "North Coast".into(), points,
    }
}

fn plan_point(
    citation: &Citation,
    visible_ms: u64,
    revision: u32,
    numerator: u64,
    denominator: u64,
) -> SeriesPoint {
    SeriesPoint {
        at_ms: YESTERDAY,
        visible_ms,
        revision,
        numerator: Some(numerator),
        denominator: Some(denominator),
        citation: citation.clone(),
    }
}

fn north_event(
    north_v1: &Citation,
    north_v2: &Citation,
    union: &Citation,
    harbor: &Citation,
    claim: Claim,
    comparison: &str,
) -> Event {
    Event {
        id: SAMPLE_EVENT,
        title: "Northline’s workforce plan".into(),
        region: "North Coast".into(),
        topic: "Employment".into(),
        importance: 95,
        lane: Lane::Change,
        updates: vec![
            update(
                (11, 1),
                YESTERDAY,
                UpdateKind::Planned,
                "Northline plans to eliminate 1,000 positions.",
                "The announcement describes a plan. Actual departures are unknown.",
                vec![link(north_v1, EvidenceRole::Supports)],
                Some(claim),
            ),
            update(
                (11, 2),
                TODAY,
                UpdateKind::Correction,
                &format!(
                    "Northline corrected its plan to 800 positions, down from 1,000. {comparison}"
                ),
                "The correction excludes 200 vacant posts. Actual departures and timing remain unknown. These plans do not establish an industry-wide employment trend.",
                vec![
                    link(north_v2, EvidenceRole::Supports),
                    link(union, EvidenceRole::Contradicts),
                    link(harbor, EvidenceRole::Context),
                ],
                Some(claim),
            ),
        ],
        series: vec![plan_series(
            11,
            "Northline",
            vec![
                plan_point(north_v1, YESTERDAY, 1, 1000, NORTH_WORKFORCE),
                plan_point(north_v2, TODAY, 2, 800, NORTH_WORKFORCE),
            ],
        )],
    }
}

fn harbor_event(harbor: &Citation, claim: Claim) -> Event {
    Event {
        id: 2,
        title: "Harbor Devices proposes a separate reduction".into(),
        region: "North Coast".into(),
        topic: "Employment".into(),
        importance: 80,
        lane: Lane::Change,
        updates: vec![update(
            (21, 1),
            YESTERDAY,
            UpdateKind::Planned,
            "Harbor Devices proposes 400 job cuts among 2,000 employees.",
            "This is 20% of its workforce. Consultation is pending; completed cuts are unknown.",
            vec![link(harbor, EvidenceRole::Supports)],
            Some(claim),
        )],
        series: vec![plan_series(
            21,
            "Harbor",
            vec![plan_point(harbor, YESTERDAY, 1, 400, HARBOR_WORKFORCE)],
        )],
    }
}

fn port_event(port: &Citation) -> Event {
    Event {
        id: 3,
        title: "Eastport reopens one cargo berth".into(),
        region: "Eastport".into(),
        topic: "Transport".into(),
        importance: 75,
        lane: Lane::Change,
        updates: vec![update(
            (31, 1),
            TODAY,
            UpdateKind::Effective,
            "Eastport reopened its eastern cargo berth after inspection.",
            "The western berth remains closed. Cargo volumes are not yet available.",
            vec![link(port, EvidenceRole::Supports)],
            None,
        )],
        series: vec![],
    }
}

fn coverage(time: u64) -> Coverage {
    Coverage {
        observed_ms: time,
        state: CoverageState::Partial,
        scope: "Fictional North Coast and Eastport sources · English · one source unavailable"
            .into(),
        sources_total: 5,
        sources_succeeded: 4,
        sources_failed: 1,
        sources_denied: 0,
        last_success_ms: Some(time),
        period_start_ms: Some(YESTERDAY),
        period_end_ms: Some(time),
    }
}

fn trend(sources: &mut Vec<SourceText>) -> Event {
    let years = [
        (2015, 1_420_070_400_000, Some(70), Some(100)),
        (2018, 1_514_764_800_000, Some(74), Some(100)),
        (2020, 1_577_836_800_000, None, None),
        (2022, 1_640_995_200_000, Some(80), Some(100)),
        (2025, 1_735_689_600_000, Some(85), Some(100)),
    ];
    let mut points = Vec::new();
    for (year, at_ms, numerator, denominator) in years {
        let citation = citation(&format!("water-survey/{year}"), 1);
        let excerpt = match numerator {
            Some(n) => format!(
                "The {year} survey found {n} of every 100 residents had access to safe drinking water."
            ),
            None => {
                format!("The {year} survey was not completed. No comparable estimate is available.")
            }
        };
        sources.push(source(
            &citation,
            "North Coast Water Survey · statistical bulletin",
            &excerpt,
            at_ms + DAY,
        ));
        points.push(SeriesPoint {
            at_ms,
            visible_ms: TODAY,
            revision: 1,
            numerator,
            denominator,
            citation,
        });
    }
    let district = citation("water-survey/district-2025", 1);
    sources.push(source(
        &district,
        "Inland District Water Survey · statistical bulletin",
        "In 2025, 50 of every 100 Inland District residents had access to safe drinking water.",
        TODAY,
    ));
    Event {
        id: 4,
        title: "Water access improved, with a persistent district gap".into(),
        region: "North Coast".into(),
        topic: "Public health".into(),
        importance: 70,
        lane: Lane::Trend,
        updates: vec![update(
            (41, 1),
            TODAY,
            UpdateKind::Context,
            "Safe water coverage rose from 70% in 2015 to 85% in 2025. Inland District remains at 50%.",
            "The 2020 survey is missing. The endpoints do not establish steady annual improvement; the district is not the whole region.",
            vec![link(&district, EvidenceRole::Context)],
            None,
        )],
        series: vec![Series {
            id: 1,
            label: "Safe drinking water coverage".into(),
            unit: "residents".into(),
            definition: "Residents with safe drinking water / surveyed population; percent".into(),
            region: "North Coast".into(),
            points,
        }],
    }
}
