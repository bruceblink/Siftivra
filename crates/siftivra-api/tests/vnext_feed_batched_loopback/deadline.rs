//! Verify the total read deadline against an actual loopback socket.

use super::*;
use siftivra_api::vnext_feed::session::FeedSession;
use siftivra_core::vnext::feed::{FeedAnchor, FeedViewStatus};

fn finish(session: &mut FeedSession, wakes: &Receiver<()>) {
    let deadline = Instant::now() + WAIT;
    while !session.poll() {
        wakes
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("read worker publishes before the test deadline");
    }
}

#[test]
fn a_timed_out_second_batch_retains_the_snapshot_and_can_be_retried() {
    let (entered, entered_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let server = Server::start_with_gate(Some(Gate {
        entered,
        release: release_rx,
    }));
    let (wake, wakes) = mpsc::channel();
    let mut owner = ReadOwner::spawn_with_timeout(
        UreqTransport::with_timeout(WAIT),
        Arc::new(move || {
            let _ = wake.send(());
        }),
        Duration::from_secs(2),
    )
    .unwrap();
    let mut session = FeedSession::new(owner.client());
    session
        .connect(server.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    finish(&mut session, &wakes);
    session
        .refresh(&server.endpoint, (0..201).map(source_id), Some(SINCE), 20)
        .unwrap();
    finish(&mut session, &wakes);
    let previous = session.feed().articles().to_vec();
    assert_eq!(previous.len(), 200);
    let selected = previous[0].identity;
    assert!(session.select_visible("", selected));
    let anchor = FeedAnchor {
        article: selected,
        offset_px: 29,
    };
    assert!(session.set_anchor(Some(anchor)));

    server.set_mode(TIMEOUT_SECOND);
    session.retry(&server.endpoint).unwrap();
    entered_rx
        .recv_timeout(WAIT)
        .expect("second HTTP batch entered the controlled gate");
    // The socket remains blocked until the native client reports its timeout.
    let deadline = Instant::now() + Duration::from_secs(4);
    while !session.poll() {
        wakes
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("total operation deadline precedes the five-second socket budget");
    }
    assert_eq!(
        session.feed().view("").status(),
        FeedViewStatus::Failed {
            failure: FeedFailure::Timeout,
            retained: true,
        }
    );
    assert_eq!(session.feed().articles(), previous);
    assert_eq!(
        session.feed().view("").selected().unwrap().identity,
        selected
    );
    assert_eq!(session.feed().anchor, Some(anchor));
    server.assert_batches(2);
    let view = session.feed().view("");
    let diagnostics = view.diagnostics();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.source_id == source_id(100) && d.reason == SourceFailureReason::Unverified)
    );
    assert!(diagnostics.iter().any(|d| d.source_id == source_id(200)
        && d.reason == SourceFailureReason::NotRequested));

    release.send(()).unwrap();
    server.set_mode(UPDATED);
    session.retry(&server.endpoint).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(
        session.feed().view("").status(),
        FeedViewStatus::Ready { empty: false }
    );
    assert_ne!(session.feed().articles(), previous);
    assert_eq!(
        session.feed().view("").selected().unwrap().identity,
        selected
    );
    assert_eq!(session.feed().anchor, Some(anchor));
    server.assert_batches(3);
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}
