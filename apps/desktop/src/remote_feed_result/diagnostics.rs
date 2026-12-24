use std::collections::BTreeSet;

use super::{RemoteDegradedState, RemoteErrorDetail};

pub(crate) const DIAGNOSTICS_PER_PAGE: usize = 20;

pub(crate) struct DiagnosticPage {
    pub(crate) index: usize,
    pub(crate) count: usize,
    pub(crate) entries: Vec<String>,
}

enum Diagnostic<'a> {
    Error(&'a RemoteErrorDetail, bool),
    Omitted(&'a str),
}

impl RemoteDegradedState {
    /// Keep the Feed notice small. Full service messages are available in
    /// the paginated diagnostics panel.
    pub(crate) fn notice_label(&self, previous_feed_retained: bool) -> String {
        let retained = if previous_feed_retained {
            "previous Feed retained"
        } else {
            "no previous Feed was available"
        };
        format!(
            "Remote degraded · {} partial item(s) · {} source(s) omitted · {} service error(s) · {retained} · See Source diagnostics",
            self.items.len(),
            self.omitted_source_ids.len(),
            self.errors.len(),
        )
    }

    /// Show service errors unchanged and identify omissions with no matching
    /// error as client-observed omissions. Generic errors do not supply a reason.
    pub(crate) fn diagnostics(&self) -> DiagnosticPage {
        let omitted: BTreeSet<_> = self.omitted_source_ids.iter().map(String::as_str).collect();
        let diagnosed: BTreeSet<_> = self
            .errors
            .iter()
            .filter_map(|error| error.source_id.as_deref())
            .collect();
        let entries: Vec<_> = self
            .errors
            .iter()
            .map(|error| {
                let is_omitted = error
                    .source_id
                    .as_deref()
                    .is_some_and(|id| omitted.contains(id));
                Diagnostic::Error(error, is_omitted)
            })
            .chain(
                self.omitted_source_ids
                    .iter()
                    .filter(|id| !diagnosed.contains(id.as_str()))
                    .map(|id| Diagnostic::Omitted(id)),
            )
            .collect();
        let count = entries.len().div_ceil(DIAGNOSTICS_PER_PAGE).max(1);
        let index = self.diagnostic_page.min(count - 1);
        let entries = entries
            .into_iter()
            .skip(index * DIAGNOSTICS_PER_PAGE)
            .take(DIAGNOSTICS_PER_PAGE)
            .map(|entry| self.describe_diagnostic(entry))
            .collect();
        DiagnosticPage {
            index,
            count,
            entries,
        }
    }

    fn describe_diagnostic(&self, entry: Diagnostic<'_>) -> String {
        let (id, detail) = match entry {
            Diagnostic::Error(error, omitted) => {
                let prefix = if omitted { "Omitted · " } else { "" };
                (
                    error.source_id.as_deref(),
                    format!("{prefix}{}", error.summary()),
                )
            }
            Diagnostic::Omitted(id) => (
                Some(id),
                format!("{id} · Omitted · service did not provide a reason"),
            ),
        };
        let aliases =
            id.and_then(|id| self.selected_aliases.get(id))
                .map_or_else(String::new, |aliases| {
                    format!(
                        " · selected as {}",
                        aliases.iter().cloned().collect::<Vec<_>>().join(", ")
                    )
                });
        format!("{detail}{aliases}")
    }
}
