//! Cancellation, deadlines and service retry delays at the wire boundary.

use std::sync::Mutex;
use std::time::{Instant, SystemTime};

use siftivra_contract::parse_retry_after;

use super::{Mailbox, current, lock};
use crate::{
    HttpRequest, HttpResponse, HttpTransport, NetworkErrorKind, RedirectFreeTransport, RequestId,
    ResponseError, TransportError,
};

/// A blocked send remains owned by the worker after cancellation.
pub(super) struct Cancellable<'a, T> {
    transport: &'a mut T,
    mailbox: &'a Mutex<Mailbox>,
    id: RequestId,
    deadline: Instant,
    endpoint: Option<&'a str>,
}

impl<'a, T> Cancellable<'a, T> {
    pub(super) fn new(
        transport: &'a mut T,
        mailbox: &'a Mutex<Mailbox>,
        id: RequestId,
        deadline: Instant,
        endpoint: Option<&'a str>,
    ) -> Self {
        Self {
            transport,
            mailbox,
            id,
            deadline,
            endpoint,
        }
    }
}

impl<T: RedirectFreeTransport> HttpTransport for Cancellable<'_, T> {
    fn send(&mut self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.send_without_redirects(request)
    }
}

impl<T: RedirectFreeTransport> RedirectFreeTransport for Cancellable<'_, T> {
    fn send_without_redirects(
        &mut self,
        request: HttpRequest,
    ) -> Result<HttpResponse, TransportError> {
        if !current(self.mailbox, self.id) {
            return Err(ResponseError::Cancelled {
                request_id: request.request_id,
            }
            .into());
        }
        let request_id = request.request_id;
        let result = self
            .transport
            .send_without_redirects_until(request, self.deadline);
        if let (Some(endpoint), Ok(response)) = (self.endpoint, &result) {
            observe_retry_after(self.mailbox, endpoint, request_id, response);
        }
        if !current(self.mailbox, self.id) {
            return Err(ResponseError::Cancelled { request_id }.into());
        }
        if Instant::now() >= self.deadline
            && !matches!(
                result,
                Err(TransportError::Response(
                    ResponseError::DeadlineElapsed { .. }
                ))
            )
        {
            return Err(ResponseError::Network {
                request_id,
                kind: NetworkErrorKind::Timeout,
            }
            .into());
        }
        result
    }
}

fn observe_retry_after(
    mailbox: &Mutex<Mailbox>,
    endpoint: &str,
    request_id: RequestId,
    response: &HttpResponse,
) {
    if response.request_id != request_id || !matches!(response.status, 429 | 503) {
        return;
    }
    let mut headers = response
        .headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("retry-after"));
    let Some((_, value)) = headers.next() else {
        return;
    };
    if headers.next().is_some() {
        return;
    }
    let received_at = SystemTime::now();
    let received = Instant::now();
    if let Some(delay) = parse_retry_after(value, received_at) {
        lock(mailbox).retry.record(endpoint, received, delay);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::time::Duration;

    use super::*;
    use crate::vnext_feed::worker::retry::RetryDelays;

    #[test]
    fn only_matching_unambiguous_throttling_responses_record_a_delay() {
        let mailbox = Mutex::new(Mailbox {
            commands: None,
            timeout: Duration::from_secs(1),
            stopped: false,
            active: None,
            result: None,
            retry: RetryDelays::default(),
        });
        let id = RequestId::new(1);
        let mut response = HttpResponse {
            request_id: RequestId::new(2),
            status: 429,
            headers: BTreeMap::from([("Retry-After".into(), "60".into())]),
            body: Vec::new(),
        };
        observe_retry_after(&mailbox, "https://a.test", id, &response);
        response.request_id = id;
        response.status = 200;
        observe_retry_after(&mailbox, "https://a.test", id, &response);
        response.status = 503;
        response.headers.insert("retry-after".into(), "120".into());
        observe_retry_after(&mailbox, "https://a.test", id, &response);
        assert_eq!(
            lock(&mailbox)
                .retry
                .remaining("https://a.test", Instant::now()),
            None
        );
        response.headers.remove("retry-after");
        observe_retry_after(&mailbox, "https://a.test", id, &response);
        let delay = lock(&mailbox)
            .retry
            .remaining("https://a.test", Instant::now())
            .unwrap();
        assert!(delay <= Duration::from_secs(60) && !delay.is_zero());
    }
}
