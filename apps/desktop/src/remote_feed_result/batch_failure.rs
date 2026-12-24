use std::collections::BTreeMap;
use std::fmt;

use super::diagnostics::{DIAGNOSTICS_PER_PAGE, DiagnosticPage};

/// A failed request has no validated source response. These IDs come from
/// the request and must never be reported as omissions from the service.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BatchFailure {
    pub(crate) message: String,
    pub(crate) requested: BTreeMap<String, Vec<String>>,
    pub(crate) not_requested: usize,
    pub(crate) diagnostic_page: usize,
}

impl BatchFailure {
    pub(crate) fn summary(&self) -> String {
        format!(
            "{} · {} source(s) not verified · {} source(s) not requested · See Source diagnostics",
            self.message,
            self.requested.len(),
            self.not_requested
        )
    }

    pub(crate) fn diagnostics(&self) -> DiagnosticPage {
        let count = self.requested.len().div_ceil(DIAGNOSTICS_PER_PAGE).max(1);
        let index = self.diagnostic_page.min(count - 1);
        let entries = self
            .requested
            .iter()
            .skip(index * DIAGNOSTICS_PER_PAGE)
            .take(DIAGNOSTICS_PER_PAGE)
            .map(|(id, aliases)| {
                let aliases = if aliases.is_empty() {
                    String::new()
                } else {
                    format!(" · selected as {}", aliases.join(", "))
                };
                format!("{id} · Requested, not verified{aliases}")
            })
            .collect();
        DiagnosticPage {
            index,
            count,
            entries,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum FeedLoadError {
    Request(String),
    Batch(BatchFailure),
}

impl From<String> for FeedLoadError {
    fn from(message: String) -> Self {
        Self::Request(message)
    }
}

impl fmt::Display for FeedLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Request(message) => f.write_str(message),
            Self::Batch(failure) => {
                let first = failure
                    .diagnostics()
                    .entries
                    .into_iter()
                    .next()
                    .unwrap_or_default();
                write!(f, "{} · {first}", failure.summary())
            }
        }
    }
}
