use rune::{El, el, text};

use crate::design_system::ThemeTokens;
use crate::state::{PersistenceState, State};

pub(super) fn retry_persistence_button(state: &State, theme: ThemeTokens) -> Option<El> {
    let (key, label, action): (&str, &str, fn(&mut State) -> bool) = if state
        .reader_list_next_available()
    {
        (
            "reading-list-next",
            "Load next page",
            State::reader_list_next,
        )
    } else if state.reader_enable_available() {
        (
            "enable-local-reading",
            "Enable local reading",
            State::enable_reader_identity,
        )
    } else if state.reader_retry_available() {
        (
            "retry-url-reading",
            "Retry local reading",
            State::retry_reader_identity,
        )
    } else if state.persistence_state == PersistenceState::Unavailable
        && state.persistence_path.is_some()
    {
        (
            "retry-persistence",
            "Retry local storage",
            State::retry_persistence,
        )
    } else if !state.reading_unknown_operation_ids.is_empty() && state.reading_persistence.is_some()
    {
        (
            "retry-unknown-reading",
            "Retry reading write",
            State::retry_unknown_reading_writes,
        )
    } else {
        return None;
    };
    Some(
        el().key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .size(180.0, 36.0)
            .radius(9.0)
            .center()
            .fill(theme.bg)
            .on_press(move |state: &mut State| {
                action(state);
            })
            .child(text(label).color(theme.text)),
    )
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};

    use rune::{Cx, El, Env, Runtime, el};

    use super::retry_persistence_button;
    use crate::design_system::ThemeTokens;
    use crate::reading_persistence_worker;
    use crate::state::{PersistenceState, State};

    static PATH_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn view(state: &State, _: &mut Cx<State>) -> El {
        retry_persistence_button(state, ThemeTokens::for_mode(state.appearance)).unwrap_or_else(el)
    }

    fn remove_profile(path: &Path) {
        for suffix in ["", "-wal", "-shm"].into_iter().chain([
            ".reading-outbox.sqlite",
            ".reading-outbox.sqlite-wal",
            ".reading-outbox.sqlite-shm",
        ]) {
            let mut candidate = path.as_os_str().to_owned();
            candidate.push(suffix);
            let _ = fs::remove_file(PathBuf::from(candidate));
        }
    }

    #[test]
    fn unknown_operation_exposes_retry_in_the_regular_toolbar() {
        let sequence = PATH_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "siftivra-ui-unknown-{}-{sequence}.sqlite",
            std::process::id()
        ));
        let generation = 29;
        let handle = reading_persistence_worker::spawn(
            path.clone(),
            State::default().reading_scope,
            Arc::new(|| {}),
            generation,
        );
        let terminated = handle.termination_signal();
        let state = State {
            persistence_path: Some(path.clone()),
            persistence_generation: generation,
            persistence_state: PersistenceState::Ready,
            reading_persistence: Some(handle),
            reading_unknown_operation_ids: ["synthetic-unknown".to_owned()].into(),
            ..State::default()
        };
        let mut runtime = Runtime::new(state, view, (320.0, 640.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        assert!(runtime.elements().iter().any(|element| {
            element.key.as_deref() == Some("retry-unknown-reading")
                && element.role == "button"
                && element.label.as_deref() == Some("Retry reading write")
        }));
        drop(runtime);

        let deadline = Instant::now() + Duration::from_secs(2);
        while !terminated.load(Ordering::Acquire) {
            assert!(
                Instant::now() < deadline,
                "worker did not stop after UI close"
            );
            thread::yield_now();
        }
        remove_profile(&path);
    }
}
