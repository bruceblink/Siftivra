use rune::{Env, Runtime, TextEdit};
use siftivra_api::RemoteNodeIdentity;
use siftivra_core::feed::FeedItem;

use crate::feed::FeedStatus;
use crate::remote_feed_result::BatchFailure;
use crate::state::{State, node_remote::NodeFeedError};

#[test]
fn failed_new_node_is_identified_while_previous_node_feed_remains() {
    let url = "http://127.0.0.1:12345";
    let previous_node = RemoteNodeIdentity::new(url, "node-a").unwrap();
    let failed_node = RemoteNodeIdentity::new(url, "node-b").unwrap();
    let previous = FeedItem::new(
        "old",
        "Previous",
        "https://example.test/old",
        "2026-12-20T00:00:00Z",
        "source-a",
    );
    let mut state = State {
        remote_base_url: TextEdit::new(url),
        remote_feed_node: Some(previous_node.clone()),
        feed_items: vec![previous.clone()],
        ..State::default()
    };
    state.apply_node_feed(
        url.into(),
        state.selected_source.clone(),
        state.feed_time_range,
        Err(NodeFeedError::Batch {
            node: failed_node.clone(),
            failure: BatchFailure {
                message: "HTTP 503".into(),
                requested: [("source-b".into(), vec![])].into(),
                not_requested: 1,
                diagnostic_page: 0,
            },
        }),
    );
    let FeedStatus::RemoteBatchError { node, .. } = &state.status else {
        panic!("expected batch error");
    };
    assert_eq!(node, &failed_node);
    assert_eq!(state.remote_feed_node, Some(previous_node));
    assert_eq!(state.feed_items, [previous]);
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    assert!(
        runtime
            .elements()
            .iter()
            .any(|element| element.label.as_deref() == Some("Requested node · node-b"))
    );
    assert!(runtime.state.status.label().contains("not verified"));
}
