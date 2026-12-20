//! Offline Rune capability probe. No network, no installed-reader state.
#![forbid(unsafe_code)]

use rune::tok::{self, type_};
use rune::{AppSpec, Cx, El, col, el, text};
use siftivra_core::refresh::RefreshGate;

#[derive(Default)]
struct State {
    refresh: RefreshGate,
    refreshed: bool,
}

impl State {
    fn refresh_fixture(&mut self) {
        if let Some(ticket) = self.refresh.start() {
            self.refreshed = self.refresh.settle(ticket);
        }
    }
}

fn view(state: &State, _: &mut Cx<State>) -> El {
    let theme = tok::theme(true);
    let status = if state.refreshed {
        "Local fixture refreshed."
    } else {
        "Offline fixture · no server connected"
    };
    let button = el()
        .key("refresh")
        .role("button")
        .label("Refresh fixture")
        .focusable(true)
        .size(180.0, 44.0)
        .radius(8.0)
        .center()
        .fill(tok::accent(0, true))
        .on_press(|state: &mut State| state.refresh_fixture())
        .child(text("Refresh fixture"));
    col()
        .w_full()
        .h_full()
        .center()
        .gap(16.0)
        .fill(theme.bg)
        .child(text("Siftivra").font(type_::TITLE).color(theme.text))
        .child(text(status).key("status").color(theme.text))
        .child(text("Sample: information worth following").color(theme.text))
        .child(button)
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[("refreshed", State::refresh_fixture)],
        ..AppSpec::new("Siftivra · prototype", (720.0, 480.0), State::default, view)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_refresh_changes_state() {
        let mut state = State::default();
        assert!(!state.refreshed);
        state.refresh_fixture();
        assert!(state.refreshed);
    }
}
