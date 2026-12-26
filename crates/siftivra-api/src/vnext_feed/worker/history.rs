//! Admit history reads on the existing bounded worker lane.

use super::*;
use crate::vnext_feed::history_wire::{HistoryAdmissionError, HistoryInput};

impl ReadClient {
    pub(in crate::vnext_feed) fn history(
        &self,
        connection: &FeedConnection,
        input: HistoryInput,
    ) -> Result<RequestId, HistoryAdmissionError> {
        self.history_with_deadline(connection, input, None)
            .map(|(id, _)| id)
    }

    /// Returns the operation deadline on first admission and reuses it for
    /// subsequent pages without extending the operation's budget.
    pub(in crate::vnext_feed) fn history_with_deadline(
        &self,
        connection: &FeedConnection,
        input: HistoryInput,
        deadline: Option<Instant>,
    ) -> Result<(RequestId, Instant), HistoryAdmissionError> {
        let endpoint = connection.endpoint().to_owned();
        let prepared =
            PreparedHistory::new(&endpoint, input).map_err(HistoryAdmissionError::Request)?;
        self.submit_until(Some(&endpoint), deadline, |id| Command::History {
            id,
            endpoint: endpoint.clone(),
            prepared: Box::new(prepared),
        })
        .map_err(HistoryAdmissionError::Read)
    }
}
