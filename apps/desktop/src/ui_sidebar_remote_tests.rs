use super::{Appearance, State, UtilityPanel};
use crate::design_system::ThemeTokens;
use rune::{Cx, Env, Runtime};

fn contrast(first: rune::Color, second: rune::Color) -> f32 {
    let luminance = |color: rune::Color| 0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b;
    let first = luminance(first);
    let second = luminance(second);
    (first.max(second) + 0.05) / (first.min(second) + 0.05)
}

#[test]
fn remote_control_boundaries_meet_contrast_in_both_themes() {
    for appearance in [Appearance::Light, Appearance::Dark] {
        let theme = ThemeTokens::for_mode(appearance);
        for adjacent in [theme.bg, theme.card, theme.surface] {
            let ratio = contrast(theme.necessary_control_border, adjacent);
            assert!(ratio >= 3.0, "control boundary contrast {ratio:.2}");
            assert!(ratio <= 4.0, "control boundary contrast {ratio:.2}");
            assert!(contrast(theme.focus, adjacent) >= 3.0);
        }
    }
}

#[test]
fn remote_card_uses_the_same_spacing_and_control_roles_in_both_themes() {
    fn view(state: &State, _: &mut Cx<State>) -> rune::El {
        super::super::ui_settings::view(
            state,
            ThemeTokens::for_mode(state.appearance),
            UtilityPanel::Settings,
            480.0,
        )
    }

    for appearance in [Appearance::Light, Appearance::Dark] {
        let theme = ThemeTokens::for_mode(appearance);
        let state = State {
            appearance,
            ..State::default()
        };
        let mut runtime = Runtime::new(state, view, (260.0, 320.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        let elements = runtime.elements();
        let find = |key: &str| {
            elements
                .iter()
                .find(|element| element.key.as_deref() == Some(key))
                .unwrap()
        };
        let card = find("remote-section");
        assert_eq!(card.fill, theme.card);
        assert_eq!(card.border_color, Some(theme.separator));
        assert!(
            card.inset.iter().all(|inset| (*inset - 10.0).abs() < 0.01),
            "unexpected card inset {:?}",
            card.inset
        );
        assert!(card.radius > 0.0);
        for key in ["remote-base-url", "remote-discover", "remote-refresh"] {
            let control = find(key);
            assert_eq!(
                control.border_color,
                Some(theme.necessary_control_border),
                "{key}"
            );
            assert!(control.focusable, "{key}");
            assert!(control.rect[0] >= card.rect[0] + 10.0, "{key}");
        }
    }
}
