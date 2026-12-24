use rune::{Env, Key, KeyEvent, Mods, Runtime};
use siftivra_core::feed::FeedItem;

use super::{Reply, ids, run};
use crate::feed::FeedStatus;
use crate::remote_feed_result::RemoteFeedResult;
use crate::state::State;

#[path = "diagnostic_scroll_tests.rs"]
mod diagnostic_scroll_tests;

fn label_at(runtime: &Runtime<State>, key: &str) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .and_then(|element| element.label)
}

#[test]
fn omitted_sources_are_viewable_by_page_without_invented_service_errors() {
    let mut sources = ids(512);
    sources[0] = "v2ex".into();
    let (result, requests) = run(&sources, vec![Reply::OmitAllWithoutErrors; 6]);
    assert_eq!(requests.len(), 6);
    let RemoteFeedResult::Degraded(degraded) = result.as_ref().unwrap() else {
        panic!("partial response expected");
    };
    assert!(degraded.errors.is_empty());
    assert_eq!(degraded.omitted_source_ids.len(), 512);

    let previous = FeedItem::new(
        "old",
        "Previous article",
        "https://example.test/old",
        "2026-12-20T01:00:00Z",
        "old-source",
    );
    let mut state = State {
        feed_items: vec![previous.clone()],
        ..State::default()
    };
    state.apply_remote_result(result);
    assert_eq!(state.feed_items, [previous]);
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    let first = label_at(&runtime, "source-diagnostic-0").expect("first diagnostic");
    assert!(first.contains("v2ex-share") && first.contains("selected as v2ex"));
    assert!(first.contains("service did not provide a reason"));

    runtime.click("diagnostics-top-Last");
    runtime.frame(0.0);
    let last = label_at(&runtime, "source-diagnostic-11").expect("last diagnostic");
    assert!(last.contains("source-511") && last.contains("service did not provide a reason"));
    let FeedStatus::RemoteDegraded(degraded) = &runtime.state.status else {
        panic!("partial status expected");
    };
    assert_eq!(degraded.diagnostic_page, 25);
    runtime.click("diagnostics-top-First");
    runtime.frame(0.0);
    let FeedStatus::RemoteDegraded(degraded) = &runtime.state.status else {
        panic!("partial status expected");
    };
    assert_eq!(degraded.diagnostic_page, 0);

    runtime.set_full_keyboard_access(false);
    let mut focused = std::collections::BTreeSet::new();
    for _ in 0..128 {
        runtime.key(KeyEvent {
            key: Key::Tab,
            mods: Mods::default(),
        });
        runtime.frame(0.0);
        focused.extend(
            runtime
                .elements()
                .into_iter()
                .filter(|element| element.focused)
                .filter_map(|element| element.key),
        );
        if runtime.elements().iter().any(|element| {
            element.focused && element.key.as_deref() == Some("diagnostics-top-Next")
        }) {
            runtime.key(KeyEvent {
                key: Key::Enter,
                mods: Mods::default(),
            });
            runtime.frame(0.0);
            let FeedStatus::RemoteDegraded(degraded) = &runtime.state.status else {
                panic!("partial status expected");
            };
            assert_eq!(degraded.diagnostic_page, 1);
            return;
        }
    }
    panic!("keyboard did not reach the next diagnostics page: {focused:?}");
}

#[test]
fn service_errors_remain_distinct_from_missing_reasons() {
    let (result, _) = run(
        &["v2ex".into(), "rust-blog".into()],
        vec![Reply::OmitAllWithErrors],
    );
    let RemoteFeedResult::Degraded(degraded) = result.unwrap() else {
        panic!("partial response expected");
    };
    assert_eq!(degraded.errors.len(), 2);
    let entries = degraded.diagnostics().entries;
    assert!(entries.iter().any(|entry| {
        entry.contains("v2ex-share")
            && entry.contains("selected as v2ex")
            && entry.contains("SOURCE_ERROR")
            && entry.contains("unavailable")
    }));
    assert!(
        entries
            .iter()
            .all(|entry| !entry.contains("did not provide a reason"))
    );
}
