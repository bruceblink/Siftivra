//! Isolated light appearance for native performance captures.

use std::net::SocketAddrV4;

use rune::TextEdit;

use crate::design_system::Appearance;
use crate::feed::{REMOTE_BASE_URL_ENV, validate_remote_base_url};
use crate::state::State;

/// Configure the test scene only for an explicitly supplied loopback endpoint.
fn configure_remote_light(state: &mut State, base_url: Option<&str>) -> bool {
    let Some(address) = base_url.and_then(|value| value.strip_prefix("http://")) else {
        return false;
    };
    let Ok(address) = address.parse::<SocketAddrV4>() else {
        return false;
    };
    if address.ip().octets() != [127, 0, 0, 1] || address.port() == 0 {
        return false;
    }
    let endpoint = format!("http://{address}");
    if validate_remote_base_url(&endpoint).is_err() {
        return false;
    }
    state.appearance = Appearance::Light;
    state.remote_base_url = TextEdit::new(endpoint);
    true
}

pub(crate) fn remote_light_scene(state: &mut State) {
    let base_url = std::env::var(REMOTE_BASE_URL_ENV).ok();
    if configure_remote_light(state, base_url.as_deref()) {
        state.begin_remote_refresh();
    } else {
        eprintln!("S3 remote-light requires an explicit http://127.0.0.1:port endpoint");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_scene_requires_an_explicit_loopback_endpoint() {
        for endpoint in [
            None,
            Some("https://news.likanug.top"),
            Some("http://192.0.2.1:1234"),
            Some("http://127.0.0.2:1234"),
            Some("http://127.0.0.1:0"),
            Some("http://127.0.0.1:1234/path"),
        ] {
            let mut state = State::default();
            let original = state.remote_base_url.text.clone();
            assert!(!configure_remote_light(&mut state, endpoint));
            assert_eq!(state.appearance, Appearance::Dark);
            assert_eq!(state.remote_base_url.text, original);
        }
    }

    #[test]
    fn light_scene_starts_with_light_appearance_and_loopback_address() {
        let mut state = State::default();
        assert!(configure_remote_light(
            &mut state,
            Some("http://127.0.0.1:1234")
        ));
        assert_eq!(state.appearance, Appearance::Light);
        assert_eq!(state.remote_base_url.text, "http://127.0.0.1:1234");
    }
}
