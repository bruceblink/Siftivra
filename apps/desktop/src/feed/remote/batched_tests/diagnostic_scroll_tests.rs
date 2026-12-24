use rune::{Env, Runtime};

use crate::feed::FeedStatus;
use crate::remote_feed_result::{RemoteDegradedState, RemoteErrorDetail};
use crate::state::State;

fn state() -> State {
    let mut errors = Vec::new();
    let mut omitted = Vec::new();
    for index in 0..21 {
        let id = format!("source-{index:02}");
        let message = match index {
            0 => format!("{}FIRST-END", "reason ".repeat(144)),
            20 => format!("{}LAST-END", "detail ".repeat(144)),
            _ => "source unavailable".to_owned(),
        };
        omitted.push(id.clone());
        errors.push(RemoteErrorDetail {
            code: Some("SOURCE_ERROR".into()),
            source_id: Some(id),
            message,
        });
    }
    State {
        status: FeedStatus::RemoteDegraded(RemoteDegradedState {
            items: Vec::new(),
            errors,
            omitted_source_ids: omitted,
            selected_aliases: Default::default(),
            diagnostic_page: 0,
        }),
        ..State::default()
    }
}

fn rect(runtime: &Runtime<State>, key: &str) -> [f32; 4] {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing element {key}"))
        .rect
}

fn scroll_until_visible(runtime: &mut Runtime<State>, viewport_key: &str, target_key: &str) {
    for _ in 0..80 {
        let viewport = rect(runtime, viewport_key);
        let target = rect(runtime, target_key);
        let top = viewport[1];
        let bottom = top + viewport[3];
        if target[1] >= top - 1.0 && target[1] + target[3] <= bottom + 1.0 {
            return;
        }
        let delta = if target[1] < top { 400.0 } else { -400.0 };
        runtime.wheel(
            viewport[0] + viewport[2] - 2.0,
            top + viewport[3] * 0.5,
            delta,
        );
        runtime.frame(0.1);
    }
    panic!("could not scroll {target_key} into {viewport_key}");
}

#[test]
fn long_reasons_and_paging_controls_are_scrollable_at_wide_and_compact_sizes() {
    for (size, viewport) in [
        ((1280.0, 720.0), "detail-inspector"),
        ((960.0, 640.0), "workspace-content"),
    ] {
        let mut runtime = Runtime::new(state(), crate::ui::view, size, Env::new(true, 1.0));
        runtime.frame(0.0);
        let notice = rect(&runtime, "status-notice");
        assert!(
            notice[3] < 100.0,
            "summary must leave room for the feed at {size:?}: {notice:?}"
        );
        scroll_until_visible(&mut runtime, viewport, "source-diagnostic-0");
        let first = runtime
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("source-diagnostic-0"))
            .unwrap();
        assert!(first.label.as_deref().unwrap().ends_with("FIRST-END"));
        assert!(first.rect[3] > 30.0, "long reason must wrap at {size:?}");

        scroll_until_visible(&mut runtime, viewport, "diagnostics-bottom-Next");
        runtime.click("diagnostics-bottom-Next");
        runtime.frame(0.0);
        let FeedStatus::RemoteDegraded(degraded) = &runtime.state.status else {
            panic!("partial status expected");
        };
        assert_eq!(degraded.diagnostic_page, 1);
        scroll_until_visible(&mut runtime, viewport, "source-diagnostic-0");
        let last = runtime
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("source-diagnostic-0"))
            .unwrap();
        assert!(last.label.as_deref().unwrap().ends_with("LAST-END"));
        assert!(
            last.rect[3] > 30.0,
            "last long reason must wrap at {size:?}"
        );

        scroll_until_visible(&mut runtime, viewport, "diagnostics-bottom-Previous");
        runtime.click("diagnostics-bottom-Previous");
        runtime.frame(0.0);
        let FeedStatus::RemoteDegraded(degraded) = &runtime.state.status else {
            panic!("partial status expected");
        };
        assert_eq!(degraded.diagnostic_page, 0);
    }
}
