//! Semantic UI tokens shared by the Rune desktop views.
//!
//! The token layer keeps product meaning separate from Rune's default theme.
//! The current desktop shell still uses the dark appearance by default, but
//! all view code receives the same typed token set so a later appearance switch
//! does not require each component to choose colors independently.

use rune::{Color, oklcha, tok};

pub(crate) mod typography;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Appearance {
    Dark,
    Light,
}

impl Appearance {
    pub(crate) const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    pub(crate) const fn toggled(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    pub(crate) const fn toggle_label(self) -> &'static str {
        match self {
            Self::Dark => "Switch to light theme",
            Self::Light => "Switch to dark theme",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spacing {
    pub(crate) xs: f32,
    pub(crate) sm: f32,
    pub(crate) md: f32,
    pub(crate) lg: f32,
    pub(crate) xl: f32,
    pub(crate) xxl: f32,
}

impl Spacing {
    const PRODUCT: Self = Self {
        xs: 4.0,
        sm: 8.0,
        md: 12.0,
        lg: 16.0,
        xl: 24.0,
        xxl: 32.0,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Radius {
    pub(crate) control: f32,
    pub(crate) surface: f32,
    pub(crate) panel: f32,
    pub(crate) pill: f32,
}

impl Radius {
    const PRODUCT: Self = Self {
        control: 8.0,
        surface: 10.0,
        panel: 16.0,
        pill: 999.0,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Typography {
    pub(crate) body_size: f32,
    pub(crate) body_line_height: f32,
    pub(crate) label_size: f32,
    pub(crate) label_line_height: f32,
    pub(crate) title_size: f32,
    pub(crate) title_line_height: f32,
    pub(crate) article_title_size: f32,
    pub(crate) article_title_line_height: f32,
    pub(crate) row_title_size: f32,
    pub(crate) row_title_line_height: f32,
    pub(crate) meta_size: f32,
    pub(crate) meta_line_height: f32,
    pub(crate) action_size: f32,
    pub(crate) action_line_height: f32,
}

impl Typography {
    const PRODUCT: Self = Self {
        body_size: 15.0,
        body_line_height: 23.0,
        label_size: 12.0,
        label_line_height: 16.0,
        title_size: 22.0,
        title_line_height: 28.0,
        article_title_size: 28.0,
        article_title_line_height: 35.0,
        row_title_size: 18.0,
        row_title_line_height: 23.0,
        meta_size: 13.0,
        meta_line_height: 19.0,
        action_size: 14.0,
        action_line_height: 18.0,
    };
}

/// Product semantics resolved to Rune colours and geometry values.
///
/// The fields matching `tok::Theme` keep the migration small. Additional
/// semantic fields are the only source for product-specific state colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ThemeTokens {
    pub(crate) dark: bool,
    pub(crate) bg: Color,
    pub(crate) card: Color,
    pub(crate) card_border: Color,
    pub(crate) text: Color,
    pub(crate) text_secondary: Color,
    pub(crate) separator: Color,
    /// Strong outline for controls whose boundary carries input or icon-action meaning.
    pub(crate) control_border: Color,
    /// Required boundary for settings inputs and action buttons.
    pub(crate) necessary_control_border: Color,
    pub(crate) control_track: Color,
    pub(crate) control_off: Color,
    pub(crate) indicator: Color,
    pub(crate) knob: Color,
    pub(crate) hover: Color,
    pub(crate) press: Color,
    pub(crate) shadow: Color,
    pub(crate) shadow_soft: Color,
    pub(crate) edge: Color,
    pub(crate) knob_shadow: Color,
    pub(crate) canvas: Color,
    pub(crate) chrome: Color,
    pub(crate) surface: Color,
    pub(crate) sidebar: Color,
    pub(crate) accent: Color,
    pub(crate) accent_text: Color,
    pub(crate) selected: Color,
    pub(crate) focus: Color,
    pub(crate) danger: Color,
    pub(crate) success: Color,
    pub(crate) warning: Color,
    pub(crate) offline: Color,
    pub(crate) spacing: Spacing,
    pub(crate) radius: Radius,
    pub(crate) typography: Typography,
}

impl ThemeTokens {
    /// Resolve the semantic tokens for an appearance. Accent text stays white
    /// on the approved blue surface so both appearances meet the text ratio.
    pub(crate) fn for_appearance(dark: bool) -> Self {
        let base = tok::theme(dark);
        let (bg, card, card_border, text, text_secondary, separator, chrome, surface, sidebar) =
            if dark {
                (
                    oklcha(0.204236, 0.008553, 264.367, 1.0),
                    oklcha(0.251994, 0.009884, 268.285, 1.0),
                    oklcha(0.317953, 0.012747, 272.986, 1.0),
                    oklcha(0.949971, 0.003999, 286.323, 1.0),
                    oklcha(0.773779, 0.014545, 272.641, 1.0),
                    oklcha(0.317953, 0.012747, 272.986, 1.0),
                    oklcha(0.170000, 0.010000, 268.000, 1.0),
                    oklcha(0.251994, 0.009884, 268.285, 1.0),
                    oklcha(0.230805, 0.010112, 268.242, 1.0),
                )
            } else {
                let paper = oklcha(0.975, 0.003, 265.0, 1.0);
                (
                    paper,
                    paper,
                    paper,
                    base.text,
                    base.text_secondary,
                    oklcha(0.89, 0.008, 260.0, 1.0),
                    paper,
                    paper,
                    paper,
                )
            };
        let control_border = if dark {
            separator
        } else {
            oklcha(0.627, 0.018, 259.190_92, 1.0)
        };
        let necessary_control_border = if dark {
            oklcha(0.55, 0.01, 268.242, 1.0)
        } else {
            control_border
        };
        let accent = if dark {
            oklcha(0.692303, 0.068296, 260.677, 1.0)
        } else {
            oklcha(0.50, 0.13, 255.185, 1.0)
        };
        let accent_text = if dark { bg } else { oklcha(1.0, 0.0, 0.0, 1.0) };
        let selected = if dark {
            oklcha(0.339271, 0.023180, 274.901, 1.0)
        } else {
            oklcha(0.949, 0.015, 256.0, 1.0)
        };
        let focus = if dark {
            oklcha(0.752054, 0.094462, 272.510, 1.0)
        } else {
            oklcha(0.52, 0.15, 256.0, 1.0)
        };
        let danger = if dark {
            oklcha(0.76, 0.13, 25.0, 1.0)
        } else {
            oklcha(0.53, 0.16, 25.0, 1.0)
        };
        let success = if dark {
            oklcha(0.77, 0.13, 150.0, 1.0)
        } else {
            oklcha(0.480492, 0.108821, 153.877, 1.0)
        };
        let warning = if dark {
            oklcha(0.82, 0.13, 75.0, 1.0)
        } else {
            oklcha(0.60, 0.16, 75.0, 1.0)
        };
        let offline = base.text_secondary;

        Self {
            dark,
            bg,
            card,
            card_border,
            text,
            text_secondary,
            separator,
            control_border,
            necessary_control_border,
            control_track: base.control_track,
            control_off: base.control_off,
            indicator: base.indicator,
            knob: base.knob,
            hover: base.hover,
            press: if dark {
                base.press
            } else {
                oklcha(0.2, 0.01, 265.0, 0.08)
            },
            shadow: base.shadow,
            shadow_soft: base.shadow_soft,
            edge: base.edge,
            knob_shadow: base.knob_shadow,
            canvas: bg,
            chrome,
            surface,
            sidebar,
            accent,
            accent_text,
            selected,
            focus,
            danger,
            success,
            warning,
            offline,
            spacing: Spacing::PRODUCT,
            radius: Radius::PRODUCT,
            typography: Typography::PRODUCT,
        }
    }

    pub(crate) fn for_mode(appearance: Appearance) -> Self {
        Self::for_appearance(appearance.is_dark())
    }
}

#[cfg(test)]
mod tests {
    use super::{Appearance, ThemeTokens};
    use rune::{Color, oklcha};

    #[test]
    fn appearance_toggle_is_deterministic_and_labels_next_mode() {
        assert_eq!(Appearance::Dark.toggled(), Appearance::Light);
        assert_eq!(Appearance::Light.toggled(), Appearance::Dark);
        assert_eq!(Appearance::Dark.toggle_label(), "Switch to light theme");
        assert_eq!(Appearance::Light.toggle_label(), "Switch to dark theme");
    }

    #[test]
    fn appearance_switch_changes_canvas_and_keeps_semantic_tokens_distinct() {
        let dark = ThemeTokens::for_mode(Appearance::Dark);
        let light = ThemeTokens::for_mode(Appearance::Light);

        assert!(dark.dark);
        assert!(!light.dark);
        assert_ne!(dark.canvas, light.canvas);
        assert_ne!(dark.surface, light.surface);
        assert_ne!(dark.accent, dark.canvas);
        assert_ne!(dark.selected, dark.surface);
        assert_ne!(light.selected, light.surface);
    }

    #[test]
    fn product_geometry_has_ordered_spacing_and_radii() {
        let tokens = ThemeTokens::for_appearance(true);

        assert!(tokens.spacing.xs < tokens.spacing.sm);
        assert!(tokens.spacing.sm < tokens.spacing.md);
        assert!(tokens.spacing.md < tokens.spacing.lg);
        assert!(tokens.spacing.lg < tokens.spacing.xl);
        assert!(tokens.spacing.xl < tokens.spacing.xxl);
        assert!(tokens.radius.control < tokens.radius.surface);
        assert!(tokens.radius.surface < tokens.radius.panel);
        assert!(tokens.radius.panel < tokens.radius.pill);
        assert!(tokens.typography.body_line_height > tokens.typography.body_size);
    }

    #[test]
    fn state_tokens_are_opaque_and_focus_is_visible() {
        let tokens = ThemeTokens::for_appearance(true);
        assert_eq!(tokens.focus.a, 1.0);
        assert_eq!(tokens.danger.a, 1.0);
        assert_eq!(tokens.success.a, 1.0);
        assert_eq!(tokens.warning.a, 1.0);
        assert_eq!(tokens.offline.a, tokens.text_secondary.a);
        assert_ne!(tokens.focus, tokens.separator);
    }

    #[test]
    fn dark_tokens_follow_the_reference_surface_and_selection_palette() {
        let tokens = ThemeTokens::for_mode(Appearance::Dark);

        assert_eq!(tokens.bg, oklcha(0.204236, 0.008553, 264.367, 1.0));
        assert_eq!(tokens.card, oklcha(0.251994, 0.009884, 268.285, 1.0));
        assert_eq!(tokens.card_border, oklcha(0.317953, 0.012747, 272.986, 1.0));
        assert_eq!(tokens.separator, oklcha(0.317953, 0.012747, 272.986, 1.0));
        assert_eq!(tokens.sidebar, oklcha(0.230805, 0.010112, 268.242, 1.0));
        assert_eq!(tokens.selected, oklcha(0.339271, 0.023180, 274.901, 1.0));
        assert_eq!(tokens.focus, oklcha(0.752054, 0.094462, 272.510, 1.0));
        assert_eq!(tokens.control_border, tokens.separator);
    }

    #[test]
    fn light_surface_ramp_softens_planes_and_keeps_text_and_controls_readable() {
        let tokens = ThemeTokens::for_mode(Appearance::Light);

        assert_eq!(tokens.bg, oklcha(0.975, 0.003, 265.0, 1.0));
        assert_eq!(tokens.card, tokens.bg);
        assert_eq!(tokens.card_border, tokens.bg);
        assert_eq!(tokens.sidebar, tokens.bg);
        assert_eq!(tokens.surface, tokens.bg);
        assert!(!tokens.dark);

        let surfaces = [
            tokens.bg,
            tokens.sidebar,
            tokens.card,
            tokens.surface,
            tokens.selected,
        ];
        for surface in surfaces {
            assert!(contrast_ratio(tokens.text, surface) >= 4.5);
            assert!(contrast_ratio(tokens.text_secondary, surface) >= 4.5);
            assert!(
                contrast_ratio(tokens.control_border, surface) >= 3.0,
                "control border contrast is {:.3}",
                contrast_ratio(tokens.control_border, surface),
            );
            assert!(contrast_ratio(tokens.focus, surface) >= 3.0);
        }

        assert_eq!(contrast_ratio(tokens.bg, tokens.sidebar), 1.0);
        assert_eq!(contrast_ratio(tokens.bg, tokens.card), 1.0);
        assert_eq!(contrast_ratio(tokens.bg, tokens.surface), 1.0);
    }

    #[test]
    fn light_workspace_planes_blend_without_weakening_interactive_outlines() {
        let tokens = ThemeTokens::for_mode(Appearance::Light);

        assert!(contrast_ratio(tokens.bg, tokens.sidebar) <= 1.01);
        assert!(contrast_ratio(tokens.bg, tokens.card) <= 1.01);
        assert!(contrast_ratio(tokens.bg, tokens.surface) <= 1.01);

        for surface in [tokens.bg, tokens.sidebar, tokens.card, tokens.surface] {
            assert!(contrast_ratio(tokens.text, surface) >= 4.5);
            assert!(contrast_ratio(tokens.text_secondary, surface) >= 4.5);
            assert!(contrast_ratio(tokens.control_border, surface) >= 3.0);
            assert!(contrast_ratio(tokens.control_border, surface) <= 3.35);
            assert!(contrast_ratio(tokens.focus, surface) >= 3.0);
        }
    }

    #[test]
    fn light_hierarchy_keeps_selection_and_controls_readable() {
        let tokens = ThemeTokens::for_mode(Appearance::Light);

        // Structural lines separate adjacent regions without resembling controls.
        let divider_contrast = contrast_ratio(tokens.separator, tokens.bg);
        assert!((1.15..=1.5).contains(&divider_contrast));
        let selection_contrast = contrast_ratio(tokens.selected, tokens.bg);
        assert!((1.07..=1.09).contains(&selection_contrast));

        for surface in [tokens.bg, tokens.selected] {
            assert!(contrast_ratio(tokens.text, surface) >= 4.5);
            assert!(contrast_ratio(tokens.text_secondary, surface) >= 4.5);
            assert!(contrast_ratio(tokens.accent, surface) >= 4.5);
            assert!(contrast_ratio(tokens.focus, surface) >= 3.0);
            assert!(contrast_ratio(tokens.control_border, surface) >= 3.0);
        }
        for overlay in [tokens.hover, tokens.press] {
            let surface = composite(overlay, tokens.bg);
            assert!(contrast_ratio(tokens.control_border, surface) >= 3.0);
            assert!(contrast_ratio(tokens.text, surface) >= 4.5);
        }
    }

    fn composite(overlay: Color, background: Color) -> Color {
        Color {
            r: overlay.r * overlay.a + background.r * (1.0 - overlay.a),
            g: overlay.g * overlay.a + background.g * (1.0 - overlay.a),
            b: overlay.b * overlay.a + background.b * (1.0 - overlay.a),
            a: 1.0,
        }
    }

    fn contrast_ratio(first: Color, second: Color) -> f32 {
        let first_luminance = relative_luminance(first);
        let second_luminance = relative_luminance(second);
        let lighter = first_luminance.max(second_luminance);
        let darker = first_luminance.min(second_luminance);
        (lighter + 0.05) / (darker + 0.05)
    }

    fn relative_luminance(color: Color) -> f32 {
        0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
    }
}
