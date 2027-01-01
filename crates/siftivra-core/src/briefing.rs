//! Local briefing replay over one authorized, reviewed snapshot.
//!
//! Event membership, text, importance and citation roles are supplied by the
//! caller after review. This module never infers them from headlines, clicks,
//! lexical similarity or source popularity. All views use an explicit cutoff.

mod filter;
mod focus;
mod model;
mod reader;
mod snapshot;
mod view;

pub use filter::{BriefingFilter, FilterOptions};
pub use focus::{MAX_TOPIC_RULES, RulePreview, TopicRule};
pub use model::*;
pub use reader::{FollowState, Reader, ReaderState};
pub use snapshot::Snapshot;
pub use view::*;
