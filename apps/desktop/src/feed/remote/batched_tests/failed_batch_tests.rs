use super::{Reply, ids, run_detailed};
use crate::remote_feed_result::FeedLoadError;

#[test]
fn http_failure_is_distinct_from_invalid_json() {
    for (reply, expected) in [
        (Reply::Failure, "remote request failed: HTTP 503"),
        (
            Reply::Invalid,
            "remote response decode failed: invalid JSON",
        ),
    ] {
        let (result, _) = run_detailed(&ids(101), vec![Reply::Complete, reply]);
        let FeedLoadError::Batch(failure) = result.unwrap_err() else {
            panic!("batch failure expected");
        };
        assert_eq!(failure.message, expected);
    }
}

#[test]
fn failed_later_batch_identifies_only_requested_unverified_sources() {
    let mut sources = ids(201);
    sources[100] = "v2ex".into();
    for reply in [Reply::Failure, Reply::Invalid, Reply::Disconnect] {
        let (result, requests) = run_detailed(&sources, vec![Reply::Complete, reply]);
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[1][0], "v2ex-share");
        let FeedLoadError::Batch(failure) = result.unwrap_err() else {
            panic!("batch failure expected");
        };
        assert_eq!(failure.requested.len(), 100);
        assert_eq!(failure.requested["v2ex-share"], ["v2ex"]);
        assert_eq!(failure.not_requested, 1);
        assert!(
            failure
                .diagnostics()
                .entries
                .iter()
                .all(|entry| { entry.contains("not verified") && !entry.contains("Omitted") })
        );
    }
}
