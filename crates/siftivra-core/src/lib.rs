//! Framework-independent, deterministic bootstrap state machines.
//! These are semantic building blocks, not a full LatestNews wire decoder.
#![forbid(unsafe_code)]

pub mod archive;
pub mod briefing;
pub mod cache;
pub mod event_clues;
pub mod event_groups;
pub mod evidence;
pub mod feed;
pub mod local_filter;
pub mod reading;
pub mod refresh;
pub mod virtual_feed;
pub mod vnext;
