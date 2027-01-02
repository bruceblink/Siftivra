use super::*;

pub(crate) fn setup(state: &mut State, waker: Waker) {
    state.set_waker(waker.clone());
    let briefing_waker = waker.clone();
    state
        .briefing
        .setup_worker(Arc::new(move || briefing_waker()));
    let reader_waker = waker.clone();
    state
        .reader_identity
        .start(Arc::new(move || reader_waker()));
    if state.reader_identity.configured() {
        return;
    }
    let Ok(path) = std::env::var(STORAGE_PATH_ENV) else {
        return;
    };
    if path.trim().is_empty() {
        return;
    }
    if !state.persistence_workers_quiesced() {
        return;
    }
    let notify = Arc::new(move || waker()) as reading_persistence_worker::Notify;
    let path: std::path::PathBuf = path.into();
    state.persistence_path = Some(path.clone());
    state.persistence_notify = Some(Arc::clone(&notify));
    let _ = state.start_persistence_workers(path, notify);
}

pub(crate) fn poll(state: &mut State, _: f64, tx: &mut Tx) -> bool {
    const CRAWLER_WAKE: rune::WakeKey = rune::WakeKey::new(0x5349_4654_4352_4157);
    let remote_changed = state.poll_remote();
    let briefing_changed = state.briefing.poll_worker();
    let preview_changed = state.briefing.poll_preview();
    let crawler_changed = state.poll_crawler_worker();
    // An idle native window may coalesce an app wake before the result is polled.
    // Keep one timer armed only while this request is loading.
    if state.status == FeedStatus::CrawlerLoading
        || (state.briefing.preview.is_some() && state.briefing.preview_status.is_none())
    {
        tx.wake_after_key(CRAWLER_WAKE, std::time::Duration::from_millis(100));
    } else {
        tx.cancel_wake(CRAWLER_WAKE);
    }
    let persistence_changed = state.poll_reading_persistence();
    let reader_changed = state.poll_reader_identity();
    let history_persistence_changed = state.poll_history_persistence();
    let quit_reissued = state.poll_pending_quit();
    state.schedule_quit_deadline(tx);
    if let Some(action) = quit_reissued {
        match action {
            PendingQuitAction::Cancel => tx.cancel_quit(),
            PendingQuitAction::Reissue(reason) => tx.request_quit_with_reason(reason),
        }
    }
    briefing_changed
        || reader_changed
        || remote_changed
        || preview_changed
        || crawler_changed
        || persistence_changed
        || history_persistence_changed
        || quit_reissued.is_some()
}
