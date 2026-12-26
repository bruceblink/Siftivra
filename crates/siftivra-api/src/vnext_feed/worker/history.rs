//! Admit history reads on the existing bounded worker lane.

use super::*;
use crate::vnext_feed::history_wire::{HistoryAdmissionError, HistoryInput};

impl ReadClient {
    pub(in crate::vnext_feed) fn history(
        &self,
        connection: &FeedConnection,
        input: HistoryInput,
    ) -> Result<RequestId, HistoryAdmissionError> {
        let endpoint = connection.endpoint().to_owned();
        let prepared =
            PreparedHistory::new(&endpoint, input).map_err(HistoryAdmissionError::Request)?;
        self.submit(Some(&endpoint), |id| Command::History {
            id,
            endpoint: endpoint.clone(),
            prepared: Box::new(prepared),
        })
        .map_err(HistoryAdmissionError::Read)
    }
}
