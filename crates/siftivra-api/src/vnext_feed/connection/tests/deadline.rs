use siftivra_core::vnext::feed::SourceFailureReason;

use super::*;
use crate::{NetworkErrorKind, ResponseError};

struct TimeoutAt<T> {
    inner: T,
    attempt: usize,
    fail_at: usize,
    dispatched: bool,
}

impl<T: RedirectFreeTransport> HttpTransport for TimeoutAt<T> {
    fn send(&mut self, request: crate::HttpRequest) -> Result<HttpResponse, TransportError> {
        self.send_without_redirects(request)
    }
}

impl<T: RedirectFreeTransport> RedirectFreeTransport for TimeoutAt<T> {
    fn send_without_redirects(
        &mut self,
        request: crate::HttpRequest,
    ) -> Result<HttpResponse, TransportError> {
        self.attempt += 1;
        if self.attempt == self.fail_at {
            let request_id = request.request_id;
            return Err(if self.dispatched {
                ResponseError::Network {
                    request_id,
                    kind: NetworkErrorKind::Timeout,
                }
            } else {
                ResponseError::DeadlineElapsed { request_id }
            }
            .into());
        }
        self.inner.send_without_redirects(request)
    }
}

#[test]
fn timeout_in_either_discovery_stage_is_typed() {
    for fail_at in [1, 2] {
        for dispatched in [false, true] {
            let mut transport = TimeoutAt {
                inner: transport("node-a"),
                attempt: 0,
                fail_at,
                dispatched,
            };
            let result = FeedConnection::connect(
                &mut transport,
                endpoint(),
                "account",
                "profile",
                RequestId::new(1),
                RequestId::new(2),
            );
            assert!(matches!(result, Err(ConnectionError::Timeout)));
            assert_eq!(transport.attempt, fail_at);
        }
    }
}

#[test]
fn later_batch_timeout_distinguishes_dispatched_and_unrequested_sources() {
    let connection = connection_with_sources(201);
    let mut app = FeedApplication::default();
    let ticket = app
        .start(
            connection
                .query(
                    connection.sources.keys().cloned(),
                    Some(1_797_000_000_000),
                    20,
                )
                .unwrap(),
        )
        .unwrap();
    for dispatched in [false, true] {
        let mut transport = TimeoutAt {
            inner: BatchProbe::default(),
            attempt: 0,
            fail_at: 2,
            dispatched,
        };
        let problem = connection
            .fetch(&mut transport, &ticket, RequestId::new(200))
            .unwrap_err();
        assert_eq!(problem.failure, FeedFailure::Timeout);
        assert_eq!(transport.attempt, 2);
        assert_eq!(transport.inner.requests.len(), 1);
        assert_eq!(problem.sources.len(), 101);
        let expected = if dispatched {
            SourceFailureReason::Unverified
        } else {
            SourceFailureReason::NotRequested
        };
        assert!(
            problem.sources[..100]
                .iter()
                .all(|source| source.reason == expected)
        );
        assert_eq!(
            problem.sources[100].reason,
            SourceFailureReason::NotRequested
        );
    }
}
