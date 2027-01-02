use crate::briefing::{BriefingDay, BriefingMode};
use crate::design_system::Appearance;
use crate::state::State;
use rune::{Env, Key, KeyEvent, Mods, Runtime};

#[path = "checkpoint_tests.rs"]
mod checkpoint_tests;

#[path = "gutter_tests.rs"]
mod gutter_tests;

#[path = "relationship_graph_tests.rs"]
mod relationship_graph_tests;

#[path = "timeline_tests.rs"]
mod timeline_tests;

fn runtime(width: f32, appearance: Appearance) -> Runtime<State> {
    let mut state = State {
        appearance,
        ..State::default()
    };
    state.open_briefing();
    let mut runtime = Runtime::new(state, crate::ui::view, (width, 640.0), Env::new(true, 1.0));
    runtime.on_key = Some(crate::ui::on_key);
    runtime.frame(0.0);
    runtime
}

fn key(runtime: &mut Runtime<State>, key: Key) {
    runtime.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
}

fn click(runtime: &mut Runtime<State>, key: &str) {
    for _ in 0..32 {
        if runtime.try_click(key).is_ok() {
            return;
        }
        let elements = runtime.elements();
        let target = elements
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .expect("target exists");
        let viewport = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("briefing-panel-scroll"))
            .or_else(|| {
                elements.iter().find(|e| {
                    e.key.as_deref() == Some("briefing-detail-scroll")
                        && target.rect[0] >= e.rect[0]
                })
            })
            .or_else(|| {
                elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some("briefing-list-scroll"))
            })
            .or_else(|| {
                elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some("briefing-stacked-scroll"))
            })
            .expect("scroll region exists");
        let [x, y, w, h] = viewport.rect;
        let delta = if target.rect[1] < y { 160.0 } else { -160.0 };
        runtime.pointer_move(x + w / 2.0, y + h / 2.0);
        runtime.wheel(x + w / 2.0, y + h / 2.0, delta);
        for _ in 0..8 {
            runtime.frame(1.0 / 60.0);
        }
    }
    panic!(
        "could not scroll {key} into view: {:?}, offset {:?}, max {:?}",
        runtime.try_click(key).err(),
        runtime.scroll_offset_f64("briefing-detail-scroll"),
        runtime.scroll_max_f64("briefing-detail-scroll")
    );
}

fn has(runtime: &Runtime<State>, key: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

#[test]
fn briefing_displays_local_instants_and_keeps_reporting_dates() {
    // Reporting dates retain their UTC calendar date in every local time zone.
    assert_eq!(super::period_date(1_704_067_199_999), "2023-12-31");
    let runtime = runtime(1280.0, Appearance::Light);
    assert!(
        runtime
            .elements()
            .iter()
            .any(|e| { e.text.as_deref().is_some_and(|s| s.contains("Local time")) })
    );
    assert!(
        !runtime
            .elements()
            .iter()
            .any(|e| { e.text.as_deref().is_some_and(|s| s.contains("UTC+8")) })
    );
    let snapshot = super::timestamp(runtime.state.briefing.as_of_ms());
    assert!(runtime.elements().iter().any(|e| {
        e.text
            .as_deref()
            .is_some_and(|s| s.contains(&format!("Snapshot {snapshot}")))
    }));
    assert!(!runtime.elements().iter().any(|e| {
        e.text
            .as_deref()
            .is_some_and(|s| s.contains("Snapshot ") && s.ends_with(" UTC"))
    }));
}

#[test]
fn briefing_times_are_visible_in_detail_coverage_and_evidence() {
    fn contains_text(runtime: &Runtime<State>, needle: &str) -> bool {
        runtime
            .elements()
            .iter()
            .any(|e| e.text.as_deref().is_some_and(|s| s.contains(needle)))
    }

    for width in [720.0, 1280.0] {
        let mut runtime = runtime(width, Appearance::Light);
        let today = super::timestamp(1_798_761_600_000);
        let yesterday = super::timestamp(1_798_675_200_000);
        click(&mut runtime, "briefing-coverage-toggle");
        assert!(contains_text(&runtime, &format!("Last success: {today}")));
        if width < 800.0 {
            click(&mut runtime, "briefing-card-correction-1-11-2");
        }
        let elements = runtime.elements();
        let text_at = |key: &str| {
            elements
                .iter()
                .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
                .and_then(|e| e.text.as_deref())
        };
        assert_eq!(text_at("timeline-kind-1-11-2"), Some("Correction"));
        assert_eq!(text_at("timeline-time-1-11-2"), Some(today.as_str()));
        assert_eq!(
            text_at("timeline-meta-1-11-2"),
            Some(format!("Available {today} · Version 2 · Not marked reviewed").as_str())
        );
        assert!(contains_text(&runtime, "Period 2026-12-31"));
        click(&mut runtime, "current-evidence-0");
        runtime.frame(0.0);
        let source = runtime.state.briefing.selected_evidence().unwrap();
        assert_eq!(source.visible_ms, 1_798_675_200_000);
        let expected = format!("Version 1 · Passage 1 · Available {yesterday}");
        let elements = runtime.elements();
        assert!(
            elements
                .iter()
                .any(|e| e.text.as_deref() == Some(expected.as_str())),
            "expected {expected:?}, evidence text {:?}",
            elements
                .iter()
                .filter_map(|e| e.text.as_deref())
                .filter(|s| s.contains("Available"))
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn briefing_fits_both_themes_and_window_sizes() {
    for width in [720.0, 960.0, 1280.0, 1920.0] {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let mut runtime = runtime(width, appearance);
            for key in [
                "briefing-local-files",
                "briefing-close",
                "briefing-overview",
                "briefing-following",
                "briefing-coverage",
            ] {
                assert!(has(&runtime, key), "{width} {appearance:?} {key}");
            }
            if runtime.state.briefing.compact_layout {
                click(&mut runtime, "briefing-card-correction-1-11-2");
            }
            assert!(has(&runtime, "briefing-current-update"));
            for element in runtime
                .elements()
                .iter()
                .filter(|e| !e.exiting && e.focusable)
            {
                assert!(element.rect[0] >= -1.0, "{width}: {:?}", element.key);
                assert!(
                    element.rect[0] + element.rect[2] <= width + 1.0,
                    "{width}: {:?}",
                    element.key
                );
            }
        }
    }
}

#[test]
fn follow_pause_revisit_and_acknowledge_are_independent() {
    let mut runtime = runtime(1920.0, Appearance::Dark);
    let selected = runtime.state.briefing.selected_update.unwrap();
    assert!(
        !runtime
            .state
            .briefing
            .selected_detail()
            .unwrap()
            .timeline
            .iter()
            .find(|u| u.key == selected)
            .unwrap()
            .seen
    );
    click(&mut runtime, "briefing-follow");
    click(&mut runtime, "briefing-following");
    assert_eq!(runtime.state.briefing.mode, BriefingMode::Following);
    click(&mut runtime, "briefing-pause");
    assert!(has(&runtime, "briefing-resume"));
    click(&mut runtime, "briefing-resume");
    assert!(has(&runtime, "briefing-pause"));
    click(&mut runtime, "briefing-current-review");
    assert!(
        runtime
            .state
            .briefing
            .selected_detail()
            .unwrap()
            .timeline
            .iter()
            .find(|u| u.key == selected)
            .unwrap()
            .seen
    );
    click(&mut runtime, "briefing-unfollow");
    assert!(runtime.state.briefing.following().is_empty());
    click(&mut runtime, "briefing-overview");
    click(&mut runtime, "briefing-yesterday");
    assert_eq!(runtime.state.briefing.day, BriefingDay::Yesterday);
    click(&mut runtime, "briefing-today");
    assert_eq!(runtime.state.briefing.day, BriefingDay::Today);
}

#[test]
fn evidence_and_reader_back_are_keyboard_reversible() {
    let mut runtime = runtime(960.0, Appearance::Light);
    click(&mut runtime, "briefing-card-correction-1-11-2");
    click(&mut runtime, "current-evidence-0");
    assert!(has(&runtime, "briefing-evidence-title"));
    assert!(!has(&runtime, "briefing-open-source"));
    key(&mut runtime, Key::Escape);
    assert!(has(&runtime, "briefing-event-title"));
    key(&mut runtime, Key::Escape);
    assert!(has(&runtime, "briefing-list-scroll"));
    key(&mut runtime, Key::Escape);
    assert!(!runtime.state.briefing_open);
}

#[test]
fn profile_dialog_cancellation_preserves_the_current_snapshot() {
    let mut runtime = runtime(960.0, Appearance::Light);
    let selection = runtime.state.briefing.selected_update;
    click(&mut runtime, "briefing-local-files");
    click(&mut runtime, "briefing-open-progress");
    assert!(runtime.file_dialog().is_some());
    runtime.resolve_file_dialog(None).unwrap();
    runtime.frame(0.0);
    assert_eq!(runtime.state.briefing.selected_update, selection);
    assert!(
        runtime
            .state
            .briefing
            .profile_notice
            .as_deref()
            .is_some_and(|s| s.contains("cancelled"))
    );
}

#[test]
fn coverage_filters_and_trend_evidence_are_reachable() {
    let mut runtime = runtime(960.0, Appearance::Light);
    click(&mut runtime, "briefing-coverage-toggle");
    assert!(runtime.state.briefing.coverage_open);
    click(&mut runtime, "briefing-coverage-toggle");
    click(&mut runtime, "briefing-filters");
    click(&mut runtime, "briefing-filter-time-7 days");
    assert!(runtime.state.briefing.filter.since_ms.is_some());
    click(&mut runtime, "briefing-filter-reset");
    assert!(runtime.state.briefing.filter.is_empty());
    key(&mut runtime, Key::Escape);
    assert!(!runtime.state.briefing.filters_open);
    click(&mut runtime, "briefing-card-trend-4-41-1");
    assert!(has(&runtime, "briefing-series-1"));
    assert!(
        runtime
            .elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("series-change-1")
                && e.text.as_deref() == Some("Up 5.0 percentage points"))
    );
    assert!(has(&runtime, "series-gaps-1"));
    assert!(has(&runtime, "series-1-point-2"));
}

#[test]
fn progress_dialog_cancellation_keeps_session_choices() {
    let mut runtime = runtime(960.0, Appearance::Dark);
    click(&mut runtime, "briefing-card-correction-1-11-2");
    click(&mut runtime, "briefing-follow");
    key(&mut runtime, Key::Escape);
    click(&mut runtime, "briefing-local-files");
    for key in ["briefing-save-progress", "briefing-open-progress"] {
        click(&mut runtime, key);
        assert!(runtime.file_dialog().is_some());
        runtime.resolve_file_dialog(None).unwrap();
        runtime.frame(0.0);
        assert!(
            runtime
                .state
                .briefing
                .profile_notice
                .as_deref()
                .is_some_and(|s| s.contains("cancelled"))
        );
    }
    assert_eq!(runtime.state.briefing.following().len(), 1);
}

#[test]
fn imported_headlines_can_be_paged_and_opened_as_evidence() {
    use std::sync::{Arc, mpsc};
    use std::time::{Duration, Instant};

    let path =
        std::env::temp_dir().join(format!("siftivra-briefing-ui-{}.rss", std::process::id()));
    let mut rss = String::from(
        "<rss version=\"2.0\"><channel><title>Test feed</title><link>https://example.test/</link><description>Test</description>",
    );
    for i in 0..25 {
        rss.push_str(&format!(
            "<item><guid>item-{i}</guid><title>Headline {i}</title><link>https://example.test/{i}</link></item>"
        ));
    }
    rss.push_str("<item><guid>copy-one</guid><title>Headline 0</title><link>https://EXAMPLE.test:443/0</link></item>");
    rss.push_str("<item><guid>copy-two</guid><title>Headline 0</title><link>https://Example.test:443/0</link></item>");
    rss.push_str("</channel></rss>");
    std::fs::write(&path, rss).unwrap();
    let mut runtime = runtime(1920.0, Appearance::Light);
    let (tx, rx) = mpsc::channel();
    runtime.state.briefing.setup_worker(Arc::new(move || {
        let _ = tx.send(());
    }));
    runtime.state.request_briefing_import(path.clone());
    let deadline = Instant::now() + Duration::from_secs(5);
    while runtime
        .state
        .briefing
        .import_notice
        .as_deref()
        .is_some_and(|s| s.contains("Reading"))
    {
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .unwrap();
        runtime.state.briefing.poll_worker();
    }
    assert!(
        !runtime.state.briefing.is_example,
        "{:?}",
        runtime.state.briefing.import_notice
    );
    runtime.frame(0.0);
    assert_eq!(runtime.state.briefing.report_page().total, 25);
    assert!(
        runtime
            .elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("Local file parsed"))
    );
    assert!(runtime.elements().iter().any(|e| {
        e.text
            .as_deref()
            .is_some_and(|s| s.contains("No remote refresh"))
    }));
    click(&mut runtime, "briefing-coverage-toggle");
    assert!(!runtime.elements().iter().any(|e| {
        e.text
            .as_deref()
            .is_some_and(|s| s.contains("Last success"))
    }));
    click(&mut runtime, "briefing-coverage-toggle");
    click(&mut runtime, "briefing-report-next");
    assert_eq!(runtime.state.briefing.report_page().offset, 20);
    assert!(has(&runtime, "briefing-open-source"));
    click(&mut runtime, "briefing-open-source");
    assert!(
        runtime
            .take_url_requests()
            .iter()
            .any(|url| url.starts_with("https://example.test/"))
    );
    let mut page = runtime.state.briefing.report_page();
    let mut headline = page.cards.iter().find(|c| c.title == "Headline 0").cloned();
    if headline.is_none() {
        click(&mut runtime, "briefing-report-previous");
        page = runtime.state.briefing.report_page();
        headline = page.cards.iter().find(|c| c.title == "Headline 0").cloned();
    }
    let headline = headline.unwrap();
    let key = headline.update.key;
    click(
        &mut runtime,
        &format!(
            "briefing-card-report-{}-{}-{}",
            headline.id, key.node, key.version
        ),
    );
    click(&mut runtime, "briefing-open-source");
    click(&mut runtime, "briefing-open-source-2");
    click(&mut runtime, "briefing-open-source-3");
    let opened = runtime.take_url_requests();
    assert!(opened.iter().any(|url| url == "https://EXAMPLE.test:443/0"));
    assert!(opened.iter().any(|url| url == "https://Example.test:443/0"));
    let watch = runtime
        .state
        .briefing
        .worker
        .take()
        .unwrap()
        .shutdown_watch();
    assert!(crate::persistence_lifecycle::wait_for_joins(
        &[watch],
        deadline
    ));
    std::fs::remove_file(path).unwrap();
}

#[test]
fn reserved_example_links_are_never_opened() {
    fn view(state: &State, _: &mut rune::Cx<State>) -> rune::El {
        let theme = crate::design_system::ThemeTokens::for_mode(state.appearance);
        super::evidence::source_action(
            "https://briefing.example/path",
            false,
            theme,
            "example-link".into(),
        )
    }
    let runtime = Runtime::new(State::default(), view, (500.0, 300.0), Env::new(true, 1.0));
    assert!(!has(&runtime, "example-link"));
}

#[test]
fn compact_navigation_returns_through_evidence_and_restores_the_list() {
    let mut runtime = runtime(720.0, Appearance::Light);
    runtime.set_viewport((720.0, 480.0), 1.0);
    runtime.frame(0.0);
    click(&mut runtime, "briefing-local-files");
    assert!(has(&runtime, "briefing-panel-scroll"));
    key(&mut runtime, Key::Escape);
    click(&mut runtime, "briefing-filters");
    assert!(has(&runtime, "briefing-panel-scroll"));
    key(&mut runtime, Key::Escape);
    let card = "briefing-card-trend-4-41-1";
    click(&mut runtime, card);
    assert!(runtime.state.briefing.compact_detail);
    assert!(!has(&runtime, "briefing-list-scroll"));
    click(&mut runtime, "current-evidence-0");
    assert!(has(&runtime, "briefing-evidence-title"));
    key(&mut runtime, Key::Escape);
    assert!(has(&runtime, "briefing-event-title"));
    key(&mut runtime, Key::Escape);
    assert!(!runtime.state.briefing.compact_detail);
    assert!(has(&runtime, "briefing-list-scroll"));
    assert_eq!(runtime.state.briefing.return_focus.as_deref(), Some(card));
    assert!(
        runtime
            .elements()
            .iter()
            .any(|e| e.key.as_deref() == Some(card) && e.focused)
    );
}

#[test]
fn resizing_an_open_evidence_pane_preserves_navigation_levels() {
    let mut runtime = runtime(1280.0, Appearance::Light);
    click(&mut runtime, "current-evidence-0");
    runtime.set_viewport((720.0, 480.0), 1.0);
    runtime.frame(0.0);
    runtime.frame(0.0);
    assert!(runtime.state.briefing.compact_layout && runtime.state.briefing.compact_detail);
    key(&mut runtime, Key::Escape);
    assert!(has(&runtime, "briefing-event-title"));
    key(&mut runtime, Key::Escape);
    assert!(has(&runtime, "briefing-list-scroll"));
    runtime.set_viewport((1280.0, 820.0), 1.0);
    runtime.frame(0.0);
    runtime.frame(0.0);
    assert!(!runtime.state.briefing.compact_layout);
    key(&mut runtime, Key::Escape);
    assert!(!runtime.state.briefing_open);
}

#[test]
fn reader_return_restores_sidebar_keyboard_focus() {
    let mut runtime = runtime(960.0, Appearance::Light);
    click(&mut runtime, "briefing-close");
    assert!(!runtime.state.briefing_open);
    assert!(
        runtime
            .elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("workspace-briefing") && e.focused)
    );
}

#[test]
fn reviewed_events_can_be_paged_and_selected() {
    use std::sync::{Arc, mpsc};
    use std::time::{Duration, Instant};

    let mut snapshot: serde_json::Value =
        serde_json::from_str(include_str!("../briefing/example.json")).unwrap();
    let template = snapshot["events"][0].clone();
    let events: Vec<_> = (1..=53)
        .map(|id| {
            let mut event = template.clone();
            event["id"] = id.into();
            event["title"] = format!("Reviewed event {id}").into();
            for update in event["updates"].as_array_mut().unwrap() {
                let version = update["version"].as_u64().unwrap() as usize;
                let citation = snapshot["sources"][version - 1]["citation"].clone();
                update["claim"] = serde_json::Value::Null;
                update["links"] = serde_json::json!([{"citation": citation, "role": "context"}]);
            }
            event
        })
        .collect();
    snapshot["events"] = events.into();
    snapshot["dataset"] = "ui-paging-test".into();
    snapshot["records"] = serde_json::Value::Array(Vec::new());
    let path = std::env::temp_dir().join(format!(
        "siftivra-briefing-paging-{}.json",
        std::process::id()
    ));
    std::fs::write(&path, serde_json::to_vec(&snapshot).unwrap()).unwrap();
    let mut runtime = runtime(1920.0, Appearance::Light);
    let (tx, rx) = mpsc::channel();
    runtime.state.briefing.setup_worker(Arc::new(move || {
        let _ = tx.send(());
    }));
    runtime.state.request_briefing_import(path.clone());
    let deadline = Instant::now() + Duration::from_secs(5);
    while runtime
        .state
        .briefing
        .import_notice
        .as_deref()
        .is_some_and(|s| s.contains("Reading"))
    {
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .unwrap();
        runtime.state.briefing.poll_worker();
    }
    assert!(
        !runtime.state.briefing.is_example,
        "{:?}",
        runtime.state.briefing.import_notice
    );
    runtime.frame(0.0);
    assert_eq!(runtime.state.briefing.reviewed_page().pages, 3);
    click(&mut runtime, "briefing-reviewed-next");
    assert_eq!(runtime.state.briefing.reviewed_page().page, 1);
    click(&mut runtime, "briefing-card-correction-25-11-2");
    assert_eq!(runtime.state.briefing.selected_event, Some(25));
    click(&mut runtime, "briefing-reviewed-previous");
    assert_eq!(runtime.state.briefing.reviewed_page().page, 0);
    let watch = runtime
        .state
        .briefing
        .worker
        .take()
        .unwrap()
        .shutdown_watch();
    assert!(crate::persistence_lifecycle::wait_for_joins(
        &[watch],
        deadline
    ));
    std::fs::remove_file(path).unwrap();
}

#[test]
fn progress_controls_do_not_offer_local_news_import() {
    let mut runtime = runtime(960.0, Appearance::Light);
    click(&mut runtime, "briefing-local-files");
    assert!(has(&runtime, "briefing-open-progress"));
    assert!(has(&runtime, "briefing-save-progress"));
    assert!(!has(&runtime, "briefing-open-file"));
    assert!(runtime.file_dialog().is_none());
}

#[test]
fn correction_explains_the_plan_and_shows_sources_before_review() {
    for (width, appearance) in [(480., Appearance::Dark), (1280., Appearance::Light)] {
        let mut rt = runtime(width, appearance);
        click(&mut rt, "briefing-card-correction-1-11-2");
        let rows = rt.elements();
        let find = |k: &str| {
            rows.iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(k))
                .unwrap()
        };
        assert!(
            find("update-text")
                .text
                .as_deref()
                .unwrap()
                .contains("800 positions")
        );
        assert!(
            find("update-limit")
                .text
                .as_deref()
                .unwrap()
                .contains("Actual departures")
        );
        assert!(rows.iter().any(|e| {
            !e.exiting
                && e.text
                    .as_deref()
                    .is_some_and(|t| t.contains("Planned cuts: 800"))
        }));
        assert!(find("current-evidence-0").rect[1] < find("briefing-current-review").rect[1]);
    }
}
