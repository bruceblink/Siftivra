use crate::evidence::{Citation, Claim};

pub const MAX_EVENTS: usize = 1024;
pub const MAX_UPDATES: usize = 4096;
pub const MAX_SOURCES: usize = 8192;
pub const MAX_SERIES_POINTS: usize = 4096;
pub const MAX_CARDS: usize = 50;
pub const MAX_TEXT_BYTES: usize = 16 * 1024;
/// Maximum source text copied across all update evidence views in a snapshot.
pub const MAX_EXPANDED_EVIDENCE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Change,
    Trend,
    /// Unreviewed feed titles, never promoted to verified event changes.
    Report,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateKind {
    Announced,
    Planned,
    Effective,
    Correction,
    Withdrawal,
    Context,
    /// An imported headline, with the publisher's date if supplied.
    /// The update time records local discovery, not event occurrence.
    Headline {
        published_ms: Option<u64>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceRole {
    Supports,
    Contradicts,
    Context,
    Copy,
    Withdrawn,
    Historical,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub citation: Citation,
    /// Input roles must be Supports, Contradicts or Context.
    pub role: EvidenceRole,
}

/// The caller's declared permission and form for locally stored source text.
/// Restricted sources retain citation metadata only and must have an empty excerpt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceContentKind {
    AuthorizedExcerpt,
    Summary,
    Restricted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceText {
    pub citation: Citation,
    pub source: String,
    /// Authorized excerpt or summary, or an empty string for restricted sources.
    pub excerpt: String,
    pub content_kind: SourceContentKind,
    pub visible_ms: u64,
}

/// An event ID and node ID are stable within the caller's profile. A revision
/// is never reused for a different statement. Titles do not identify nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct UpdateKey {
    pub event: u64,
    pub node: u64,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
    pub node: u64,
    pub version: u32,
    pub occurred_ms: u64,
    pub visible_ms: u64,
    pub kind: UpdateKind,
    /// Reviewed, attributed statement; its links must be visible at discovery.
    pub text: String,
    pub limitation: String,
    pub links: Vec<Link>,
    pub claim: Option<Claim>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub id: u64,
    pub title: String,
    pub region: String,
    pub topic: String,
    /// Reviewed impact priority, independent of readership or report count.
    pub importance: u8,
    pub lane: Lane,
    pub updates: Vec<Update>,
    pub series: Vec<Series>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Series {
    pub id: u64,
    pub label: String,
    pub unit: String,
    pub definition: String,
    pub region: String,
    pub points: Vec<SeriesPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeriesPoint {
    /// Exact reporting period anchor; missing periods are never interpolated.
    pub at_ms: u64,
    pub visible_ms: u64,
    pub revision: u32,
    /// None denotes a missing value or withdrawal, never zero.
    pub numerator: Option<u64>,
    pub denominator: Option<u64>,
    pub citation: Citation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverageState {
    Fresh,
    Partial,
    /// The caller reports that the snapshot is out of date. Connectivity is independent.
    Stale,
    Offline,
    Unavailable,
    Empty,
    Permission,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coverage {
    pub observed_ms: u64,
    pub state: CoverageState,
    pub scope: String,
    pub sources_total: u32,
    pub sources_succeeded: u32,
    pub sources_failed: u32,
    pub sources_denied: u32,
    pub last_success_ms: Option<u64>,
    pub period_start_ms: Option<u64>,
    pub period_end_ms: Option<u64>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Conflict,
    TooMany,
    Evidence(crate::evidence::Error),
}
