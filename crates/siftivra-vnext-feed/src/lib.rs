//! VNext explicit-source Feed vertical slice. No production wiring or IO.
//!
//! The application accepts only completion envelopes made by the adapter.
//! The adapter reuses the verified LatestNews DTO/echo validation; the domain
//! reuses the V0 URL V1 identity. Neither persists data or starts a task.
#![forbid(unsafe_code)]

mod application;
mod domain;
pub mod latestnews;

pub use application::*;
pub use domain::*;
