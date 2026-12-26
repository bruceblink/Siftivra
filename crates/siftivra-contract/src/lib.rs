//! Validated wire DTOs for the read-only LatestNews v1 discovery endpoints.
//!
//! Deserialization only creates typed values. Callers must run the explicit
//! validators before using a response to update application state.
#![forbid(unsafe_code)]

pub mod history;
pub mod history_projection;
pub mod history_since;
mod retry_after;
mod source_ids;
mod types;
mod validation;

pub use history::*;
pub use history_projection::*;
pub use history_since::*;
pub use retry_after::parse_retry_after;
pub use source_ids::canonical_batch_source_id;
pub use types::*;

#[cfg(test)]
mod history_required_fields_tests;
#[cfg(test)]
mod history_search_projection_tests;
#[cfg(test)]
mod optional_fields_tests;
#[cfg(test)]
mod required_fields_tests;
#[cfg(test)]
mod source_context_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod url_policy_tests;
#[cfg(test)]
mod utf16_bounds_tests;
