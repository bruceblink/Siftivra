use rune::{El, Tx};

use crate::design_system::ThemeTokens;
use crate::state::{State, Workspace};
use crate::ui_kit::{ControlSemantics, button};

pub(super) fn action(state: &State, theme: ThemeTokens) -> El {
    if state.discover_mock_return.is_some() {
        button(
            "discover-return-feed",
            "Return to Feed",
            theme,
            ControlSemantics::interactive(),
        )
        .w(150.0)
        .h(34.0)
        .on_press(|state: &mut State, tx: &mut Tx| {
            state.set_workspace(Workspace::Feed);
            tx.focus("workspace-feed", true);
        })
    } else {
        button(
            "discover-load-mock",
            "Load local mock sources",
            theme,
            ControlSemantics::interactive(),
        )
        .w(190.0)
        .h(34.0)
        .on_press(|state: &mut State, tx: &mut Tx| {
            state.load_discover_mock();
            tx.focus("refresh", true);
        })
    }
}
